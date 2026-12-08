use crate::error::AppError;
use crate::models::{HistoryEntryDto, HistoryOverviewDto};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn history_list(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<HistoryEntryDto>, AppError> {
    state.db.history_entries(limit.unwrap_or(200))
}

#[tauri::command]
pub fn history_overview(state: State<'_, AppState>) -> Result<HistoryOverviewDto, AppError> {
    state.db.history_overview()
}
