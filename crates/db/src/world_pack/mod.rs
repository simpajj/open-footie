//! Versioned five-file JSON world packs.
//!
//! A world pack is a directory containing:
//!
//! ```text
//! world-pack/
//! ├── manifest.json
//! ├── nations.json
//! ├── leagues.json
//! ├── clubs.json
//! └── players.json
//! ```
//!
//! Entities reference each other by human-readable slug ids. Import maps those
//! slugs to dense SQLite primary keys, validates the whole graph, optionally
//! fills youth squads, regenerates the initial fixture list, and writes a fresh
//! database in one transaction. Export reverses the process from any world in a
//! SQLite database (including the latest career save).
//!
//! The exact wire format is documented in `docs/WORLD_PACK_SCHEMA.md`.

mod derive;
mod export;
mod import;
mod model;
mod slug;
mod validate;

use std::fmt;
use std::path::PathBuf;

pub use derive::default_hidden_attributes;
pub use export::{export_world_pack, export_world_pack_from_world};
pub use import::{import_world_pack, read_world_pack};
pub use model::{
    parse_archetype, parse_color, parse_position, position_slug, PackAttributes, PackClub,
    PackClubColors, PackClubIdentity, PackFile, PackHiddenAttributes, PackLeague, PackManifest,
    PackNation, PackPlayer, PackStadium, WorldPackFiles, ARCHETYPE_VALUES, POSITION_VALUES,
};
pub use slug::{is_valid_slug, slugify, MAX_SLUG_LENGTH};
pub use validate::{
    validate_world_pack, ImportOptions, PackValidationError, PackValidationIssue,
    PACK_SCHEMA_VERSION,
};

/// Result of exporting a world to a pack directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportReport {
    pub out_dir: PathBuf,
    pub pack_id: String,
    pub world_name: String,
    pub nations: usize,
    pub leagues: usize,
    pub clubs: usize,
    pub players: usize,
}

/// Result of importing a pack into a fresh SQLite database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportReport {
    pub db_path: PathBuf,
    pub schema_version: i64,
    pub pack_id: String,
    pub world_name: String,
    pub seed: u64,
    pub season_start_year: u16,
    pub start_date: String,
    pub nations: usize,
    pub leagues: usize,
    pub clubs: usize,
    pub players: usize,
    pub free_agents: usize,
    pub autofilled_players: usize,
    pub fixtures: usize,
    pub world_id: i64,
}

/// Errors raised while reading, validating, importing, or exporting a pack.
#[derive(Debug)]
pub enum WorldPackError {
    Validation(PackValidationError),
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    Db(crate::DbError),
    /// The database contains neither a stored world nor a career save.
    NoWorld {
        database: PathBuf,
    },
    /// A validated pack still could not be turned into a world. This should be
    /// unreachable; it exists so malformed input never panics the app.
    InvalidPack(String),
}

impl fmt::Display for WorldPackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Validation(error) => write!(f, "{error}"),
            Self::Io { path, source } => {
                write!(f, "could not access {}: {source}", path.display())
            }
            Self::Db(error) => write!(f, "{error}"),
            Self::NoWorld { database } => write!(
                f,
                "database {} contains no world or career save to export",
                database.display()
            ),
            Self::InvalidPack(message) => write!(f, "invalid world pack: {message}"),
        }
    }
}

impl std::error::Error for WorldPackError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Validation(error) => Some(error),
            Self::Io { source, .. } => Some(source),
            Self::Db(error) => Some(error),
            Self::NoWorld { .. } | Self::InvalidPack(_) => None,
        }
    }
}

impl From<PackValidationError> for WorldPackError {
    fn from(error: PackValidationError) -> Self {
        Self::Validation(error)
    }
}

impl From<crate::DbError> for WorldPackError {
    fn from(error: crate::DbError) -> Self {
        Self::Db(error)
    }
}
