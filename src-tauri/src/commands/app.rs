use crate::db::LibraryStats;
use crate::error::AppError;
use crate::state::AppState;
use serde::Serialize;
use tauri::State;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "AI 本地音乐播放器".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettingsView {
    pub close_to_tray: bool,
    pub auto_check_update: bool,
    pub update_endpoint: String,
}

#[tauri::command]
pub fn app_settings_get(state: State<'_, AppState>) -> AppSettingsView {
    let preferences = state.settings.app_preferences();
    AppSettingsView {
        close_to_tray: preferences.close_to_tray,
        auto_check_update: preferences.auto_check_update,
        update_endpoint: preferences.update_endpoint,
    }
}

#[tauri::command]
pub fn app_settings_update(
    state: State<'_, AppState>,
    close_to_tray: bool,
    auto_check_update: bool,
    update_endpoint: String,
) -> Result<AppSettingsView, AppError> {
    let preferences =
        state
            .settings
            .update_app_preferences(close_to_tray, auto_check_update, update_endpoint)?;
    Ok(AppSettingsView {
        close_to_tray: preferences.close_to_tray,
        auto_check_update: preferences.auto_check_update,
        update_endpoint: preferences.update_endpoint,
    })
}

#[tauri::command]
pub fn library_stats(state: State<'_, AppState>) -> Result<LibraryStats, AppError> {
    state.db.library_stats()
}
