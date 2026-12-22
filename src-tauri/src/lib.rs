mod ai;
mod commands;
mod db;
mod error;
mod library;
mod lyrics;
mod media;
mod models;
mod playback;
mod player;
mod playlists;
mod settings;
mod state;
mod text;

use std::path::PathBuf;
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let log_plugin = if std::env::var_os("AILOCALMUSIC_LOG_STDOUT").is_some() {
        tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .clear_targets()
            .target(tauri_plugin_log::Target::new(
                tauri_plugin_log::TargetKind::Stdout,
            ))
            .build()
    } else {
        tauri_plugin_log::Builder::default()
            .level(log::LevelFilter::Info)
            .build()
    };
    tauri::Builder::default()
        .plugin(log_plugin)
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if let Some(state) = window.try_state::<state::AppState>() {
                    if state.settings.close_to_tray() {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
            }
        })
        .setup(|app| {
            // Portable/test deployments can redirect the data directory. The
            // default remains the per-user application data folder.
            let data_dir = if let Some(path) = std::env::var_os("AILOCALMUSIC_DATA_DIR") {
                PathBuf::from(path)
            } else {
                app.path().app_data_dir().map_err(|error| {
                    error::AppError::new("paths", format!("无法定位应用数据目录: {error}"))
                })?
            };
            std::fs::create_dir_all(&data_dir)?;
            let db = Arc::new(db::Db::open(&data_dir.join("music.db"))?);
            if let Ok(removed) = db.purge_history(7) {
                if removed > 0 {
                    log::info!("purged {removed} expired history rows");
                }
            }
            let settings = Arc::new(settings::SettingsStore::open(
                &data_dir.join("settings.json"),
            )?);
            let secrets = Arc::new(ai::SecretStore::new());
            let eq = settings.eq_config();
            let player = Arc::new(player::PlayerService::new(
                db.clone(),
                app.handle().clone(),
                data_dir.clone(),
                eq.enabled,
                eq.bands,
            ));
            let media_player = player.clone();
            app.manage(state::AppState {
                db,
                settings,
                player,
                secrets,
            });
            media::setup(app.handle(), media_player);
            log::info!("AILocalMusic data directory: {}", data_dir.display());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::app::library_stats,
            commands::app::app_settings_get,
            commands::app::app_settings_update,
            commands::update::update_check,
            commands::update::update_install,
            commands::library::library_list,
            commands::library::library_folders,
            commands::library::library_add_folder,
            commands::library::library_remove_folder,
            commands::library::library_scan,
            commands::library::library_set_favorite,
            commands::library::library_favorites,
            commands::playlists::playlist_list,
            commands::playlists::playlist_detail,
            commands::playlists::playlist_create,
            commands::playlists::playlist_rename,
            commands::playlists::playlist_delete,
            commands::playlists::playlist_add_songs,
            commands::playlists::playlist_remove_songs,
            commands::playlists::playlist_move_song,
            commands::playlists::playlist_import_txt,
            commands::playlists::playlist_export_txt,
            commands::history::history_list,
            commands::history::history_overview,
            commands::lyrics::lyrics_get,
            commands::lyrics::lyrics_import,
            commands::lyrics::lyrics_import_batch,
            commands::lyrics::lyrics_set_offset,
            commands::lyrics::lyrics_delete,
            commands::ai::ai_settings_get,
            commands::ai::ai_settings_update,
            commands::ai::ai_set_api_key,
            commands::ai::ai_clear_api_key,
            commands::ai::ai_test_connection,
            commands::ai::ai_list_models,
            commands::ai::ai_token_usage,
            commands::ai::ai_generate,
            commands::ai::ai_taste_tags,
            commands::ai::ai_last_result,
            commands::ai::ai_import_external_text,
            commands::ai::ai_import_external_file,
            commands::ai::ai_build_library,
            commands::ai::ai_save_library,
            commands::player::player_snapshot,
            commands::player::player_play_queue,
            commands::player::player_play_library_song,
            commands::player::player_play_index,
            commands::player::player_toggle,
            commands::player::player_play,
            commands::player::player_pause,
            commands::player::player_next,
            commands::player::player_previous,
            commands::player::player_seek,
            commands::player::player_set_volume,
            commands::player::player_set_mode,
            commands::player::player_remove_queue_item,
            commands::player::player_clear_queue,
            commands::player::player_eq_get,
            commands::player::player_set_eq
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}
