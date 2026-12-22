use crate::ai::{
    self, AiEvent, AiLibraryExport, AiOptions, AiRecommendationResult, AiSettingsView,
    AiTasteTagsView,
};
use crate::db::TokenUsageRow;
use crate::error::AppError;
use crate::state::AppState;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;
use tauri::ipc::Channel;

/// 听歌历史变化后自动重算口味标签的最小间隔，避免频繁请求模型
const TASTE_TAGS_COOLDOWN_MS: i64 = 5 * 60 * 1000;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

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
    let outcome = ai::client::test_connection(&config.base_url, &config.model, &key).await?;
    let _ = state.db.add_token_usage(
        &config.model,
        outcome.prompt_tokens,
        outcome.completion_tokens,
        outcome.total_tokens,
    );
    Ok(outcome.message)
}

/// 查询接口当前可用的模型列表；未配置 Key 时返回空列表
#[tauri::command]
pub async fn ai_list_models(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    let config = state.settings.ai_config();
    let Some(key) = state.secrets.get().filter(|key| !key.trim().is_empty()) else {
        return Ok(Vec::new());
    };
    ai::client::list_models(&config.base_url, &key).await
}

/// since_ms 以来（本地日期聚合）的 token 消耗明细，供近 7 天柱状图使用
#[tauri::command]
pub fn ai_token_usage(
    state: State<'_, AppState>,
    since_ms: i64,
) -> Result<Vec<TokenUsageRow>, AppError> {
    state.db.token_usage_since(since_ms)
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
    let result = ai::generate(&db, &config, key, &options, &on_event).await?;
    // 推荐结果里的口味标签同步为「我的」页当前标签
    if !result.tags.is_empty()
        && let (Ok(overview), Ok(latest)) = (db.history_overview(), db.latest_played_at())
    {
        let signature = format!("{}:{}", overview.total_plays, latest);
        let _ = state
            .settings
            .set_taste_tags(result.tags.clone(), signature, now_ms());
    }
    Ok(result)
}

/// 按最近 7 天听歌历史生成/读取口味标签；未配置 Key、无历史或请求失败时返回缓存
#[tauri::command]
pub async fn ai_taste_tags(state: State<'_, AppState>) -> Result<AiTasteTagsView, AppError> {
    let (cached, cached_sig, cached_at) = state.settings.taste_tags_state();
    let cached_view = || AiTasteTagsView {
        tags: cached.clone(),
        updated_at: cached_at,
    };
    let overview = match state.db.history_overview() {
        Ok(value) => value,
        Err(_) => return Ok(cached_view()),
    };
    if overview.total_plays == 0 {
        return Ok(cached_view());
    }
    let latest = state.db.latest_played_at().unwrap_or(0);
    let signature = format!("{}:{}", overview.total_plays, latest);
    let now = now_ms();
    if cached_sig == signature {
        return Ok(cached_view());
    }
    // 历史变了也要等冷却期结束再请求，避免连续切歌时频繁调用模型
    if cached_at > 0 && now - cached_at < TASTE_TAGS_COOLDOWN_MS {
        return Ok(cached_view());
    }
    let Some(key) = state.secrets.get().filter(|key| !key.trim().is_empty()) else {
        return Ok(cached_view());
    };
    let config = state.settings.ai_config();
    match ai::generate_taste_tags(&state.db, &config, &key).await {
        Ok(tags) if !tags.is_empty() => {
            let _ = state.settings.set_taste_tags(tags.clone(), signature, now);
            Ok(AiTasteTagsView {
                tags,
                updated_at: now,
            })
        }
        _ => {
            // 失败也记录时间，避免断网时频繁重试；保留旧标签
            let _ = state.settings.touch_taste_tags_at(now);
            Ok(AiTasteTagsView {
                tags: cached,
                updated_at: now,
            })
        }
    }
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
