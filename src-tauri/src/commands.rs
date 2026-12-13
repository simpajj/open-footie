use std::sync::Mutex;

use tauri::State;

use crate::state::AppState;
use crate::status::{build_status, AppStatus};

/// Return the simulation and database status.
///
/// This is the vertical slice that proves Rust -> generated TypeScript -> React works.
#[tauri::command]
pub fn get_app_status(state: State<'_, Mutex<AppState>>) -> Result<AppStatus, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    build_status(&state.engine, &state.database).map_err(|error| error.to_string())
}
