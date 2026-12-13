use db::Database;
use sim_core::Game;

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
}

impl AppState {
    pub fn new(game: Game, database: Database) -> Self {
        Self {
            game,
            database,
            save_id: None,
            save_name: None,
            auto_save_enabled: true,
        }
    }
}
