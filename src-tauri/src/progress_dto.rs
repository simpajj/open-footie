//! Typed progress events for the background career worker.
//!
//! The worker emits one `sim://progress` event per processed day. The payload is
//! deliberately small: the frontend already has the full status snapshot, and
//! this only needs to tick the date, name the current stage, and prove that work
//! is still moving.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

/// One day of background simulation, streamed to the Processing overlay.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "sim://progress")]
pub struct SimProgressView {
    /// ISO date the worker has just reached.
    pub current_date: String,
    /// Days processed in this Continue action so far.
    pub days_elapsed: u32,
    /// Human label such as `Simulating matchday`, `Processing transfers`, or
    /// `Advancing calendar`.
    pub stage: String,
    /// Cumulative matches simulated during this Continue action.
    pub matches_simulated: u32,
}
