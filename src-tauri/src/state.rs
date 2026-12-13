use db::Database;
use sim_core::Engine;

/// Shared application state managed by Tauri.
///
/// The simulation and database each live behind one mutex because Tauri commands
/// are synchronous and the state must be `Send + Sync`.
pub struct AppState {
    pub engine: Engine,
    pub database: Database,
}

impl AppState {
    pub fn new(engine: Engine, database: Database) -> Self {
        Self { engine, database }
    }
}
