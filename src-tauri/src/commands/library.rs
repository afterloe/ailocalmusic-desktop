use crate::error::AppError;
use crate::library::{self, ScanEvent, ScanSummary};
use crate::models::{SongDto, SongSort};
use crate::state::AppState;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, State};

#[tauri::command]
pub fn library_list(
    state: State<'_, AppState>,
    query: Option<String>,
    sort: Option<SongSort>,
) -> Result<Vec<SongDto>, AppError> {
    state
        .db
        .query_songs(query.as_deref().unwrap_or(""), sort.unwrap_or_default())
}

#[tauri::command]
pub fn library_folders(state: State<'_, AppState>) -> Vec<String> {
    state.settings.scan_folders()
}

#[tauri::command]
pub fn library_set_favorite(
    state: State<'_, AppState>,
    id: i64,
    favorite: bool,
) -> Result<(), AppError> {
    state.db.set_favorite(id, favorite)
}

#[tauri::command]
pub fn library_favorites(
    state: State<'_, AppState>,
    query: Option<String>,
    sort: Option<SongSort>,
) -> Result<Vec<SongDto>, AppError> {
    state
        .db
        .query_favorites(query.as_deref().unwrap_or(""), sort.unwrap_or_default())
}

#[tauri::command]
pub fn library_add_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<String>, AppError> {
    state.settings.add_scan_folder(path)
}

#[tauri::command]
pub fn library_remove_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<Vec<String>, AppError> {
    state.settings.remove_scan_folder(&path)
}

#[tauri::command]
pub async fn library_scan(
    app: AppHandle,
    state: State<'_, AppState>,
    on_event: Channel<ScanEvent>,
) -> Result<ScanSummary, AppError> {
    let folders = state.settings.scan_folders();
    if folders.is_empty() {
        return Err(AppError::new("no_folders", "请先添加音乐文件夹"));
    }
    let db = state.db.clone();
    let summary = tauri::async_runtime::spawn_blocking(move || {
        library::scan(&db, &folders, |event| {
            let _ = on_event.send(event);
        })
    })
    .await
    .map_err(|error| AppError::new("scan", error.to_string()))??;

    let _ = app.emit("library://changed", serde_json::json!({ "reason": "scan" }));
    Ok(summary)
}
