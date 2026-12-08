use crate::ai::{
    self, AiEvent, AiLibraryExport, AiOptions, AiRecommendationResult, AiSettingsView,
};
use crate::error::AppError;
use crate::state::AppState;
use tauri::State;
use tauri::ipc::Channel;

fn settings_view(state: &State<'_, AppState>) -> AiSettingsView {
    let config = state.settings.ai_config();
    AiSettingsView {
        base_url: config.base_url,
        model: config.model,
        custom_prompt: config.custom_prompt,
        has_key: state.secrets.has_key(),
        keyring_available: state.secrets.keyring_available(),
    }
}

#[tauri::command]
pub fn ai_settings_get(state: State<'_, AppState>) -> AiSettingsView {
    settings_view(&state)
}

#[tauri::command]
pub fn ai_settings_update(
    state: State<'_, AppState>,
    base_url: String,
    model: String,
    custom_prompt: String,
) -> Result<AiSettingsView, AppError> {
    state
        .settings
        .update_ai_config(base_url, model, custom_prompt)?;
    Ok(settings_view(&state))
}

#[tauri::command]
pub fn ai_set_api_key(state: State<'_, AppState>, key: String) -> Result<AiSettingsView, AppError> {
    state.secrets.set(&key)?;
    Ok(settings_view(&state))
}

#[tauri::command]
pub fn ai_clear_api_key(state: State<'_, AppState>) -> Result<AiSettingsView, AppError> {
    state.secrets.clear()?;
    Ok(settings_view(&state))
}

#[tauri::command]
pub async fn ai_test_connection(state: State<'_, AppState>) -> Result<String, AppError> {
    let config = state.settings.ai_config();
    let key = state
        .secrets
        .get()
        .ok_or_else(|| AppError::new("ai_config", "请先填写 DeepSeek API Key"))?;
    ai::client::test_connection(&config.base_url, &config.model, &key).await
}

#[tauri::command]
pub async fn ai_generate(
    state: State<'_, AppState>,
    options: AiOptions,
    on_event: Channel<AiEvent>,
) -> Result<AiRecommendationResult, AppError> {
    let db = state.db.clone();
    let config = state.settings.ai_config();
    let key = state.secrets.get();
    ai::generate(&db, &config, key, &options, &on_event).await
}

#[tauri::command]
pub fn ai_last_result(
    state: State<'_, AppState>,
) -> Result<Option<AiRecommendationResult>, AppError> {
    ai::last_result(&state.db)
}

#[tauri::command]
pub fn ai_import_external_text(
    state: State<'_, AppState>,
    text: String,
) -> Result<AiRecommendationResult, AppError> {
    ai::import_external(&state.db, &text)
}

#[tauri::command]
pub fn ai_import_external_file(
    state: State<'_, AppState>,
    path: String,
) -> Result<AiRecommendationResult, AppError> {
    let text = std::fs::read_to_string(&path)
        .map_err(|error| AppError::new("io", format!("读取文件失败：{error}")))?;
    ai::import_external(&state.db, &text)
}

#[tauri::command]
pub fn ai_build_library(
    state: State<'_, AppState>,
    options: AiOptions,
) -> Result<AiLibraryExport, AppError> {
    let config = state.settings.ai_config();
    ai::build_library_export(&state.db, &options, &config)
}

#[tauri::command]
pub fn ai_save_library(
    state: State<'_, AppState>,
    options: AiOptions,
    path: String,
) -> Result<(), AppError> {
    let config = state.settings.ai_config();
    ai::save_library_file(&state.db, &options, &config, &path)
}
