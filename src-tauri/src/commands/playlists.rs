use crate::error::AppError;
use crate::models::{MoveDirection, PlaylistDetailDto, PlaylistDto};
use crate::playlists::{self, TxtImportEvent, TxtImportSummary};
use crate::state::AppState;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub fn playlist_list(state: State<'_, AppState>) -> Result<Vec<PlaylistDto>, AppError> {
    state.db.query_playlists()
}

#[tauri::command]
pub fn playlist_detail(
    state: State<'_, AppState>,
    id: i64,
) -> Result<Option<PlaylistDetailDto>, AppError> {
    state.db.playlist_detail(id)
}

#[tauri::command]
pub fn playlist_create(state: State<'_, AppState>, name: String) -> Result<i64, AppError> {
    state.db.create_playlist(name.trim())
}

#[tauri::command]
pub fn playlist_rename(state: State<'_, AppState>, id: i64, name: String) -> Result<(), AppError> {
    state.db.rename_playlist(id, name.trim())
}

#[tauri::command]
pub fn playlist_delete(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.db.delete_playlist(id)
}

#[tauri::command]
pub fn playlist_add_songs(
    state: State<'_, AppState>,
    id: i64,
    song_ids: Vec<i64>,
) -> Result<usize, AppError> {
    state.db.add_songs_to_playlist(id, &song_ids)
}

#[tauri::command]
pub fn playlist_remove_songs(
    state: State<'_, AppState>,
    id: i64,
    song_ids: Vec<i64>,
) -> Result<(), AppError> {
    state.db.remove_songs_from_playlist(id, &song_ids)
}

#[tauri::command]
pub fn playlist_move_song(
    state: State<'_, AppState>,
    id: i64,
    song_id: i64,
    direction: MoveDirection,
) -> Result<(), AppError> {
    state.db.move_playlist_song(id, song_id, direction)
}

#[tauri::command]
pub async fn playlist_import_txt(
    app: AppHandle,
    state: State<'_, AppState>,
    paths: Vec<String>,
    on_event: Channel<TxtImportEvent>,
) -> Result<TxtImportSummary, AppError> {
    if paths.is_empty() {
        return Err(AppError::new("txt", "没有选择 TXT 文件"));
    }
    let db = state.db.clone();
    let summary = tauri::async_runtime::spawn_blocking(move || {
        playlists::import_files(&db, &paths, |event| {
            let _ = on_event.send(event);
        })
    })
    .await
    .map_err(|error| AppError::new("txt", error.to_string()))??;
    let _ = app.emit("playlists://changed", serde_json::json!({}));
    Ok(summary)
}

#[tauri::command]
pub fn playlist_export_txt(
    state: State<'_, AppState>,
    id: i64,
    path: String,
) -> Result<(), AppError> {
    playlists::export_txt(&state.db, id, &path)
}
