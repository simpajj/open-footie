//! World-pack commands that start or export a live career.
//!
//! `db` owns the five-file format. These commands add the desktop lifecycle:
//! inspect a folder without importing, turn a validated pack into the active
//! career, and export the current in-memory world.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use db::{ImportOptions, WorldPackError};
use sim_core::{Game, GameDate};
use tauri::State;

use crate::editor::persist_current_game;
use crate::game_dto::{ClubOptionView, GameView};
use crate::state::AppState;
use crate::world_pack_dto::{
    ExportCurrentWorldPackRequest, InspectWorldPackRequest, NewGameFromWorldPackRequest,
    WorldPackExportView, WorldPackIssueView, WorldPackPreviewView,
};

/// Validate a pack and return every issue plus its club selector. Structural
/// parse failures and semantic validation errors both come back as a preview so
/// pack authors can fix the whole folder in one pass.
pub fn inspect_pack(request: InspectWorldPackRequest) -> Result<WorldPackPreviewView, String> {
    let options = ImportOptions {
        allow_autofill: request.allow_autofill,
    };
    let pack = match db::read_world_pack(&request.pack_dir) {
        Ok(pack) => pack,
        Err(WorldPackError::Validation(error)) => {
            return Ok(invalid_preview(error.into_issues()));
        }
        Err(error) => return Err(error.to_string()),
    };
    let season_start_year = pack
        .manifest
        .season_start_year
        .and_then(|year| u16::try_from(year).ok())
        .or_else(|| {
            GameDate::parse_iso(&pack.manifest.start_date)
                .ok()
                .map(GameDate::year)
        });
    let counts = (
        u32::try_from(pack.nations.len()).unwrap_or(u32::MAX),
        u32::try_from(pack.leagues.len()).unwrap_or(u32::MAX),
        u32::try_from(pack.clubs.len()).unwrap_or(u32::MAX),
        u32::try_from(pack.players.len()).unwrap_or(u32::MAX),
    );
    let issues = match db::validate_world_pack(&pack, &options) {
        Ok(()) => Vec::new(),
        Err(error) => error.into_issues(),
    };
    if !issues.is_empty() {
        let mut preview = invalid_preview(issues);
        preview.pack_id = Some(pack.manifest.pack_id);
        preview.world_name = Some(pack.manifest.name);
        preview.season_start_year = season_start_year;
        preview.nations = counts.0;
        preview.leagues = counts.1;
        preview.clubs = counts.2;
        preview.players = counts.3;
        return Ok(preview);
    }

    let nation_names: HashMap<&str, &str> = pack
        .nations
        .iter()
        .map(|nation| (nation.id.as_str(), nation.name.as_str()))
        .collect();
    let league_names: HashMap<&str, &str> = pack
        .leagues
        .iter()
        .map(|league| (league.id.as_str(), league.name.as_str()))
        .collect();
    let league_ids: HashMap<&str, u32> = pack
        .leagues
        .iter()
        .enumerate()
        .map(|(index, league)| {
            (
                league.id.as_str(),
                u32::try_from(index + 1).unwrap_or(u32::MAX),
            )
        })
        .collect();
    let mut club_options: Vec<ClubOptionView> = pack
        .clubs
        .iter()
        .enumerate()
        .map(|(index, club)| {
            let league_name = league_names
                .get(club.league_id.as_str())
                .copied()
                .unwrap_or("League");
            let nation = nation_names
                .get(club.nation_id.as_str())
                .copied()
                .unwrap_or("Unknown");
            ClubOptionView {
                id: u32::try_from(index + 1).unwrap_or(u32::MAX),
                name: club.name.clone(),
                short_name: club.short_name.clone(),
                league_id: league_ids
                    .get(club.league_id.as_str())
                    .copied()
                    .unwrap_or(0),
                league_name: league_name.to_string(),
                nation: nation.to_string(),
                reputation: u8::try_from(club.reputation).unwrap_or(1).clamp(1, 20),
            }
        })
        .collect();
    club_options.sort_by(|first, second| {
        first
            .nation
            .cmp(&second.nation)
            .then_with(|| first.league_name.cmp(&second.league_name))
            .then_with(|| first.name.cmp(&second.name))
    });

    Ok(WorldPackPreviewView {
        valid: true,
        pack_id: Some(pack.manifest.pack_id.clone()),
        world_name: Some(pack.manifest.name.clone()),
        season_start_year,
        nations: counts.0,
        leagues: counts.1,
        clubs: counts.2,
        players: counts.3,
        club_options,
        issues: Vec::new(),
    })
}

fn invalid_preview(issues: Vec<db::PackValidationIssue>) -> WorldPackPreviewView {
    WorldPackPreviewView {
        valid: false,
        pack_id: None,
        world_name: None,
        season_start_year: None,
        nations: 0,
        leagues: 0,
        clubs: 0,
        players: 0,
        club_options: Vec::new(),
        issues: issues.into_iter().map(issue_view).collect(),
    }
}

fn issue_view(issue: db::PackValidationIssue) -> WorldPackIssueView {
    WorldPackIssueView {
        file: issue.file.file_name().to_string(),
        entity_id: issue.entity_id,
        field: issue.field,
        message: issue.message,
    }
}

/// Import a pack into a scratch database, lift its world into a career, and make
/// that career the active save. The scratch database is always removed.
pub fn start_pack_game(
    state: &mut AppState,
    request: NewGameFromWorldPackRequest,
) -> Result<GameView, String> {
    let scratch = scratch_database_path(&state.database, &request.pack_dir)?;
    let report = db::import_world_pack(
        &request.pack_dir,
        &scratch,
        ImportOptions {
            allow_autofill: request.allow_autofill,
        },
    )
    .map_err(|error| error.to_string())?;

    let loaded = {
        let database = db::Database::open(&scratch).map_err(|error| error.to_string());
        database.and_then(|database| {
            database
                .load_world(report.world_id)
                .map_err(|error| error.to_string())
        })
    };
    cleanup_database_files(&scratch);
    let world = loaded?;

    let game = Game::from_world(
        world,
        &request.manager_name,
        request.club_id,
        request.editor_enabled,
    )
    .map_err(|error| error.to_string())?;
    state.game = game;
    state.save_id = None;
    state.save_name = None;
    state.live_match = None;
    state
        .database
        .clear_live_match_reports()
        .map_err(|error| error.to_string())?;
    persist_current_game(state)?;
    Ok(GameView::from(&state.game))
}

fn scratch_database_path(database: &db::Database, pack_dir: &str) -> Result<PathBuf, String> {
    let location = database.location();
    let base = Path::new(location);
    let directory = if location == ":memory:" {
        std::env::temp_dir().join("openfootie-pack-imports")
    } else {
        base.parent()
            .unwrap_or_else(|| Path::new("."))
            .join("pack-imports")
    };
    fs::create_dir_all(&directory).map_err(|error| {
        format!(
            "could not create scratch directory {}: {error}",
            directory.display()
        )
    })?;
    let stem: String = Path::new(pack_dir)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("world-pack")
        .chars()
        .filter(|character| character.is_ascii_alphanumeric() || *character == '-')
        .take(32)
        .collect();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| format!("system clock error: {error}"))?
        .as_nanos();
    Ok(directory.join(format!(
        "{}-{}-{nanos}.sqlite3",
        if stem.is_empty() { "world-pack" } else { &stem },
        std::process::id()
    )))
}

fn cleanup_database_files(path: &Path) {
    let _ = fs::remove_file(path);
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(PathBuf::from(format!("{}{suffix}", path.display())));
    }
}

/// Inspect a world pack without importing it.
#[tauri::command]
pub fn inspect_world_pack(
    request: InspectWorldPackRequest,
) -> Result<WorldPackPreviewView, String> {
    inspect_pack(request)
}

/// Start a new career from a validated world pack.
#[tauri::command]
pub fn new_game_from_world_pack(
    state: State<'_, Mutex<AppState>>,
    request: NewGameFromWorldPackRequest,
) -> Result<GameView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    start_pack_game(&mut state, request)
}

pub fn export_current_world_pack_impl(
    state: &AppState,
    request: ExportCurrentWorldPackRequest,
) -> Result<WorldPackExportView, String> {
    db::export_world_pack_from_world(&state.game.world, &request.out_dir)
        .map(WorldPackExportView::from)
        .map_err(|error| error.to_string())
}

/// Export the active in-memory world to a five-file pack directory.
#[tauri::command]
pub fn export_current_world_pack(
    state: State<'_, Mutex<AppState>>,
    request: ExportCurrentWorldPackRequest,
) -> Result<WorldPackExportView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    export_current_world_pack_impl(&state, request)
}
