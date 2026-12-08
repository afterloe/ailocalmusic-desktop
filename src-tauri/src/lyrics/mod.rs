use crate::db::Db;
use crate::error::AppError;
use crate::models::LyricLineDto;
use lofty::file::TaggedFileExt;
use lofty::tag::ItemKey;
use regex::Regex;
use serde::Serialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsDto {
    pub lines: Vec<LyricLineDto>,
    pub offset_ms: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsImportSummary {
    pub total: usize,
    pub matched: usize,
    pub skipped: usize,
}

/// Find a `.lrc` next to the audio file, ignoring case in the extension and
/// stem. Windows paths are case-insensitive in practice but users rename files
/// freely, so compare lowercased stems.
pub fn sidecar_lrc(audio_path: &Path) -> Option<PathBuf> {
    let parent = audio_path.parent()?;
    let stem = audio_path.file_stem()?.to_string_lossy().to_lowercase();
    for entry in std::fs::read_dir(parent).ok()?.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_lrc = path
            .extension()
            .map(|extension| extension.to_string_lossy().eq_ignore_ascii_case("lrc"))
            .unwrap_or(false);
        if !is_lrc {
            continue;
        }
        if path
            .file_stem()
            .map(|file_stem| file_stem.to_string_lossy().to_lowercase() == stem)
            .unwrap_or(false)
        {
            return Some(path);
        }
    }
    None
}

pub fn embedded_lyrics(audio_path: &Path) -> Option<String> {
    let parsed = lofty::read_from_path(audio_path).ok()?;
    let tag = parsed.primary_tag().or_else(|| parsed.first_tag())?;
    let lyrics = tag
        .get_string(ItemKey::Lyrics)
        .or_else(|| tag.get_string(ItemKey::UnsyncLyrics))?;
    let text = lyrics.trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// Load lyrics without touching the database: sidecar first (a user-edited
/// file should win), then embedded tag text.
pub fn load_for_song(audio_path: &Path) -> Option<String> {
    if let Some(path) = sidecar_lrc(audio_path) {
        if let Ok(bytes) = std::fs::read(&path) {
            let text = crate::text::decode_text(&bytes);
            if !parse_lrc(&text).is_empty() {
                return Some(text);
            }
        }
    }
    embedded_lyrics(audio_path).filter(|text| !parse_lrc(text).is_empty())
}

/// Import one or more `.lrc` files, or directories containing them. Files are
/// matched against the local library by audio file stem or song title.
pub fn import_paths(db: &Db, paths: &[String]) -> Result<LyricsImportSummary, AppError> {
    let songs = db.song_files()?;
    let mut lookup: HashMap<String, i64> = HashMap::new();
    for (id, uri, title) in songs {
        if let Some(stem) = Path::new(&uri).file_stem() {
            lookup
                .entry(stem.to_string_lossy().trim().to_lowercase())
                .or_insert(id);
        }
        let title = title.trim().to_lowercase();
        if !title.is_empty() {
            lookup.entry(title).or_insert(id);
        }
    }

    let mut files = Vec::new();
    for raw in paths {
        let path = Path::new(raw);
        if path.is_dir() {
            for entry in walkdir::WalkDir::new(path)
                .follow_links(false)
                .into_iter()
                .flatten()
            {
                if entry.file_type().is_file()
                    && entry
                        .path()
                        .extension()
                        .map(|value| value.to_string_lossy().eq_ignore_ascii_case("lrc"))
                        .unwrap_or(false)
                {
                    files.push(entry.path().to_path_buf());
                }
            }
        } else if path.is_file()
            && path
                .extension()
                .map(|value| value.to_string_lossy().eq_ignore_ascii_case("lrc"))
                .unwrap_or(false)
        {
            files.push(path.to_path_buf());
        }
    }

    let total = files.len();
    let mut matched = 0;
    for file in files {
        let Some(stem) = file.file_stem() else {
            continue;
        };
        let key = stem.to_string_lossy().trim().to_lowercase();
        let Some(song_id) = lookup.get(&key).copied() else {
            continue;
        };
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        let text = crate::text::decode_text(&bytes);
        if text.trim().is_empty() || parse_lrc(&text).is_empty() {
            continue;
        }
        if db.set_lyrics(song_id, &text, 0).is_ok() {
            matched += 1;
        }
    }
    Ok(LyricsImportSummary {
        total,
        matched,
        skipped: total.saturating_sub(matched),
    })
}

pub fn parse_lrc(text: &str) -> Vec<LyricLineDto> {
    parse_with_offset(text, 0).lines
}

fn tag_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\[(\d{1,3}):(\d{1,2})(?:[.:](\d{1,3}))?\]").expect("valid lrc regex")
    })
}

fn offset_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[offset:\s*([+-]?\d+)\s*\]").expect("valid offset regex"))
}

pub fn parse_with_offset(text: &str, base_offset_ms: i64) -> LyricsDto {
    let file_offset = offset_regex()
        .captures(text)
        .and_then(|captures| captures.get(1))
        .and_then(|value| value.as_str().parse::<i64>().ok())
        .unwrap_or(0);
    let mut lines = Vec::new();
    let regex = tag_regex();
    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        let mut times = Vec::new();
        for captures in regex.captures_iter(line) {
            let minutes = captures
                .get(1)
                .and_then(|value| value.as_str().parse::<i64>().ok())
                .unwrap_or(0);
            let seconds = captures
                .get(2)
                .and_then(|value| value.as_str().parse::<i64>().ok())
                .unwrap_or(0);
            let fraction = captures
                .get(3)
                .map(|value| {
                    let raw = value.as_str();
                    let padded = if raw.len() == 1 {
                        format!("{raw}00")
                    } else if raw.len() == 2 {
                        format!("{raw}0")
                    } else {
                        raw.to_string()
                    };
                    padded
                        .chars()
                        .take(3)
                        .collect::<String>()
                        .parse::<i64>()
                        .unwrap_or(0)
                })
                .unwrap_or(0);
            times.push(minutes * 60_000 + seconds * 1000 + fraction);
        }
        if times.is_empty() {
            continue;
        }
        let content = regex.replace_all(line, "").trim().to_string();
        for time in times {
            lines.push(LyricLineDto {
                time_ms: (time + file_offset + base_offset_ms).max(0),
                text: content.clone(),
            });
        }
    }
    lines.sort_by_key(|line| line.time_ms);
    lines.dedup_by(|left, right| left.time_ms == right.time_ms && left.text == right.text);
    LyricsDto {
        lines,
        offset_ms: base_offset_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_timestamps_and_offset() {
        let parsed = parse_lrc("[offset:500]\n[00:01.00][00:03.500]Hello\n[00:02.25]World\n");
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].time_ms, 1500);
        assert_eq!(parsed[1].time_ms, 2750);
        assert_eq!(parsed[2].text, "Hello");
        assert_eq!(parsed[2].time_ms, 4000);
    }
}
