use crate::error::AppError;
use crate::lyrics::{self, LyricsDto, LyricsImportSummary};
use crate::state::AppState;
use std::path::Path;
use tauri::State;

#[tauri::command]
pub fn lyrics_get(state: State<'_, AppState>, song_id: i64) -> Result<Option<LyricsDto>, AppError> {
    if let Some(record) = state.db.get_lyrics(song_id)? {
        return Ok(Some(lyrics::parse_with_offset(
            &record.content,
            record.offset_ms,
        )));
    }
    // Nothing in the database yet: pick up a sidecar `.lrc` (the user may
    // have added it after the last scan) or embedded tag lyrics, then cache it.
    let Some(song) = state.db.get_song_record(song_id)? else {
        return Ok(None);
    };
    let Some(content) = lyrics::load_for_song(Path::new(&song.uri)) else {
        return Ok(None);
    };
    state.db.set_lyrics(song_id, &content, 0)?;
    Ok(Some(lyrics::parse_with_offset(&content, 0)))
}

#[tauri::command]
pub fn lyrics_import_batch(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<LyricsImportSummary, AppError> {
    if paths.is_empty() {
        return Err(AppError::new("lyrics", "没有选择歌词文件或文件夹"));
    }
    lyrics::import_paths(&state.db, &paths)
}

#[tauri::command]
pub fn lyrics_import(
    state: State<'_, AppState>,
    song_id: i64,
    path: String,
) -> Result<LyricsDto, AppError> {
    let bytes = std::fs::read(&path)
        .map_err(|error| AppError::new("io", format!("读取歌词失败：{error}")))?;
    let content = crate::text::decode_text(&bytes);
    if content.trim().is_empty() {
        return Err(AppError::new("lyrics", "歌词文件为空"));
    }
    state.db.set_lyrics(song_id, &content, 0)?;
    Ok(lyrics::parse_with_offset(&content, 0))
}

#[tauri::command]
pub fn lyrics_set_offset(
    state: State<'_, AppState>,
    song_id: i64,
    offset_ms: i64,
) -> Result<LyricsDto, AppError> {
    let Some(record) = state.db.get_lyrics(song_id)? else {
        return Err(AppError::new("lyrics", "当前歌曲还没有歌词"));
    };
    state.db.set_lyrics_offset(song_id, offset_ms)?;
    Ok(lyrics::parse_with_offset(&record.content, offset_ms))
}

#[tauri::command]
pub fn lyrics_delete(state: State<'_, AppState>, song_id: i64) -> Result<(), AppError> {
    state.db.delete_lyrics(song_id)
}
