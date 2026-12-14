use db::Database;
use sim_core::{Game, LiveMatchSetup, MatchSession};

/// The live match currently being played, if any.
///
/// The career stays untouched until full time. Pausing is server-side so a
/// tactics or substitution command cannot race the advance timer.
pub struct LiveMatchState {
    pub setup: LiveMatchSetup,
    pub session: MatchSession,
    pub paused: bool,
    pub committed: bool,
}

/// Shared application state managed by Tauri.
///
/// One career is live at a time. The save slot is tracked separately from the
/// game payload so "Save" can update the same row instead of creating a new one.
pub struct AppState {
    pub game: Game,
    pub database: Database,
    pub save_id: Option<i64>,
    pub save_name: Option<String>,
    pub auto_save_enabled: bool,
    pub live_match: Option<LiveMatchState>,
}

impl AppState {
    pub fn new(game: Game, database: Database) -> Self {
        Self {
            game,
            database,
            save_id: None,
            save_name: None,
            auto_save_enabled: true,
            live_match: None,
        }
    }
}
