//! SQLite persistence for OpenFootie.
//!
//! The crate owns the bundled SQLite build, PRAGMA configuration, and forward-only
//! schema migrations. Migrations are applied in a transaction each and recorded in
//! `schema_history`; `PRAGMA user_version` is the fast path for "what version is on
//! disk?". Opening a database always brings it up to the latest schema.

use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::{params, Connection};

mod casino_store;
mod game_store;
mod live_store;
mod world_store;

pub mod world_pack;

pub use game_store::{LoadedGame, SaveSummary};
pub use live_store::LiveMatchRecord;
pub use world_pack::{
    default_hidden_attributes, export_world_pack, export_world_pack_from_world, import_world_pack,
    is_valid_slug, read_world_pack, slugify, validate_world_pack, ExportReport, ImportOptions,
    ImportReport, PackAttributes, PackClub, PackClubColors, PackClubIdentity, PackFile,
    PackHiddenAttributes, PackLeague, PackManifest, PackNation, PackPlayer, PackStadium,
    PackValidationError, PackValidationIssue, WorldPackError, WorldPackFiles, PACK_SCHEMA_VERSION,
};
pub use world_store::write_world_file;

/// A single forward-only schema migration.
#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Ordered migrations. Versions must be contiguous starting at 1.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "core_schema",
        sql: include_str!("../migrations/0001_core_schema.sql"),
    },
    Migration {
        version: 2,
        name: "saves",
        sql: include_str!("../migrations/0002_saves.sql"),
    },
    Migration {
        version: 3,
        name: "world_domain",
        sql: include_str!("../migrations/0003_world_domain.sql"),
    },
    Migration {
        version: 4,
        name: "career_saves",
        sql: include_str!("../migrations/0004_career_saves.sql"),
    },
    Migration {
        version: 5,
        name: "live_match_reports",
        sql: include_str!("../migrations/0005_live_match_reports.sql"),
    },
    Migration {
        version: 6,
        name: "world_pack_meta",
        sql: include_str!("../migrations/0006_world_pack_meta.sql"),
    },
    Migration {
        version: 7,
        name: "editor_lock",
        sql: include_str!("../migrations/0007_editor_lock.sql"),
    },
    Migration {
        version: 8,
        name: "club_operations",
        sql: include_str!("../migrations/0008_club_operations.sql"),
    },
    Migration {
        version: 9,
        name: "club_identity",
        sql: include_str!("../migrations/0009_club_identity.sql"),
    },
    Migration {
        version: 10,
        name: "identity_verdicts",
        sql: include_str!("../migrations/0010_identity_verdicts.sql"),
    },
    Migration {
        version: 11,
        name: "identity_legacy_backfill",
        sql: include_str!("../migrations/0011_identity_legacy_backfill.sql"),
    },
    Migration {
        version: 12,
        name: "club_visual_identity",
        sql: include_str!("../migrations/0012_club_visual_identity.sql"),
    },
    Migration {
        version: 13,
        name: "badge_details",
        sql: include_str!("../migrations/0013_badge_details.sql"),
    },
    Migration {
        version: 14,
        name: "career_history_and_club_stats",
        sql: include_str!("../migrations/0014_career_history_and_club_stats.sql"),
    },
    Migration {
        version: 15,
        name: "scouting_network",
        sql: include_str!("../migrations/0015_scouting_network.sql"),
    },
    Migration {
        version: 16,
        name: "finance_and_cups",
        sql: include_str!("../migrations/0016_finance_and_cups.sql"),
    },
    Migration {
        version: 17,
        name: "club_records_and_rivalries",
        sql: include_str!("../migrations/0017_club_records_and_rivalries.sql"),
    },
    Migration {
        version: 18,
        name: "monthly_awards_and_attributes",
        sql: include_str!("../migrations/0018_monthly_awards_and_attributes.sql"),
    },
    Migration {
        version: 19,
        name: "marking_style",
        sql: include_str!("../migrations/0019_marking_style.sql"),
    },
    Migration {
        version: 20,
        name: "personality_and_captains",
        sql: include_str!("../migrations/0020_personality_and_captains.sql"),
    },
    Migration {
        version: 21,
        name: "transfer_mechanics",
        sql: include_str!("../migrations/0021_transfer_mechanics.sql"),
    },
    Migration {
        version: 22,
        name: "living_world",
        sql: include_str!("../migrations/0022_living_world.sql"),
    },
    Migration {
        version: 23,
        name: "storyline_heritage",
        sql: include_str!("../migrations/0023_storyline_heritage.sql"),
    },
    Migration {
        version: 24,
        name: "tactical_contagion",
        sql: include_str!("../migrations/0024_tactical_contagion.sql"),
    },
    Migration {
        version: 25,
        name: "dynamism",
        sql: include_str!("../migrations/0025_dynamism.sql"),
    },
    Migration {
        version: 26,
        name: "casino_mode",
        sql: include_str!("../migrations/0026_casino_mode.sql"),
    },
];

/// Highest schema version this build of the app understands.
pub fn latest_schema_version() -> u32 {
    MIGRATIONS.last().map_or(0, |migration| migration.version)
}

/// Result of running pending migrations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MigrationOutcome {
    pub from: u32,
    pub to: u32,
    pub applied: usize,
}

impl MigrationOutcome {
    pub fn was_current(&self) -> bool {
        self.applied == 0
    }
}

/// Public snapshot of a database's health, used by the app status command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseInfo {
    pub schema_version: u32,
    pub latest_schema_version: u32,
    pub journal_mode: String,
    pub location: String,
}

impl DatabaseInfo {
    pub fn up_to_date(&self) -> bool {
        self.schema_version == self.latest_schema_version
    }
}

/// Errors from opening, migrating, or querying the database.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("migration {version} ({name}) failed: {source}")]
    Migration {
        version: u32,
        name: &'static str,
        #[source]
        source: rusqlite::Error,
    },

    #[error("database schema version {found} is newer than this build supports ({supported})")]
    SchemaTooNew { found: u32, supported: u32 },

    #[error("invalid database schema version: {0}")]
    InvalidVersion(i64),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("world is invalid: {0}")]
    InvalidWorld(String),

    #[error("world {0} was not found")]
    WorldNotFound(i64),

    #[error("corrupt world data: {0}")]
    CorruptWorld(String),

    #[error("save {0} was not found")]
    SaveNotFound(i64),

    #[error("save name must be 1-80 characters and not blank")]
    InvalidSaveName,

    #[error("save format version {found} is newer than this build supports ({supported})")]
    SaveTooNew { found: u32, supported: u32 },

    #[error("corrupt save data: {0}")]
    CorruptSave(String),

    #[error("corrupt live match data: {0}")]
    CorruptLiveMatch(String),

    #[error("corrupt casino data: {0}")]
    CorruptCasino(String),
}

/// A migrated SQLite database ready for repository use.
#[derive(Debug)]
pub struct Database {
    connection: Connection,
    location: String,
}

impl Database {
    /// Open (or create) a database file and bring it up to the latest schema.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let connection = Connection::open(path)?;
        let mut database = Self {
            connection,
            location: path.display().to_string(),
        };
        database.configure()?;
        database.migrate()?;
        Ok(database)
    }

    /// Open a transient database, used by tests and throwaway simulations.
    pub fn open_in_memory() -> Result<Self, DbError> {
        let connection = Connection::open_in_memory()?;
        let mut database = Self {
            connection,
            location: ":memory:".to_string(),
        };
        database.configure()?;
        database.migrate()?;
        Ok(database)
    }

    fn configure(&self) -> Result<(), DbError> {
        self.connection
            .execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        self.connection.busy_timeout(Duration::from_secs(5))?;
        Ok(())
    }

    /// Raw connection for repositories inside this crate or higher layers.
    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    pub fn location(&self) -> &str {
        &self.location
    }

    pub fn schema_version(&self) -> Result<u32, DbError> {
        let version: i64 = self
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        u32::try_from(version).map_err(|_| DbError::InvalidVersion(version))
    }

    /// Apply every migration newer than the database's current version.
    ///
    /// Each migration and its version bump live in one transaction, so a failure
    /// leaves the database exactly at the previous version.
    pub fn migrate(&mut self) -> Result<MigrationOutcome, DbError> {
        let from = self.schema_version()?;
        let latest = latest_schema_version();

        if from > latest {
            return Err(DbError::SchemaTooNew {
                found: from,
                supported: latest,
            });
        }

        let mut applied = 0usize;
        for migration in MIGRATIONS.iter().filter(|m| m.version > from) {
            let transaction = self.connection.transaction()?;
            transaction
                .execute_batch(migration.sql)
                .map_err(|source| DbError::Migration {
                    version: migration.version,
                    name: migration.name,
                    source,
                })?;
            transaction.pragma_update(None, "user_version", i64::from(migration.version))?;
            transaction.execute(
                "INSERT INTO schema_history (version, name) VALUES (?1, ?2)",
                params![migration.version, migration.name],
            )?;
            transaction.commit()?;
            applied += 1;
        }

        Ok(MigrationOutcome {
            from,
            to: latest,
            applied,
        })
    }

    /// Everything the status command needs to assert persistence is healthy.
    pub fn info(&self) -> Result<DatabaseInfo, DbError> {
        let journal_mode: String = self
            .connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))?;
        Ok(DatabaseInfo {
            schema_version: self.schema_version()?,
            latest_schema_version: latest_schema_version(),
            journal_mode,
            location: self.location.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table_exists(database: &Database, name: &str) -> bool {
        database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [name],
                |row| row.get::<_, i64>(0),
            )
            .expect("sqlite_master query")
            > 0
    }

    #[test]
    fn migration_versions_are_contiguous() {
        for (index, migration) in MIGRATIONS.iter().enumerate() {
            assert_eq!(migration.version, index as u32 + 1);
            assert!(!migration.name.is_empty());
        }
        assert_eq!(latest_schema_version(), MIGRATIONS.len() as u32);
    }

    #[test]
    fn opening_a_database_applies_every_migration() {
        let database = Database::open_in_memory().expect("open in-memory database");

        assert_eq!(database.schema_version().unwrap(), latest_schema_version());
        assert!(table_exists(&database, "meta"));
        assert!(table_exists(&database, "schema_history"));
        assert!(table_exists(&database, "worlds"));
        assert!(table_exists(&database, "saves"));
        assert!(table_exists(&database, "nations"));
        assert!(table_exists(&database, "leagues"));
        assert!(table_exists(&database, "clubs"));
        assert!(table_exists(&database, "players"));
        assert!(table_exists(&database, "fixtures"));
        assert!(table_exists(&database, "game_saves"));
        assert!(table_exists(&database, "live_match_reports"));
        assert!(table_exists(&database, "world_pack_meta"));
        assert!(table_exists(&database, "world_pack_league_links"));
        assert!(table_exists(&database, "staff"));
        assert!(table_exists(&database, "club_facilities"));
        assert!(table_exists(&database, "facility_projects"));
        assert!(table_exists(&database, "club_identities"));
        assert!(table_exists(&database, "match_identity_pulses"));
        assert!(table_exists(&database, "club_identity_history"));
        assert!(table_exists(&database, "player_career_history"));
        assert!(table_exists(&database, "player_honors"));
        assert!(table_exists(&database, "club_season_stats"));
        assert!(table_exists(&database, "club_records"));
        assert!(table_exists(&database, "club_player_totals"));
        assert!(table_exists(&database, "club_rivalries"));
        assert!(table_exists(&database, "monthly_awards"));
        assert!(table_exists(&database, "player_attribute_baselines"));
        assert!(table_exists(&database, "ai_managers"));
        assert!(table_exists(&database, "manager_head_to_head"));
        assert!(table_exists(&database, "world_event_history"));
        assert!(table_exists(&database, "season_wrapped_summaries"));
        assert!(table_exists(&database, "league_meta_history"));
        assert!(table_exists(&database, "league_tactical_shifts"));
        assert!(table_exists(&database, "federation_directives"));
        assert!(table_exists(&database, "board_chapters"));
        assert!(table_exists(&database, "nation_coefficients"));
        assert!(table_exists(&database, "nation_dynamics"));
        assert!(table_exists(&database, "club_charters"));
        assert!(table_exists(&database, "casino_meta"));
        assert!(table_exists(&database, "casino_active_run"));

        let history: i64 = database
            .connection()
            .query_row("SELECT COUNT(*) FROM schema_history", [], |row| row.get(0))
            .unwrap();
        assert_eq!(history, i64::from(latest_schema_version()));
    }

    #[test]
    fn migrating_twice_is_a_no_op() {
        let mut database = Database::open_in_memory().expect("open in-memory database");
        let outcome = database.migrate().expect("second migration run");

        assert!(outcome.was_current());
        assert_eq!(outcome.from, latest_schema_version());
        assert_eq!(outcome.to, latest_schema_version());
        assert_eq!(outcome.applied, 0);
    }

    #[test]
    fn newer_schema_is_rejected() {
        let mut database = Database::open_in_memory().expect("open in-memory database");
        database
            .connection()
            .pragma_update(None, "user_version", 999i64)
            .unwrap();

        let error = database
            .migrate()
            .expect_err("newer schema must be rejected");
        assert!(matches!(
            error,
            DbError::SchemaTooNew {
                found: 999,
                supported: _
            }
        ));
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let database = Database::open_in_memory().expect("open in-memory database");
        let error = database
            .connection()
            .execute(
                "INSERT INTO saves (world_id, name, manager_name, season_start_year, game_date, engine_version)
                 VALUES (404, 'Orphan save', 'Nobody', 2025, '2025-07-01', '0.1.0')",
                [],
            )
            .expect_err("foreign key must reject orphan save");
        assert!(error.to_string().to_lowercase().contains("foreign key"));
    }

    #[test]
    fn bundled_sqlite_is_recent_enough_for_strict_tables() {
        let version: String = Database::open_in_memory()
            .unwrap()
            .connection()
            .query_row("SELECT sqlite_version()", [], |row| row.get(0))
            .unwrap();
        let minor: u32 = version
            .split('.')
            .nth(1)
            .and_then(|part| part.parse().ok())
            .expect("sqlite version has a minor component");

        // STRICT tables and modern window functions need a recent bundled SQLite.
        assert!(
            version.starts_with("3.") && minor >= 37,
            "bundled sqlite is too old: {version}"
        );
    }
}
