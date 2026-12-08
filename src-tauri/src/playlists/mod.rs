use crate::db::Db;
use crate::error::AppError;
use crate::models::{SongDto, SongSort};
use crate::text::decode_text;
use serde::Serialize;
use std::collections::HashSet;
use std::path::Path;

const MAX_FILES: usize = 20;
const SEPARATORS: [&str; 22] = [
    " - ", " – ", " — ", " | ", " / ", " ~ ", "－", "—", "–", "-", "|", "｜", "_", "/", "\\", ",",
    "，", "、", ":", "：", "~", "〜",
];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TxtImportSummary {
    pub files: usize,
    pub total: usize,
    pub matched: usize,
    pub skipped_files: usize,
    pub playlist_names: Vec<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TxtImportEvent {
    Started {
        files: usize,
    },
    Reading {
        index: usize,
        total: usize,
        file: String,
    },
    Writing {
        index: usize,
        total: usize,
        name: String,
        matched: usize,
    },
    Finished {
        summary: TxtImportSummary,
    },
}

#[derive(Clone, Debug)]
struct ParsedLine {
    value: String,
    candidates: Vec<(String, String)>,
}

#[derive(Clone, Debug, Default)]
struct ParsedContent {
    header_name: String,
    lines: Vec<ParsedLine>,
}

pub fn import_files<F>(db: &Db, paths: &[String], mut emit: F) -> Result<TxtImportSummary, AppError>
where
    F: FnMut(TxtImportEvent),
{
    let paths: Vec<&String> = paths.iter().take(MAX_FILES).collect();
    let songs = db.query_songs("", SongSort::Title)?;
    let mut summary = TxtImportSummary {
        files: paths.len(),
        total: 0,
        matched: 0,
        skipped_files: 0,
        playlist_names: Vec::new(),
    };
    emit(TxtImportEvent::Started { files: paths.len() });

    for (index, path) in paths.iter().enumerate() {
        let file_name = Path::new(path.as_str())
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string());
        emit(TxtImportEvent::Reading {
            index: index + 1,
            total: summary.files,
            file: file_name.clone(),
        });
        let bytes = match std::fs::read(path.as_str()) {
            Ok(bytes) => bytes,
            Err(error) => {
                log::warn!("txt import read failed for {file_name}: {error}");
                summary.skipped_files += 1;
                continue;
            }
        };
        let content = decode_text(&bytes);
        let parsed = parse_content(&content);
        summary.total += parsed.lines.len();
        let mut ids = Vec::new();
        let mut seen = HashSet::new();
        for line in &parsed.lines {
            let mut matched = None;
            for (title, artist) in &line.candidates {
                matched = match_song(&songs, title, artist);
                if matched.is_some() {
                    break;
                }
            }
            if matched.is_none() {
                matched = match_line(&songs, &line.value);
            }
            if let Some(id) = matched {
                if seen.insert(id) {
                    ids.push(id);
                }
            }
        }
        if ids.is_empty() {
            summary.skipped_files += 1;
            continue;
        }
        let stem = Path::new(path.as_str())
            .file_stem()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        let name = if !parsed.header_name.trim().is_empty() {
            parsed.header_name.trim().to_string()
        } else if !stem.trim().is_empty() {
            stem
        } else {
            "导入歌单".to_string()
        };
        let playlist_id = db.create_playlist(&name)?;
        let added = db.add_songs_to_playlist(playlist_id, &ids)?;
        summary.matched += added;
        summary.playlist_names.push(name.clone());
        emit(TxtImportEvent::Writing {
            index: index + 1,
            total: summary.files,
            name,
            matched: added,
        });
    }

    emit(TxtImportEvent::Finished {
        summary: summary.clone(),
    });
    Ok(summary)
}

pub fn export_txt(db: &Db, playlist_id: i64, path: &str) -> Result<(), AppError> {
    let detail = db
        .playlist_detail(playlist_id)?
        .ok_or_else(|| AppError::new("playlist", "歌单不存在"))?;
    if detail.songs.is_empty() {
        return Err(AppError::new("playlist", "歌单为空，无法导出"));
    }
    let mut content = String::new();
    content.push_str("# 歌单：");
    content.push_str(&detail.playlist.name);
    content.push('\n');
    content.push_str("# 每行格式：歌曲标题<TAB>艺术家\n");
    for song in detail.songs {
        content.push_str(song.title.trim());
        content.push('\t');
        content.push_str(song.artist.trim());
        content.push('\n');
    }
    std::fs::write(path, content)?;
    Ok(())
}

fn parse_content(content: &str) -> ParsedContent {
    let mut parsed = ParsedContent::default();
    let text = content.strip_prefix('\u{feff}').unwrap_or(content);
    for raw in text.split('\n') {
        let line = raw.trim_end_matches('\r').trim();
        if line.is_empty() {
            continue;
        }
        let header = extract_header_name(line);
        if !header.is_empty() {
            if parsed.header_name.is_empty() {
                parsed.header_name = header;
            }
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let Some(parsed_line) = parse_line(line) else {
            continue;
        };
        parsed.lines.push(parsed_line);
    }
    parsed
}

fn extract_header_name(line: &str) -> String {
    if let (Some(start), Some(end)) = (line.find('【'), line.find('】')) {
        if end > start {
            return line[start + 3..end].trim().to_string();
        }
    }
    let mut text = line.trim();
    if let Some(stripped) = text.strip_prefix('#') {
        text = stripped.trim();
    }
    if let Some(rest) = text.strip_prefix("歌单") {
        let rest = rest.trim();
        if let Some(rest) = rest.strip_prefix('：').or_else(|| rest.strip_prefix(':')) {
            return rest.trim().to_string();
        }
    }
    String::new()
}

fn is_all_digits(value: &str) -> bool {
    !value.is_empty() && value.chars().all(|ch| ch.is_ascii_digit())
}

fn strip_index_prefix(value: &str) -> String {
    let mut text = value.trim();
    let openers = [('[', ']'), ('【', '】'), ('(', ')'), ('（', '）')];
    for (open, close) in openers {
        if text.starts_with(open) {
            if let Some(end) = text[open.len_utf8()..].find(close) {
                let inner_end = open.len_utf8() + end;
                if is_all_digits(text[open.len_utf8()..inner_end].trim()) {
                    let rest = text[inner_end + close.len_utf8()..].trim();
                    if !rest.is_empty() {
                        let mark = rest.chars().next().unwrap_or(' ');
                        if matches!(mark, '.' | '、' | '．' | ')' | '）' | ':' | '：') {
                            return rest[mark.len_utf8()..].trim().to_string();
                        }
                    }
                    return rest.to_string();
                }
            }
        }
    }
    let digits: usize = text.chars().take_while(|ch| ch.is_ascii_digit()).count();
    if digits == 0 {
        return text.to_string();
    }
    let byte_end: usize = text
        .char_indices()
        .nth(digits)
        .map(|(index, _)| index)
        .unwrap_or(text.len());
    let mut rest = text[byte_end..].trim();
    if let Some(mark) = rest.chars().next() {
        if matches!(mark, '.' | '、' | '．' | ')' | '）' | ':' | '：') {
            rest = rest[mark.len_utf8()..].trim();
            text = rest;
        }
    }
    text.to_string()
}

fn is_duration_token(token: &str) -> bool {
    let mut text = token.trim();
    for pair in [('(', ')'), ('（', '）'), ('[', ']'), ('【', '】')] {
        if text.starts_with(pair.0) && text.ends_with(pair.1) && text.len() > 2 {
            text = &text[pair.0.len_utf8()..text.len() - pair.1.len_utf8()];
            break;
        }
    }
    if text.len() < 4 {
        return false;
    }
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() != 2 || parts[0].len() < 1 || parts[0].len() > 3 || parts[1].len() != 2 {
        return false;
    }
    if !is_all_digits(parts[0]) || !is_all_digits(parts[1]) {
        return false;
    }
    let seconds = parts[1].parse::<u32>().unwrap_or(60);
    seconds < 60
}

fn strip_trailing_duration(value: &str) -> String {
    let text = value.trim();
    if let Some((head, tail)) = text.rsplit_once(' ') {
        if is_duration_token(tail) {
            return head.trim().to_string();
        }
    }
    let openers = ['(', '（', '[', '【'];
    let mut last_open = None;
    for (index, ch) in text.char_indices() {
        if openers.contains(&ch) {
            last_open = Some(index);
        }
    }
    if let Some(index) = last_open {
        if is_duration_token(&text[index..]) {
            return text[..index].trim().to_string();
        }
    }
    text.to_string()
}

fn strip_decorations(value: &str) -> String {
    let mut text = value.trim().to_string();
    for bullet in ["- ", "– ", "— ", "• ", "· ", "* "] {
        if let Some(rest) = text.strip_prefix(bullet) {
            text = rest.trim().to_string();
            break;
        }
    }
    let chars: Vec<char> = text.chars().collect();
    if chars.len() >= 2 {
        let first = chars[0];
        let last = chars[chars.len() - 1];
        if matches!(
            (first, last),
            ('"', '"') | ('\'', '\'') | ('“', '”') | ('‘', '’') | ('「', '」') | ('『', '』')
        ) {
            text = chars[1..chars.len() - 1]
                .iter()
                .collect::<String>()
                .trim()
                .to_string();
        }
    }
    text
}

fn parse_line(line: &str) -> Option<ParsedLine> {
    let value = line.trim();
    if value.is_empty() || value.starts_with('#') || !extract_header_name(value).is_empty() {
        return None;
    }
    if !value.contains('\t') && !value.contains(" - ") && value.chars().count() <= 16 {
        if value.ends_with('首') {
            return None;
        }
    }
    let without_index = strip_index_prefix(value);
    let without_duration = strip_trailing_duration(&without_index);
    let without_decorations = strip_decorations(&without_duration);
    if without_decorations.is_empty() {
        return None;
    }
    let candidates = build_candidates(&without_decorations);
    if candidates.is_empty() {
        return None;
    }
    Some(ParsedLine {
        value: without_decorations,
        candidates,
    })
}

fn add_candidate(
    entries: &mut Vec<(String, String)>,
    seen: &mut HashSet<String>,
    title: &str,
    artist: &str,
) {
    let title = title.trim();
    let artist = artist.trim();
    if title.is_empty() {
        return;
    }
    let key = format!("{}\u{1}{}", title.to_lowercase(), artist.to_lowercase());
    if seen.insert(key) {
        entries.push((title.to_string(), artist.to_string()));
    }
}

fn build_candidates(value: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();
    add_candidate(&mut entries, &mut seen, value, "");
    if value.contains('\t') {
        let parts: Vec<&str> = value.split('\t').collect();
        if parts.len() >= 2 {
            add_candidate(&mut entries, &mut seen, parts[0], parts[1]);
            add_candidate(&mut entries, &mut seen, parts[1], parts[0]);
        }
    }
    for separator in SEPARATORS {
        let mut positions = Vec::new();
        if let Some(last) = value.rfind(separator) {
            if last > 0 {
                positions.push(last);
            }
        }
        if let Some(first) = value.find(separator) {
            if first > 0 && !positions.contains(&first) {
                positions.push(first);
            }
        }
        for position in positions {
            let left = &value[..position];
            let right = &value[position + separator.len()..];
            add_candidate(&mut entries, &mut seen, left, right);
            add_candidate(&mut entries, &mut seen, right, left);
        }
    }
    if let Some(position) = value.rfind(' ') {
        if position > 0 {
            add_candidate(
                &mut entries,
                &mut seen,
                &value[..position],
                &value[position + 1..],
            );
            add_candidate(
                &mut entries,
                &mut seen,
                &value[position + 1..],
                &value[..position],
            );
        }
    }
    entries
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

fn match_song(songs: &[SongDto], title: &str, artist: &str) -> Option<i64> {
    let title_lower = title.trim().to_lowercase();
    let artist_lower = artist.trim().to_lowercase();
    if title_lower.is_empty() {
        return None;
    }
    if !artist_lower.is_empty() {
        if let Some(song) = songs.iter().find(|song| {
            song.title.trim().to_lowercase() == title_lower
                && song.artist.trim().to_lowercase() == artist_lower
        }) {
            return Some(song.id);
        }
    }
    if let Some(song) = songs
        .iter()
        .find(|song| song.title.trim().to_lowercase() == title_lower)
    {
        return Some(song.id);
    }
    let norm_title = normalize(title);
    let norm_artist = normalize(artist);
    if norm_title.is_empty() {
        return None;
    }
    if !norm_artist.is_empty() {
        if let Some(song) = songs.iter().find(|song| {
            normalize(&song.title) == norm_title && normalize(&song.artist) == norm_artist
        }) {
            return Some(song.id);
        }
    }
    if let Some(song) = songs
        .iter()
        .find(|song| normalize(&song.title) == norm_title)
    {
        return Some(song.id);
    }
    if norm_title.chars().count() >= 2 {
        let mut best: Option<(&SongDto, usize)> = None;
        for song in songs {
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
            return Some(song.id);
        }
    }
    None
}

fn match_line(songs: &[SongDto], value: &str) -> Option<i64> {
    let line = normalize(value);
    if line.chars().count() < 2 {
        return None;
    }
    let mut best: Option<(&SongDto, usize)> = None;
    for song in songs {
        let title = normalize(&song.title);
        if title.is_empty() {
            continue;
        }
        let artist = normalize(&song.artist);
        if !artist.is_empty() {
            if line == format!("{title}{artist}") || line == format!("{artist}{title}") {
                return Some(song.id);
            }
            if line.contains(&title) && line.contains(&artist) {
                let length = title.chars().count();
                if best
                    .map(|(_, best_length)| length < best_length)
                    .unwrap_or(true)
                {
                    best = Some((song, length));
                }
            }
        } else if line == title {
            return Some(song.id);
        }
    }
    best.map(|(song, _)| song.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use encoding_rs::GBK;

    fn song(id: i64, title: &str, artist: &str) -> SongDto {
        SongDto {
            id,
            title: title.to_string(),
            artist: artist.to_string(),
            album: String::new(),
            duration_ms: 0,
            favorite: false,
            play_count: 0,
        }
    }

    #[test]
    fn decodes_utf8_bom_and_gbk() {
        assert_eq!(decode_text(&[0xEF, 0xBB, 0xBF, b'A']), "A");
        let (encoded, _, _) = GBK.encode("淘汰 - 陈奕迅");
        assert_eq!(decode_text(&encoded), "淘汰 - 陈奕迅");
    }

    #[test]
    fn parses_index_duration_and_header() {
        let parsed = parse_content("# 歌单：夜跑\n1. 淘汰 - 陈奕迅 04:13\n【示例】\n");
        assert_eq!(parsed.header_name, "夜跑");
        assert_eq!(parsed.lines.len(), 1);
        assert_eq!(parsed.lines[0].value, "淘汰 - 陈奕迅");
        assert!(
            parsed.lines[0]
                .candidates
                .contains(&("淘汰".to_string(), "陈奕迅".to_string()))
        );
    }

    #[test]
    fn matches_exact_reverse_and_containment() {
        let songs = vec![
            song(1, "淘汰", "陈奕迅"),
            song(2, "017-歌手 - 歌名", "某人"),
        ];
        assert_eq!(match_song(&songs, "淘汰", "陈奕迅"), Some(1));
        let reversed = build_candidates("陈奕迅 - 淘汰");
        assert!(
            reversed
                .iter()
                .any(|(title, artist)| { match_song(&songs, title, artist) == Some(1) })
        );
        assert_eq!(match_line(&songs, "淘汰 陈奕迅"), Some(1));
        assert_eq!(match_song(&songs, "歌名", "某人"), Some(2));
    }

    #[test]
    fn parses_common_separators() {
        for line in [
            "淘汰 - 陈奕迅",
            "陈奕迅 - 淘汰",
            "淘汰–陈奕迅",
            "淘汰—陈奕迅",
            "淘汰\t陈奕迅",
            "淘汰 | 陈奕迅",
            "淘汰_陈奕迅",
        ] {
            let parsed = parse_line(line).expect(line);
            assert!(
                parsed
                    .candidates
                    .iter()
                    .any(|(title, artist)| title == "淘汰" && artist == "陈奕迅"),
                "failed for {line}: {:?}",
                parsed.candidates
            );
        }
    }
}
