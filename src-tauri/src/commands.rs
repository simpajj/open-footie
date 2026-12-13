//! Tauri commands for the career loop.
//!
//! Every command is thin: lock one career, call typed `sim-core`/`db` APIs,
//! mirror the result into a Specta DTO, and let the generated TypeScript do the
//! rest. No simulation or SQL lives here.

use std::sync::Mutex;

use db::LoadedGame;
use sim_core::{Game, NewGameConfig};
use tauri::State;

use crate::career_dto::{
    self, ClubView, FixtureView, LeagueSummaryView, MatchReportView, PlayerEditRequest,
    PlayerProfileView, PlayerSummaryView, SquadView, TacticsRequest, TacticsView,
};
use crate::game_dto::{
    AdvanceReportView, GameView, InboxItemView, LeagueTableView, NewGameRequest, SaveSummaryView,
};
use crate::state::AppState;
use crate::status::{build_status, AppStatus};

/// Extra unattached players generated for the desktop scouting database. The
/// 120 clubs keep their normal 22-man squads, so the search screen has 10,040
/// real, inspectable players while headless soaks stay compact at 2,680.
pub const UI_FREE_AGENTS: usize = 7_400;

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
    let game = Game::new_with_free_agents(
        NewGameConfig {
            seed: request.seed,
            manager_name: request.manager_name,
            user_club_id: request.club_id,
            season_start_year: request.season_start_year,
        },
        UI_FREE_AGENTS,
    )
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

/// The user's squad with condition, morale, form, ratings, and values.
#[tauri::command]
pub fn get_squad(state: State<'_, Mutex<AppState>>) -> Result<SquadView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::squad_view(&state.game))
}

/// Full profile for one player, including attributes, contract, and injury.
#[tauri::command]
pub fn get_player(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<PlayerProfileView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::player_profile(&state.game, player_id)
}

/// Every player in the world, used by the virtualised scouting screen.
#[tauri::command]
pub fn get_all_players(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<PlayerSummaryView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::all_players(&state.game))
}

/// The effective XI and tactical instructions.
#[tauri::command]
pub fn get_tactics(state: State<'_, Mutex<AppState>>) -> Result<TacticsView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::tactics_view(&state.game))
}

/// Save formation, instructions, and an optional explicit XI.
#[tauri::command]
pub fn set_tactics(
    state: State<'_, Mutex<AppState>>,
    request: TacticsRequest,
) -> Result<TacticsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let tactics = career_dto::parse_tactics(&request)?;
    state
        .game
        .set_user_tactics(tactics, request.lineup)
        .map_err(|error| error.to_string())?;
    Ok(career_dto::tactics_view(&state.game))
}

/// Quick-pick a starter or substitute from the squad table.
#[tauri::command]
pub fn toggle_starter(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<TacticsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .toggle_user_starter(player_id)
        .map_err(|error| error.to_string())?;
    Ok(career_dto::tactics_view(&state.game))
}

/// Restore engine auto-selection for the starting XI.
#[tauri::command]
pub fn auto_pick_lineup(state: State<'_, Mutex<AppState>>) -> Result<TacticsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state.game.auto_pick_user_lineup();
    Ok(career_dto::tactics_view(&state.game))
}

/// Every loaded league, for the table and fixture switchers.
#[tauri::command]
pub fn get_leagues(state: State<'_, Mutex<AppState>>) -> Result<Vec<LeagueSummaryView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::leagues(&state.game))
}

/// Current-season fixtures for one league.
#[tauri::command]
pub fn get_fixtures(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<Vec<FixtureView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::fixtures(&state.game, league_id)
}

/// Score, form, table positions, and recent meetings for one fixture.
#[tauri::command]
pub fn get_match_report(
    state: State<'_, Mutex<AppState>>,
    fixture_id: u32,
) -> Result<MatchReportView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::match_report(&state.game, fixture_id)
}

/// Club overview, squad, finances, and stadium in one payload.
#[tauri::command]
pub fn get_club(state: State<'_, Mutex<AppState>>, club_id: u32) -> Result<ClubView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::club_view(&state.game, club_id)
}

/// Mark one inbox story as read.
#[tauri::command]
pub fn mark_inbox_read(state: State<'_, Mutex<AppState>>, item_id: u32) -> Result<bool, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(state.game.mark_inbox_read(u64::from(item_id)))
}

/// Mark every inbox story as read and return the number that changed.
#[tauri::command]
pub fn mark_all_inbox_read(state: State<'_, Mutex<AppState>>) -> Result<u32, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let mut changed = 0u32;
    for item in &mut state.game.inbox {
        if !item.read {
            item.mark_read();
            changed += 1;
        }
    }
    Ok(changed)
}

/// In-game editor write. Only reachable when the editor toggle is on.
#[tauri::command]
pub fn update_player(
    state: State<'_, Mutex<AppState>>,
    request: PlayerEditRequest,
) -> Result<PlayerProfileView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::apply_player_edit(&mut state.game, &request)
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
