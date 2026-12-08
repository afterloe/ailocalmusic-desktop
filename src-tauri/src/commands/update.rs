use crate::error::AppError;
use crate::state::AppState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Update, Updater, UpdaterExt};
use url::Url;

// The signing public key lives in `tauri.conf.json` (`plugins.updater.pubkey`)
// so there is a single source of truth for release builds.

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckDto {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub date: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct UpdateProgress {
    downloaded: u64,
    total: Option<u64>,
}

fn build_updater(app: &AppHandle, state: &State<'_, AppState>) -> Result<Updater, AppError> {
    let endpoint = state.settings.app_preferences().update_endpoint;
    if endpoint.is_empty() {
        return Err(AppError::new(
            "update",
            "请先在“设置 → 关于与更新”中填写更新源（latest.json 地址）",
        ));
    }
    let url = Url::parse(&endpoint)
        .map_err(|error| AppError::new("update", format!("更新源地址无效：{error}")))?;
    app.updater_builder()
        .endpoints(vec![url])
        .map_err(|error| AppError::new("update", format!("更新源不可用：{error}")))?
        .build()
        .map_err(|error| AppError::new("update", format!("更新检查初始化失败：{error}")))
}

#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateCheckDto, AppError> {
    let updater = build_updater(&app, &state)?;
    drop(state);
    let current_version = app.package_info().version.to_string();
    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateCheckDto {
            available: true,
            current_version,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            date: update.date.map(|value| value.to_string()),
        }),
        Ok(None) => Ok(UpdateCheckDto {
            available: false,
            current_version,
            version: None,
            notes: None,
            date: None,
        }),
        Err(error) => Err(AppError::new("update", format!("检查更新失败：{error}"))),
    }
}

#[tauri::command]
pub async fn update_install(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<UpdateCheckDto, AppError> {
    let updater = build_updater(&app, &state)?;
    drop(state);
    let current_version = app.package_info().version.to_string();
    let Some(update): Option<Update> = updater
        .check()
        .await
        .map_err(|error| AppError::new("update", format!("检查更新失败：{error}")))?
    else {
        return Ok(UpdateCheckDto {
            available: false,
            current_version,
            version: None,
            notes: None,
            date: None,
        });
    };
    let info = UpdateCheckDto {
        available: true,
        current_version,
        version: Some(update.version.clone()),
        notes: update.body.clone(),
        date: update.date.map(|value| value.to_string()),
    };
    let progress_app = app.clone();
    update
        .download_and_install(
            move |downloaded, total| {
                let _ = progress_app.emit(
                    "update://progress",
                    UpdateProgress {
                        downloaded: downloaded as u64,
                        total,
                    },
                );
            },
            || {},
        )
        .await
        .map_err(|error| AppError::new("update", format!("安装更新失败：{error}")))?;
    Ok(info)
}
