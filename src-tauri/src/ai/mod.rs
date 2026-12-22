pub mod client;
pub mod keys;
mod local;
pub mod model;
mod parse;
mod prompt;

pub use keys::SecretStore;
pub use model::{
    AiEvent, AiLibraryExport, AiOptions, AiRecommendationResult, AiSettingsView, AiTasteTagsView,
};

use crate::db::Db;
use crate::error::AppError;
use crate::models::{SongDto, SongSort};
use crate::settings::AiConfig;
use model::AiItem;
use std::collections::{HashMap, HashSet, VecDeque};
use tauri::ipc::Channel;

/// 按歌手轮转混排：先按歌手分组，再逐轮从每个歌手取一首。
/// 在满足「同歌手最多 2 首」的前提下，避免同一歌手的歌连续出现。
pub fn spread_by_artist(items: Vec<AiItem>) -> Vec<AiItem> {
    if items.len() <= 2 {
        return items;
    }
    let total = items.len();
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, VecDeque<AiItem>> = HashMap::new();
    for item in items {
        let key = if item.artist.trim().is_empty() {
            "未知".to_string()
        } else {
            item.artist.clone()
        };
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push_back(item);
    }
    let mut result = Vec::with_capacity(total);
    if order.len() <= 1 {
        if let Some(group) = groups.into_values().next() {
            result.extend(group);
        }
        return result;
    }
    let mut progressed = true;
    while progressed && result.len() < total {
        progressed = false;
        for key in &order {
            if let Some(group) = groups.get_mut(key) {
                if let Some(item) = group.pop_front() {
                    result.push(item);
                    progressed = true;
                }
            }
        }
    }
    result
}

pub async fn generate(
    db: &Db,
    config: &AiConfig,
    api_key: Option<String>,
    options: &AiOptions,
    on_event: &Channel<AiEvent>,
) -> Result<AiRecommendationResult, AppError> {
    let count = options.normalized_count();
    let all_songs = db.query_songs("", SongSort::Title)?;
    if all_songs.is_empty() {
        return Err(AppError::new(
            "ai_empty",
            "本地曲库为空，先在曲库中扫描歌曲",
        ));
    }
    let recent = db.recent_play_counts(7)?;
    let top_artists = db.top_artists(8)?;
    let catalog = apply_exclusions(db, all_songs, options, &recent, count)?;
    if catalog.is_empty() {
        return Err(AppError::new(
            "ai_empty",
            "排除后没有可推荐的歌曲，请调整排除的歌单",
        ));
    }

    let Some(api_key) = api_key.filter(|key| !key.trim().is_empty()) else {
        let notice = "未配置 DeepSeek API Key，已使用本机智能推荐";
        let result = finish(
            db,
            local::recommend(&catalog, &recent, &top_artists, count, notice, now_ms()),
        )?;
        let _ = on_event.send(AiEvent::Status {
            message: notice.to_string(),
        });
        let _ = on_event.send(AiEvent::Done {
            result: result.clone(),
        });
        return Ok(result);
    };

    let system_prompt = prompt::build_system_prompt(&catalog);
    let user_prompt = prompt::build_user_message(count, &options.theme, &config.custom_prompt);
    let _ = on_event.send(AiEvent::Status {
        message: "正在连接 DeepSeek…".to_string(),
    });

    let remote = client::complete(
        &config.base_url,
        &config.model,
        &api_key,
        &system_prompt,
        &user_prompt,
        on_event,
    )
    .await;

    let outcome = match remote {
        Ok(outcome) => outcome,
        Err(error) => {
            let notice = if error.code == "ai_stall" {
                "DeepSeek 长时间无响应，已使用本机智能推荐".to_string()
            } else if error.code == "ai_network" {
                "AI 网络不可用，已使用本机智能推荐".to_string()
            } else if error.code == "ai_http" {
                format!("AI 接口返回异常，已使用本机智能推荐（{}）", error.message)
            } else {
                "AI 推荐暂时不可用，已使用本机智能推荐".to_string()
            };
            log::warn!("DeepSeek failed, using local fallback: {error}");
            let result = finish(
                db,
                local::recommend(&catalog, &recent, &top_artists, count, &notice, now_ms()),
            )?;
            let _ = on_event.send(AiEvent::Status {
                message: notice.clone(),
            });
            let _ = on_event.send(AiEvent::Done {
                result: result.clone(),
            });
            return Ok(result);
        }
    };

    let prompt_tokens = if outcome.prompt_tokens > 0 {
        outcome.prompt_tokens
    } else {
        (system_prompt.chars().count() + user_prompt.chars().count()) as i64 / 2
    };
    let completion_tokens = if outcome.completion_tokens > 0 {
        outcome.completion_tokens
    } else {
        (outcome.content.chars().count() + outcome.reasoning.chars().count()) as i64 / 2
    };
    let total_tokens = if outcome.total_tokens > 0 {
        outcome.total_tokens
    } else {
        prompt_tokens + completion_tokens
    };
    // 请求已经发出并拿到结果：无论后续解析是否成功都记一笔 token 消耗
    let _ = db.add_token_usage(
        &config.model,
        prompt_tokens,
        completion_tokens,
        total_tokens,
    );

    let Some(value) = parse::extract_json_value(&outcome.content) else {
        let notice = "DeepSeek 返回格式无法解析，已使用本机智能推荐";
        let result = finish(
            db,
            local::recommend(&catalog, &recent, &top_artists, count, notice, now_ms()),
        )?;
        let _ = on_event.send(AiEvent::Status {
            message: notice.to_string(),
        });
        let _ = on_event.send(AiEvent::Done {
            result: result.clone(),
        });
        return Ok(result);
    };

    let mut parsed = parse::resolve_payload(&value, &catalog, Some(count));
    if parsed.items.is_empty() {
        let notice = "DeepSeek 没有返回可用的本地歌曲，已使用本机智能推荐";
        let result = finish(
            db,
            local::recommend(&catalog, &recent, &top_artists, count, notice, now_ms()),
        )?;
        let _ = on_event.send(AiEvent::Status {
            message: notice.to_string(),
        });
        let _ = on_event.send(AiEvent::Done {
            result: result.clone(),
        });
        return Ok(result);
    }
    if parsed.summary.trim().is_empty() {
        parsed.summary = "为你推荐以下歌曲".to_string();
    }
    if parsed.provider.trim().is_empty() {
        parsed.provider = "DeepSeek".to_string();
    }
    parsed.items = spread_by_artist(parsed.items);

    let result = finish(
        db,
        AiRecommendationResult {
            summary: parsed.summary,
            provider: parsed.provider,
            model: config.model.clone(),
            tags: parsed.tags,
            items: parsed.items,
            reasoning: outcome.reasoning,
            from_local: false,
            prompt_tokens,
            completion_tokens,
            total_tokens,
            updated_at: now_ms(),
        },
    )?;
    let _ = on_event.send(AiEvent::Done {
        result: result.clone(),
    });
    Ok(result)
}

pub fn last_result(db: &Db) -> Result<Option<AiRecommendationResult>, AppError> {
    let Some(payload) = db.load_recommendation_payload()? else {
        return Ok(None);
    };
    Ok(serde_json::from_str::<AiRecommendationResult>(&payload).ok())
}

pub fn import_external(db: &Db, text: &str) -> Result<AiRecommendationResult, AppError> {
    let songs = db.query_songs("", SongSort::Title)?;
    if songs.is_empty() {
        return Err(AppError::new("ai_empty", "本地曲库为空"));
    }
    let value = parse::extract_json_value(text)
        .ok_or_else(|| AppError::new("ai_parse", "没有找到可导入的 JSON"))?;
    let mut parsed = parse::resolve_payload(&value, &songs, None);
    if parsed.items.is_empty() {
        return Err(AppError::new("ai_parse", "没有匹配到本地歌曲"));
    }
    parsed.items = spread_by_artist(parsed.items);
    let result = finish(
        db,
        AiRecommendationResult {
            summary: if parsed.summary.trim().is_empty() {
                "来自外部大模型的推荐".to_string()
            } else {
                parsed.summary
            },
            provider: if parsed.provider.trim().is_empty() {
                "外部模型".to_string()
            } else {
                parsed.provider
            },
            model: "外部导入".to_string(),
            tags: parsed.tags,
            items: parsed.items,
            reasoning: String::new(),
            from_local: false,
            prompt_tokens: 0,
            completion_tokens: 0,
            total_tokens: 0,
            updated_at: now_ms(),
        },
    )?;
    Ok(result)
}

pub fn build_library_export(
    db: &Db,
    options: &AiOptions,
    config: &AiConfig,
) -> Result<AiLibraryExport, AppError> {
    let all_songs = db.query_songs("", SongSort::Title)?;
    let recent = db.recent_play_counts(7)?;
    let target = options.normalized_count();
    let songs = apply_exclusions(db, all_songs, options, &recent, target)?;
    if songs.is_empty() {
        return Err(AppError::new(
            "ai_empty",
            "排除后没有可推荐的歌曲，请调整排除的歌单",
        ));
    }
    let count = target.min(songs.len());
    Ok(AiLibraryExport {
        library_text: prompt::build_library_text(&songs),
        prompt: prompt::build_export_prompt(count, &options.theme, &config.custom_prompt),
        count,
    })
}

pub fn save_library_file(
    db: &Db,
    options: &AiOptions,
    config: &AiConfig,
    path: &str,
) -> Result<(), AppError> {
    let export = build_library_export(db, options, config)?;
    std::fs::write(path, export.library_text)?;
    Ok(())
}

fn finish(db: &Db, result: AiRecommendationResult) -> Result<AiRecommendationResult, AppError> {
    let payload = serde_json::to_string(&result)
        .map_err(|error| AppError::new("ai_parse", error.to_string()))?;
    db.save_recommendation(
        &payload,
        &result.provider,
        result.prompt_tokens,
        result.completion_tokens,
        result.total_tokens,
    )?;
    Ok(result)
}

fn playlist_exclusions(db: &Db, playlist_ids: &[i64]) -> Result<HashSet<i64>, AppError> {
    let mut excluded = HashSet::new();
    for playlist_id in playlist_ids {
        for song_id in db.playlist_song_ids(*playlist_id)? {
            excluded.insert(song_id);
        }
    }
    Ok(excluded)
}

fn apply_exclusions(
    db: &Db,
    songs: Vec<SongDto>,
    options: &AiOptions,
    recent: &HashMap<i64, i64>,
    count: usize,
) -> Result<Vec<SongDto>, AppError> {
    let excluded = playlist_exclusions(db, &options.exclude_playlist_ids)?;
    let mut catalog: Vec<SongDto> = songs
        .into_iter()
        .filter(|song| !excluded.contains(&song.id))
        .collect();

    if let Ok(Some(payload)) = db.load_recommendation_payload() {
        if let Some(value) = parse::extract_json_value(&payload) {
            let last = parse::resolve_payload(&value, &catalog, None);
            let last_ids: HashSet<i64> = last.items.iter().map(|item| item.song_id).collect();
            if !last_ids.is_empty()
                && catalog
                    .iter()
                    .filter(|song| !last_ids.contains(&song.id))
                    .count()
                    >= count
            {
                catalog.retain(|song| !last_ids.contains(&song.id));
            }
        }
    }

    // 近 7 天听过的歌尽量直接从附件剔除；数量不足时先放宽为「听过 2 次以上才剔除」，
    // 再不够就保留全部，保证仍能推荐出目标数量。
    let recent_any: HashSet<i64> = recent.keys().copied().collect();
    let fresh_remaining = catalog
        .iter()
        .filter(|song| !recent_any.contains(&song.id))
        .count();
    if !recent_any.is_empty() && fresh_remaining >= count {
        catalog.retain(|song| !recent_any.contains(&song.id));
        return Ok(catalog);
    }
    let recent_hot: HashSet<i64> = recent
        .iter()
        .filter(|(_, played)| **played >= 2)
        .map(|(song_id, _)| *song_id)
        .collect();
    let hot_remaining = catalog
        .iter()
        .filter(|song| !recent_hot.contains(&song.id))
        .count();
    if !recent_hot.is_empty() && hot_remaining >= count {
        catalog.retain(|song| !recent_hot.contains(&song.id));
    }
    Ok(catalog)
}

/// 根据最近 7 天听歌历史单独生成 3~6 个口味标签（不发送完整曲库，token 消耗很小）
pub async fn generate_taste_tags(
    db: &Db,
    config: &AiConfig,
    api_key: &str,
) -> Result<Vec<String>, AppError> {
    let entries = db.history_entries(1000)?;
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let overview = db.history_overview()?;
    let top_artists = db.top_artists(6)?;
    let history_text = build_history_text(&entries, &top_artists, overview.total_plays);
    let system_prompt = [
        "你是一名音乐口味分析助手。根据用户最近 7 天的听歌数据，总结其听歌口味。",
        "【规则】",
        "1) 输出 3~6 个简短中文标签，每个 2~6 个字，如曲风、语种、年代、情绪、场景偏好；",
        "2) 不要输出歌名或歌手名，不要输出含义重复的标签；",
        "3) 只输出 JSON，不要输出 Markdown、代码块或任何多余文字：",
        "{\"tags\":[\"标签1\",\"标签2\",\"标签3\"]}",
    ]
    .join("\n");
    let user_prompt = format!("【最近听歌数据】\n{history_text}");
    let outcome = client::complete_quiet(
        &config.base_url,
        &config.model,
        api_key,
        &system_prompt,
        &user_prompt,
    )
    .await?;
    let _ = db.add_token_usage(
        &config.model,
        outcome.prompt_tokens,
        outcome.completion_tokens,
        outcome.total_tokens,
    );
    Ok(parse::extract_tags(&outcome.content))
}

fn build_history_text(
    entries: &[crate::models::HistoryEntryDto],
    top_artists: &[String],
    total_plays: i64,
) -> String {
    let mut counts: HashMap<i64, (String, String, i64)> = HashMap::new();
    for entry in entries {
        let item = counts
            .entry(entry.song_id)
            .or_insert_with(|| (entry.title.clone(), entry.artist.clone(), 0));
        item.2 += 1;
    }
    let mut summary: Vec<(String, String, i64)> = counts.into_values().collect();
    summary.sort_by_key(|item| std::cmp::Reverse(item.2));
    let mut lines = vec![
        format!("总播放次数：{total_plays}"),
        format!(
            "常听歌手：{}",
            if top_artists.is_empty() {
                "暂无".to_string()
            } else {
                top_artists.join(" ")
            }
        ),
        "近 7 天播放次数（次数越多代表最近听得越多）：".to_string(),
    ];
    for (title, artist, count) in summary.iter().take(80) {
        lines.push(format!(
            "- {} - {} ×{}",
            title,
            if artist.trim().is_empty() {
                "未知艺术家"
            } else {
                artist
            },
            count
        ));
    }
    lines.join("\n")
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: i64, title: &str, artist: &str) -> SongDto {
        SongDto {
            id,
            title: title.to_string(),
            artist: artist.to_string(),
            album: String::new(),
            duration_ms: 1000,
            favorite: false,
            play_count: 0,
        }
    }

    #[test]
    fn spreads_items_across_artists() {
        let item = |id: i64, artist: &str| AiItem {
            song_id: id,
            title: format!("song-{id}"),
            artist: artist.to_string(),
            reason: String::new(),
            duration_ms: 1000,
        };
        let items = vec![
            item(1, "A"),
            item(2, "A"),
            item(3, "A"),
            item(4, "B"),
            item(5, "C"),
        ];
        let spread = spread_by_artist(items);
        assert_eq!(spread.len(), 5);
        let artists: Vec<&str> = spread.iter().map(|item| item.artist.as_str()).collect();
        assert_eq!(artists, vec!["A", "B", "C", "A", "A"]);
        assert_eq!(spread[0].song_id, 1);
        assert_eq!(spread[1].song_id, 4);
        assert_eq!(spread[2].song_id, 5);
    }

    #[test]
    fn local_fallback_respects_count_and_artist_cap() {
        let songs = vec![
            song(1, "A", "X"),
            song(2, "B", "X"),
            song(3, "C", "X"),
            song(4, "D", "Y"),
            song(5, "E", "Y"),
        ];
        let result = local::recommend(&songs, &HashMap::new(), &["X".to_string()], 4, "test", 1);
        assert_eq!(result.items.len(), 4);
        assert_eq!(
            result
                .items
                .iter()
                .filter(|item| item.artist == "X")
                .count(),
            2
        );
    }
}
