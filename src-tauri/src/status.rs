//! Typed status DTOs returned over IPC.
//!
//! These types are the contract between Rust and React. `tauri-specta` derives
//! TypeScript definitions from them, so changing a field here immediately breaks
//! the UI build instead of failing silently at runtime.

use db::{Database, DatabaseInfo, DbError};
use serde::{Deserialize, Serialize};
use sim_core::{Game, SeasonPhase as CoreSeasonPhase};
use specta::Type;

/// Top-level payload for `get_app_status`.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub app_version: String,
    pub message: String,
    pub engine: EngineStatus,
    pub database: DatabaseStatus,
}

/// The live career's current state.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EngineStatus {
    pub engine_version: String,
    pub date: String,
    pub date_iso: String,
    pub season: String,
    pub phase: SeasonPhase,
    pub editor_enabled: bool,
    pub clubs: u32,
    pub players: u32,
    pub days_simulated: u32,
    pub matches_played: u32,
    pub goals_scored: u32,
    pub goals_per_match: f64,
    pub manager_name: String,
    pub manager_nationality: String,
    pub club_id: u32,
    pub club_name: String,
    pub league_id: u32,
    pub league_name: String,
    pub league_position: Option<u16>,
    pub unread_inbox: u32,
}

/// Season phase mirrored for the frontend. Kept as a proper enum so the generated
/// TypeScript is a union rather than an untyped string.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SeasonPhase {
    PreSeason,
    League,
    OffSeason,
}

impl From<CoreSeasonPhase> for SeasonPhase {
    fn from(phase: CoreSeasonPhase) -> Self {
        match phase {
            CoreSeasonPhase::PreSeason => Self::PreSeason,
            CoreSeasonPhase::League => Self::League,
            CoreSeasonPhase::OffSeason => Self::OffSeason,
        }
    }
}

/// Persistence health, including the schema version applied on open.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStatus {
    pub schema_version: u32,
    pub latest_schema_version: u32,
    pub journal_mode: String,
    pub location: String,
    pub up_to_date: bool,
}

impl From<DatabaseInfo> for DatabaseStatus {
    fn from(info: DatabaseInfo) -> Self {
        let up_to_date = info.up_to_date();
        Self {
            schema_version: info.schema_version,
            latest_schema_version: info.latest_schema_version,
            journal_mode: info.journal_mode,
            location: info.location,
            up_to_date,
        }
    }
}

impl From<&Game> for EngineStatus {
    fn from(game: &Game) -> Self {
        let club = game.user_club();
        let league = game.user_league();
        Self {
            engine_version: sim_core::ENGINE_VERSION.to_string(),
            date: game.date.to_string(),
            date_iso: game.date.to_iso(),
            season: game.season_label(),
            phase: game.phase().into(),
            editor_enabled: game.editor_enabled,
            clubs: game.world.clubs.len() as u32,
            players: game.world.players.len() as u32,
            days_simulated: game.days_simulated,
            matches_played: game.matches_played,
            goals_scored: game.goals_scored,
            goals_per_match: game.goals_per_match(),
            manager_name: game.manager_name.clone(),
            manager_nationality: game.manager_nationality.clone(),
            club_id: club.id,
            club_name: club.name.clone(),
            league_id: league.id,
            league_name: league.name.clone(),
            league_position: game.user_position(),
            unread_inbox: game.unread_inbox_count(),
        }
    }
}

/// Build the IPC payload from the live career and database.
///
/// Kept independent of Tauri so it can be unit-tested without spawning an app.
pub fn build_status(game: &Game, database: &Database) -> Result<AppStatus, DbError> {
    let engine_status = EngineStatus::from(game);
    let database_status = DatabaseStatus::from(database.info()?);

    let message = if database_status.up_to_date {
        format!(
            "{} at {}. {} clubs, {} players, {} unread.",
            engine_status.club_name,
            engine_status.date,
            engine_status.clubs,
            engine_status.players,
            engine_status.unread_inbox
        )
    } else {
        format!(
            "Database schema v{} is behind v{}. Run migrations before playing.",
            database_status.schema_version, database_status.latest_schema_version
        )
    };

    Ok(AppStatus {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        message,
        engine: engine_status,
        database: database_status,
    })
}
