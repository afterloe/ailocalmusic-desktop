use crate::models::SongDto;
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct ParsedRecommendation {
    pub summary: String,
    pub provider: String,
    pub tags: Vec<String>,
    pub items: Vec<crate::ai::model::AiItem>,
}

pub fn extract_json_value(text: &str) -> Option<Value> {
    let trimmed = strip_fences(text);
    if let Ok(value) = serde_json::from_str::<Value>(trimmed.trim()) {
        return Some(value);
    }
    let mut values = Vec::new();
    let stream = serde_json::Deserializer::from_str(&trimmed).into_iter::<Value>();
    for value in stream.flatten() {
        values.push(value);
    }
    if let Some(value) = values.iter().rev().find(|value| is_payload(value)) {
        return Some(value.clone());
    }
    if let Some(value) = values.iter().rev().find(|value| value.is_array()) {
        return Some(value.clone());
    }
    for (index, ch) in trimmed.char_indices() {
        if ch == '{' || ch == '[' {
            if let Ok(value) = serde_json::from_str::<Value>(&trimmed[index..]) {
                return Some(value);
            }
        }
    }
    None
}

fn strip_fences(text: &str) -> String {
    let trimmed = text.trim();
    let without_start = if let Some(rest) = trimmed.strip_prefix("```json") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("```") {
        rest
    } else {
        trimmed
    };
    let without_end = without_start
        .strip_suffix("```")
        .unwrap_or(without_start)
        .trim();
    without_end.to_string()
}

fn is_payload(value: &Value) -> bool {
    value.is_object()
        && (value.get("items").is_some()
            || value.get("songs").is_some()
            || value.get("recommendations").is_some())
}

pub fn resolve_payload(
    value: &Value,
    catalog: &[SongDto],
    fill_count: Option<usize>,
) -> ParsedRecommendation {
    let summary = value
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("为你推荐以下歌曲")
        .trim()
        .to_string();
    let provider = value
        .get("provider")
        .and_then(Value::as_str)
        .unwrap_or("DeepSeek")
        .trim()
        .to_string();
    let tags = parse_tags(value);
    let raw_items = items_from_value(value);
    let mut items = Vec::new();
    let mut seen = HashSet::new();
    let mut artists: HashMap<String, usize> = HashMap::new();
    for raw in raw_items {
        let Some(song) = resolve_song(&raw, catalog) else {
            continue;
        };
        if !seen.insert(song.id) {
            continue;
        }
        let artist_key = song.artist.trim().to_lowercase();
        let artist_count = artists.get(&artist_key).copied().unwrap_or(0);
        if !artist_key.is_empty() && artist_count >= 2 {
            continue;
        }
        let reason = raw
            .get("reason")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        if !artist_key.is_empty() {
            artists.insert(artist_key, artist_count + 1);
        }
        items.push(crate::ai::model::AiItem {
            song_id: song.id,
            title: song.title.clone(),
            artist: song.artist.clone(),
            reason: if reason.is_empty() {
                "为你推荐".to_string()
            } else {
                reason
            },
            duration_ms: song.duration_ms,
        });
    }

    if let Some(target) = fill_count {
        if items.len() < target {
            for song in catalog {
                if items.len() >= target {
                    break;
                }
                if seen.contains(&song.id) {
                    continue;
                }
                let artist_key = song.artist.trim().to_lowercase();
                if !artist_key.is_empty() && artists.get(&artist_key).copied().unwrap_or(0) >= 2 {
                    continue;
                }
                seen.insert(song.id);
                if !artist_key.is_empty() {
                    *artists.entry(artist_key).or_insert(0) += 1;
                }
                items.push(crate::ai::model::AiItem {
                    song_id: song.id,
                    title: song.title.clone(),
                    artist: song.artist.clone(),
                    reason: "为你补充的新鲜推荐".to_string(),
                    duration_ms: song.duration_ms,
                });
            }
        }
    }

    items.truncate(100);
    ParsedRecommendation {
        summary,
        provider,
        tags,
        items,
    }
}

/// 清洗模型返回的听歌口味标签：去空、截断、去重，最多 6 个
fn parse_tags(value: &Value) -> Vec<String> {
    let Some(array) = value.get("tags").and_then(Value::as_array) else {
        return Vec::new();
    };
    sanitize_tags(array)
}

fn sanitize_tags(array: &[Value]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut tags = Vec::new();
    for item in array {
        let Some(raw) = item.as_str() else {
            continue;
        };
        let mut tag = raw.trim().to_string();
        if tag.is_empty() {
            continue;
        }
        if tag.chars().count() > 12 {
            tag = tag.chars().take(12).collect();
        }
        if seen.insert(tag.clone()) {
            tags.push(tag);
        }
        if tags.len() >= 6 {
            break;
        }
    }
    tags
}

/// 解析独立的口味标签请求（{"tags":[...]}），兼容代码块与前后解释文字
pub fn extract_tags(text: &str) -> Vec<String> {
    let trimmed = strip_fences(text);
    if let Ok(value) = serde_json::from_str::<Value>(trimmed.trim()) {
        if value.get("tags").is_some() {
            return parse_tags(&value);
        }
        if let Some(array) = value.as_array() {
            return sanitize_tags(array);
        }
    }
    let stream = serde_json::Deserializer::from_str(&trimmed).into_iter::<Value>();
    for value in stream.flatten() {
        if value.get("tags").is_some() {
            return parse_tags(&value);
        }
    }
    Vec::new()
}

fn items_from_value(value: &Value) -> Vec<Value> {
    if let Some(array) = value.as_array() {
        return array.clone();
    }
    for key in ["items", "songs", "recommendations"] {
        if let Some(array) = value.get(key).and_then(Value::as_array) {
            return array.clone();
        }
    }
    Vec::new()
}

fn resolve_song<'a>(raw: &Value, catalog: &'a [SongDto]) -> Option<&'a SongDto> {
    for key in ["id", "songId", "index"] {
        if let Some(value) = raw.get(key) {
            let id = value
                .as_i64()
                .or_else(|| value.as_str().and_then(|text| text.parse::<i64>().ok()));
            if let Some(id) = id {
                if let Some(song) = catalog.iter().find(|song| song.id == id) {
                    return Some(song);
                }
            }
        }
    }
    let title = raw
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let artist = raw
        .get("artist")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if title.is_empty() {
        return None;
    }
    let title_lower = title.to_lowercase();
    let artist_lower = artist.to_lowercase();
    if !artist_lower.is_empty() {
        if let Some(song) = catalog.iter().find(|song| {
            song.title.trim().to_lowercase() == title_lower
                && song.artist.trim().to_lowercase() == artist_lower
        }) {
            return Some(song);
        }
    }
    if let Some(song) = catalog
        .iter()
        .find(|song| song.title.trim().to_lowercase() == title_lower)
    {
        return Some(song);
    }
    let norm_title = normalize(title);
    let norm_artist = normalize(artist);
    if norm_title.is_empty() {
        return None;
    }
    if !norm_artist.is_empty() {
        if let Some(song) = catalog.iter().find(|song| {
            normalize(&song.title) == norm_title && normalize(&song.artist) == norm_artist
        }) {
            return Some(song);
        }
    }
    if let Some(song) = catalog
        .iter()
        .find(|song| normalize(&song.title) == norm_title)
    {
        return Some(song);
    }
    if norm_title.chars().count() >= 2 {
        let mut best: Option<(&SongDto, usize)> = None;
        for song in catalog {
            let song_title = normalize(&song.title);
            if song_title.is_empty() {
                continue;
            }
            let title_hit = song_title.contains(&norm_title) || norm_title.contains(&song_title);
            if !title_hit {
                continue;
            }
            if !norm_artist.is_empty() {
                let artist_hit = song_title.contains(&norm_artist)
                    || normalize(&song.artist).contains(&norm_artist);
                if !artist_hit {
                    continue;
                }
            }
            let length = song_title.chars().count();
            if best
                .map(|(_, best_length)| length < best_length)
                .unwrap_or(true)
            {
                best = Some((song, length));
            }
        }
        if let Some((song, _)) = best {
            return Some(song);
        }
    }
    None
}

fn normalize(value: &str) -> String {
    let dropped = " ()（）[]【】「」『』<>《》\"'“”‘’,，、。.·•!！?？:：;；-—_－–=&+=~～|/\\\t";
    let mut output = String::new();
    for ch in value.to_lowercase().chars() {
        if !dropped.contains(ch) {
            output.push(ch);
        }
    }
    output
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
    fn parses_fenced_and_prose_json() {
        let value = extract_json_value(
            "好的，这是结果：\n```json\n{\"items\":[{\"id\":1,\"reason\":\"好听\"}]}\n```",
        )
        .expect("json");
        assert!(value.get("items").is_some());
        let bare = extract_json_value("[{\"id\":1}]").expect("array");
        assert!(bare.is_array());
    }

    #[test]
    fn resolves_by_id_and_title_and_fills() {
        let catalog = vec![song(1, "淘汰", "陈奕迅"), song(2, "晴天", "周杰伦")];
        let value: Value =
            serde_json::from_str(r#"{"summary":"推荐","items":[{"id":1,"reason":"经典"},{"title":"晴天","artist":"周杰伦"}]}"#).expect("json");
        let parsed = resolve_payload(&value, &catalog, Some(3));
        assert_eq!(parsed.summary, "推荐");
        assert_eq!(parsed.items.len(), 2);
        assert_eq!(parsed.items[0].song_id, 1);
        let filled = resolve_payload(
            &serde_json::from_str(r#"{"items":[]}"#).expect("json"),
            &catalog,
            Some(2),
        );
        assert_eq!(filled.items.len(), 2);
    }

    #[test]
    fn parses_and_sanitizes_tags() {
        let catalog = vec![song(1, "淘汰", "陈奕迅")];
        let value: Value = serde_json::from_str(
            r#"{"tags":["华语流行","","华语流行","这是一个超过十二个字的标签名用于测试截断","民谣"],"items":[{"id":1}]}"#,
        )
        .expect("json");
        let parsed = resolve_payload(&value, &catalog, None);
        assert_eq!(parsed.tags[0], "华语流行");
        assert_eq!(parsed.tags.len(), 3);
        assert!(parsed.tags.iter().all(|tag| tag.chars().count() <= 12));
        let extracted = extract_tags(&value.to_string());
        assert_eq!(extracted, parsed.tags);
    }
}
