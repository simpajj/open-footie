//! Tauri commands for the career loop.
//!
//! Every command is thin: lock one career, call typed `sim-core`/`db` APIs,
//! mirror the result into a Specta DTO, and let the generated TypeScript do the
//! rest. No simulation or SQL lives here.

use std::sync::Mutex;

use db::LoadedGame;
use sim_core::{Game, NewGameConfig};
use tauri::State;

use crate::game_dto::{
    AdvanceReportView, GameView, InboxItemView, LeagueTableView, NewGameRequest, SaveSummaryView,
};
use crate::state::AppState;
use crate::status::{build_status, AppStatus};

/// Return the simulation and database status.
#[tauri::command]
pub fn get_app_status(state: State<'_, Mutex<AppState>>) -> Result<AppStatus, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    build_status(&state.game, &state.database).map_err(|error| error.to_string())
}

/// Generate a fresh world and start a career.
#[tauri::command]
pub fn new_game(
    state: State<'_, Mutex<AppState>>,
    request: NewGameRequest,
) -> Result<GameView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let game = Game::new(NewGameConfig {
        seed: request.seed,
        manager_name: request.manager_name,
        user_club_id: request.club_id,
        season_start_year: request.season_start_year,
    })
    .map_err(|error| error.to_string())?;
    state.game = game;
    state.save_id = None;
    state.save_name = None;
    Ok(GameView::from(&state.game))
}

/// Load a career by save id.
#[tauri::command]
pub fn load_game(state: State<'_, Mutex<AppState>>, save_id: i64) -> Result<GameView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let LoadedGame { summary, game } = state
        .database
        .load_game(save_id)
        .map_err(|error| error.to_string())?;
    state.game = game;
    state.save_id = Some(summary.id);
    state.save_name = Some(summary.name);
    Ok(GameView::from(&state.game))
}

/// Save the live career under a name. Reusing a name updates the same slot.
#[tauri::command]
pub fn save_game(
    state: State<'_, Mutex<AppState>>,
    name: String,
) -> Result<SaveSummaryView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let summary = {
        let AppState { game, database, .. } = &mut *state;
        database
            .save_game(&name, game)
            .map_err(|error| error.to_string())?
    };
    state.save_id = Some(summary.id);
    state.save_name = Some(summary.name.clone());
    Ok(SaveSummaryView::from(summary))
}

/// Advance until the next actionable stop: match, injury, bid, month, or season.
#[tauri::command]
pub fn advance_day(state: State<'_, Mutex<AppState>>) -> Result<AdvanceReportView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let (report, auto_saved) = {
        let AppState {
            game,
            database,
            auto_save_enabled,
            ..
        } = &mut *state;
        let report = game.advance_day().map_err(|error| error.to_string())?;

        // Monthly auto-save is a safety net, never a replacement for a named save.
        let auto_saved = if *auto_save_enabled && report.month_changed {
            let summary = database
                .auto_save_game(game)
                .map_err(|error| error.to_string())?;
            Some(SaveSummaryView::from(summary))
        } else {
            None
        };
        (report, auto_saved)
    };
    Ok(AdvanceReportView::from_report(report, auto_saved))
}

/// The newest inbox items, newest first.
#[tauri::command]
pub fn get_inbox(
    state: State<'_, Mutex<AppState>>,
    limit: Option<u32>,
) -> Result<Vec<InboxItemView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let limit = limit.unwrap_or(50).clamp(1, 250) as usize;
    Ok(state
        .game
        .recent_inbox(limit)
        .into_iter()
        .map(InboxItemView::from)
        .collect())
}

/// The current table for any loaded league.
#[tauri::command]
pub fn get_league_table(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<LeagueTableView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .league_table(league_id)
        .map(LeagueTableView::from)
        .ok_or_else(|| format!("league {league_id} is not loaded"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_game_request_has_a_playable_default() {
        let request = NewGameRequest::default();
        assert_eq!(request.club_id, 1);
        assert_eq!(request.seed, 42);
        assert!(!request.manager_name.is_empty());
    }

    #[test]
    fn game_view_exposes_the_managers_context() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let view = GameView::from(&game);
        assert_eq!(view.club_id, game.user_club_id);
        assert_eq!(view.date_iso, "2025-07-01");
        assert_eq!(view.season, "2025/26");
        assert_eq!(view.league_id, game.user_league_id());
        assert_eq!(view.user_position, Some(1));
        assert_eq!(view.unread_inbox, 0);
    }
}
