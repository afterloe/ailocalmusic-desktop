use crate::models::SongDto;

fn theme_line(theme: &str) -> String {
    if theme.trim().is_empty() {
        "结合听歌偏好综合推荐，兼顾熟悉与新鲜，可推荐近期没听过的歌。".to_string()
    } else {
        format!("推荐主题：「{}」，请围绕该主题挑选。", theme.trim())
    }
}

fn custom_line(custom_prompt: &str) -> String {
    if custom_prompt.trim().is_empty() {
        String::new()
    } else {
        format!(
            "\n【用户额外偏好（不得违反上述硬性规则）】{}",
            custom_prompt.trim()
        )
    }
}

fn rules_block() -> String {
    [
        "【硬性规则】",
        "1) 只能从曲库文件中挑选歌曲，输出 id 必须来自曲库文件，禁止编造曲库外的歌曲；",
        "2) 歌名、歌手保持原文，不要改写、纠错或补充；",
        "3) 推荐结果不得重复（同名视为重复）；",
        "4) 同一歌手最多推荐 2 首；当推荐数不少于 10 时，至少 40% 的歌曲来自「常听歌手」（总播放次数高的歌手）之外的歌手，兼顾熟悉与新鲜；",
        "5) 优先推荐播放次数较少、近期没怎么听过的歌，兼顾熟悉与新鲜；",
        "6) 每首歌给出一句话中文推荐理由；",
        "7) 顺带总结我的听歌口味：在 tags 数组输出 3~6 个简短中文标签（每个 2~6 字，如曲风、语种、年代、场景偏好），不要输出与歌名/歌手名重复的标签。",
        "【思考要求】思考过程控制在 200 字以内，只说挑选思路，不要复述、罗列或逐行引用曲库文件内容。",
        "【输出格式】只输出 JSON，不要输出 Markdown、代码块或任何多余文字：",
        "{\"summary\":\"总体推荐语\",\"provider\":\"你的模型名称\",\"tags\":[\"标签1\",\"标签2\",\"标签3\"],\"items\":[{\"id\":歌曲id(数字),\"reason\":\"推荐理由\"}]}",
    ]
    .join("\n")
}

/// 稳定 system 提示词：规则 + 完整候选曲库，不含每次变化的任务参数，
/// 曲库不变时可命中 DeepSeek 前缀缓存。曲库在生成前已剔除近 7 天听过的歌。
pub fn build_system_prompt(catalog: &[SongDto]) -> String {
    format!(
        "你是一名本地音乐推荐助手。下方【本地曲库文件】每行格式：id|歌名|歌手|总播放次数。\n{}\n【本地曲库文件】\n{}",
        rules_block(),
        build_library_text(catalog)
    )
}

/// 本次任务参数放 user 消息：数量、主题、额外偏好。
pub fn build_user_message(count: usize, theme: &str, custom_prompt: &str) -> String {
    format!(
        "【本次任务】从曲库文件中挑选 {count} 首歌曲。{}{}",
        theme_line(theme),
        custom_line(custom_prompt)
    )
}

/// 外部大模型用：提示词单独复制，曲库作为附件发送，不内嵌曲库正文。
pub fn build_export_prompt(count: usize, theme: &str, custom_prompt: &str) -> String {
    format!(
        "你是一名本地音乐推荐助手。附件（或下方提供）是我的本地曲库文件，每行格式：id|歌名|歌手|总播放次数。\n【任务】从曲库文件中挑选 {count} 首歌曲。{}\n{}{}",
        theme_line(theme),
        rules_block(),
        custom_line(custom_prompt)
    )
}

pub fn sanitize_field(value: &str) -> String {
    value
        .replace(['\r', '\n'], " ")
        .replace('|', "/")
        .trim()
        .to_string()
}

pub fn build_catalog_rows(songs: &[SongDto]) -> String {
    let mut sorted: Vec<&SongDto> = songs.iter().collect();
    sorted.sort_by_key(|song| song.id);
    sorted
        .into_iter()
        .map(|song| {
            let title = sanitize_field(if song.title.trim().is_empty() {
                "未知歌曲"
            } else {
                &song.title
            });
            let artist = sanitize_field(if song.artist.trim().is_empty() {
                "未知艺术家"
            } else {
                &song.artist
            });
            format!("{}|{}|{}|{}", song.id, title, artist, song.play_count)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn build_library_text(songs: &[SongDto]) -> String {
    format!(
        "# AI本地音乐曲库（已剔除近 7 天听过的歌曲）\n# 每行：id|歌名|歌手|总播放次数\n{}",
        build_catalog_rows(songs)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(id: i64) -> SongDto {
        SongDto {
            id,
            title: "歌|名".to_string(),
            artist: "歌手".to_string(),
            album: "专辑".to_string(),
            duration_ms: 0,
            favorite: false,
            play_count: 3,
        }
    }

    #[test]
    fn catalog_escapes_pipes_and_headers() {
        let text = build_library_text(&[song(7)]);
        assert!(text.contains("7|歌/名|歌手|3"));
        assert!(text.starts_with("# AI本地音乐曲库"));
        assert!(!text.contains("专辑"));
    }

    #[test]
    fn system_prompt_contains_rules_and_catalog() {
        let prompt = build_system_prompt(&[song(1)]);
        assert!(prompt.contains("tags"));
        assert!(prompt.contains("1|歌/名|歌手|3"));
        assert!(prompt.contains("【本地曲库文件】"));
    }

    #[test]
    fn user_message_contains_count_theme_and_custom_rules() {
        let user = build_user_message(20, "夜跑", "不要推荐英文歌");
        assert!(user.contains("挑选 20 首"));
        assert!(user.contains("推荐主题：「夜跑」"));
        assert!(user.contains("不要推荐英文歌"));
    }

    #[test]
    fn export_prompt_contains_task_and_rules() {
        let prompt = build_export_prompt(12, "", "");
        assert!(prompt.contains("挑选 12 首"));
        assert!(prompt.contains("附件"));
        assert!(prompt.contains("tags"));
    }
}
