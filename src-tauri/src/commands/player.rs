use crate::error::AppError;
use crate::models::PlayMode;
use crate::playback::eq::EqSettingsDto;
use crate::player::PlayerSnapshot;
use crate::state::AppState;
use tauri::State;

fn snapshot(state: &State<'_, AppState>) -> PlayerSnapshot {
    state.player.snapshot()
}

#[tauri::command]
pub fn player_snapshot(state: State<'_, AppState>) -> PlayerSnapshot {
    snapshot(&state)
}

#[tauri::command]
pub fn player_play_queue(
    state: State<'_, AppState>,
    song_ids: Vec<i64>,
    start_index: usize,
    source: String,
    mode: PlayMode,
    autoplay: bool,
) -> Result<PlayerSnapshot, AppError> {
    state
        .player
        .play_queue(song_ids, start_index, source, mode, autoplay)?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_play_library_song(
    state: State<'_, AppState>,
    song_id: i64,
    visible_song_ids: Vec<i64>,
    source: String,
) -> Result<PlayerSnapshot, AppError> {
    state
        .player
        .play_library_song(song_id, visible_song_ids, source)?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_play_index(
    state: State<'_, AppState>,
    index: usize,
    autoplay: bool,
) -> Result<PlayerSnapshot, AppError> {
    state.player.play_index(index, autoplay)?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_toggle(state: State<'_, AppState>) -> Result<PlayerSnapshot, AppError> {
    state.player.toggle()?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_play(state: State<'_, AppState>) -> Result<PlayerSnapshot, AppError> {
    state.player.play()?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_pause(state: State<'_, AppState>) -> Result<PlayerSnapshot, AppError> {
    state.player.pause()?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_next(state: State<'_, AppState>) -> Result<PlayerSnapshot, AppError> {
    state.player.next()?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_previous(state: State<'_, AppState>) -> Result<PlayerSnapshot, AppError> {
    state.player.previous()?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_seek(
    state: State<'_, AppState>,
    position_ms: u64,
) -> Result<PlayerSnapshot, AppError> {
    state.player.seek(position_ms)?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_set_volume(
    state: State<'_, AppState>,
    volume: f32,
) -> Result<PlayerSnapshot, AppError> {
    state.player.set_volume(volume)?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_set_mode(
    state: State<'_, AppState>,
    mode: PlayMode,
) -> Result<PlayerSnapshot, AppError> {
    state.player.set_mode(mode)?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_remove_queue_item(
    state: State<'_, AppState>,
    index: usize,
) -> Result<PlayerSnapshot, AppError> {
    state.player.remove_queue_item(index)?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_clear_queue(state: State<'_, AppState>) -> Result<PlayerSnapshot, AppError> {
    state.player.clear_queue()?;
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn player_eq_get(state: State<'_, AppState>) -> EqSettingsDto {
    state.player.eq_settings()
}

#[tauri::command]
pub fn player_set_eq(
    state: State<'_, AppState>,
    enabled: bool,
    bands: Vec<f32>,
) -> Result<EqSettingsDto, AppError> {
    state.settings.update_eq_config(enabled, bands.clone())?;
    state.player.set_eq(enabled, &bands);
    Ok(state.player.eq_settings())
}
