//! Career save slots.
//!
//! A save is one validated [`Game`] serialised into a single SQLite row. The
//! payload contains the world, the calendar, tables, player stats, inbox, and
//! injuries, so loading is one indexed lookup instead of a partial restore that
//! can disagree with itself.

use rusqlite::{params, OptionalExtension, Row};
use sim_core::{Game, CAREER_FORMAT_VERSION};

use crate::{Database, DbError};

const AUTOSAVE_NAME: &str = "Autosave";

/// Metadata shown in the load-game screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSummary {
    pub id: i64,
    pub name: String,
    pub manager_name: String,
    pub club_id: u32,
    pub club_name: String,
    pub season_label: String,
    pub game_date: String,
    pub format_version: u32,
    pub auto_save: bool,
    /// False means the save was created in ironman mode and must never expose
    /// editor commands again.
    pub editor_enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// A save plus the fully validated game payload.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedGame {
    pub summary: SaveSummary,
    pub game: Game,
}

impl Database {
    /// Insert or replace a named career save. Reusing a name updates the same
    /// slot, which is what both the Save button and monthly auto-save expect.
    pub fn save_game(&mut self, name: &str, game: &Game) -> Result<SaveSummary, DbError> {
        self.save_game_with_auto(name, game, false)
    }

    /// Write the monthly auto-save slot without touching manual saves.
    pub fn auto_save_game(&mut self, game: &Game) -> Result<SaveSummary, DbError> {
        self.save_game_with_auto(AUTOSAVE_NAME, game, true)
    }

    fn save_game_with_auto(
        &mut self,
        name: &str,
        game: &Game,
        is_auto: bool,
    ) -> Result<SaveSummary, DbError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(DbError::InvalidSaveName);
        }
        game.validate()
            .map_err(|error| DbError::CorruptSave(error.to_string()))?;
        let state_json =
            serde_json::to_string(game).map_err(|error| DbError::CorruptSave(error.to_string()))?;
        let club = game.user_club();
        let season_label = game.season_label();
        let game_date = game.date.to_iso();
        let manager_name = game.manager_name.clone();
        let club_id = i64::from(club.id);
        let club_name = club.name.clone();

        // An ironman slot stays locked even if a caller hands us a game payload
        // whose flag was edited outside this process.
        let existing_locked: Option<i64> = self
            .connection()
            .query_row(
                "SELECT editor_enabled FROM game_saves WHERE name = ?1",
                [name],
                |row| row.get(0),
            )
            .optional()?;
        let editor_enabled = game.editor_enabled && existing_locked != Some(0);

        self.connection().execute(
            "INSERT INTO game_saves (
                 name, manager_name, club_id, club_name, season_label, game_date,
                 format_version, is_auto, editor_enabled, state_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
             ON CONFLICT(name) DO UPDATE SET
                 manager_name = excluded.manager_name,
                 club_id = excluded.club_id,
                 club_name = excluded.club_name,
                 season_label = excluded.season_label,
                 game_date = excluded.game_date,
                 format_version = excluded.format_version,
                 is_auto = excluded.is_auto,
                 editor_enabled = excluded.editor_enabled,
                 state_json = excluded.state_json,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![
                name,
                manager_name,
                club_id,
                club_name,
                season_label,
                game_date,
                i64::from(CAREER_FORMAT_VERSION),
                i64::from(is_auto),
                i64::from(editor_enabled),
                state_json
            ],
        )?;

        self.save_summary_by_name(name)
    }

    /// Load a save by id. The world and game invariants are revalidated before
    /// the payload reaches a command.
    pub fn load_game(&self, save_id: i64) -> Result<LoadedGame, DbError> {
        let row = self
            .connection()
            .query_row(
                "SELECT format_version, state_json FROM game_saves WHERE id = ?1",
                [save_id],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()?;
        let Some((format_version, state_json)) = row else {
            return Err(DbError::SaveNotFound(save_id));
        };
        let format_version = u32::try_from(format_version)
            .map_err(|_| DbError::CorruptSave(format!("save {save_id} has an invalid version")))?;
        if format_version > CAREER_FORMAT_VERSION {
            return Err(DbError::SaveTooNew {
                found: format_version,
                supported: CAREER_FORMAT_VERSION,
            });
        }
        let mut game: Game = serde_json::from_str(&state_json)
            .map_err(|error| DbError::CorruptSave(error.to_string()))?;
        // Saves written before Phase 9 carry no staff, facilities, or academy.
        // Seeding is deterministic and idempotent, so the same career loads with
        // sensible club-building defaults instead of an empty backroom.
        game.ensure_support_data();
        game.validate()
            .map_err(|error| DbError::CorruptSave(error.to_string()))?;
        let mut summary = self.save_summary(save_id)?;
        if !summary.editor_enabled {
            game.editor_enabled = false;
        } else if !game.editor_enabled {
            // Upgrade an older payload that only carried the lock in JSON.
            self.connection().execute(
                "UPDATE game_saves SET editor_enabled = 0 WHERE id = ?1",
                [save_id],
            )?;
            summary.editor_enabled = false;
        }
        Ok(LoadedGame { summary, game })
    }

    pub fn save_summary(&self, save_id: i64) -> Result<SaveSummary, DbError> {
        self.connection()
            .query_row(
                &format!("{SAVE_SELECT} WHERE id = ?1"),
                [save_id],
                save_summary_from_row,
            )
            .optional()?
            .ok_or(DbError::SaveNotFound(save_id))
    }

    fn save_summary_by_name(&self, name: &str) -> Result<SaveSummary, DbError> {
        self.connection()
            .query_row(
                &format!("{SAVE_SELECT} WHERE name = ?1"),
                [name],
                save_summary_from_row,
            )
            .optional()?
            .ok_or(DbError::InvalidSaveName)
    }

    /// All saves, newest first.
    pub fn list_saves(&self) -> Result<Vec<SaveSummary>, DbError> {
        let mut statement = self
            .connection()
            .prepare(&format!("{SAVE_SELECT} ORDER BY updated_at DESC, id DESC"))?;
        let mut rows = statement.query([])?;
        let mut saves = Vec::new();
        while let Some(row) = rows.next()? {
            saves.push(save_summary_from_row(row)?);
        }
        Ok(saves)
    }

    /// The most recently written save, if the database has one.
    pub fn latest_save(&self) -> Result<Option<SaveSummary>, DbError> {
        self.connection()
            .query_row(
                &format!("{SAVE_SELECT} ORDER BY updated_at DESC, id DESC LIMIT 1"),
                [],
                save_summary_from_row,
            )
            .optional()
            .map_err(DbError::from)
    }

    pub fn delete_save(&self, save_id: i64) -> Result<bool, DbError> {
        let removed = self
            .connection()
            .execute("DELETE FROM game_saves WHERE id = ?1", [save_id])?;
        Ok(removed > 0)
    }
}

const SAVE_SELECT: &str = "SELECT id, name, manager_name, club_id, club_name, season_label,
         game_date, format_version, is_auto, editor_enabled, created_at, updated_at
  FROM game_saves";

fn save_summary_from_row(row: &Row<'_>) -> rusqlite::Result<SaveSummary> {
    let club_id: i64 = row.get(3)?;
    let format_version: i64 = row.get(7)?;
    let is_auto: i64 = row.get(8)?;
    let editor_enabled: i64 = row.get(9)?;
    Ok(SaveSummary {
        id: row.get(0)?,
        name: row.get(1)?,
        manager_name: row.get(2)?,
        club_id: u32::try_from(club_id)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(3, club_id))?,
        club_name: row.get(4)?,
        season_label: row.get(5)?,
        game_date: row.get(6)?,
        format_version: u32::try_from(format_version)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(7, format_version))?,
        auto_save: is_auto != 0,
        editor_enabled: editor_enabled != 0,
        created_at: row.get(10)?,
        updated_at: row.get(11)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Game, NewGameConfig};

    fn fresh_game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn a_career_round_trips_through_sqlite() {
        let mut game = fresh_game();
        let _ = game.advance_day().expect("month end");
        let _ = game.advance_day().expect("next stop");
        let mut database = Database::open_in_memory().expect("database");

        let saved = database.save_game("My Career", &game).expect("save game");
        assert_eq!(saved.name, "My Career");
        assert_eq!(saved.club_id, game.user_club_id);
        assert!(!saved.auto_save);

        let loaded = database.load_game(saved.id).expect("load game");
        assert_eq!(loaded.game, game);
        assert_eq!(loaded.summary, saved);
        loaded.game.validate().expect("loaded game valid");
    }

    #[test]
    fn a_phase_eight_save_loads_with_seeded_club_building() {
        let game = fresh_game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "match_details",
            "academy_stats",
            "academy_matches",
            "academy_goals",
            "academy_matches_by_club",
            "academy_goals_by_club",
            "season_facility_investment",
            "season_facility_upkeep",
        ] {
            object.remove(key);
        }
        if let Some(world) = value
            .get_mut("world")
            .and_then(|world| world.as_object_mut())
        {
            world.remove("staff");
            world.remove("facilities");
            if let Some(players) = world.get_mut("players").and_then(|p| p.as_array_mut()) {
                for player in players {
                    if let Some(player) = player.as_object_mut() {
                        player.remove("squad_tier");
                    }
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let mut database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert!(!loaded.game.world.staff.is_empty());
        assert!(!loaded.game.world.facilities.is_empty());
        assert!(!loaded.game.world.players.is_empty());
        assert!(loaded
            .game
            .world
            .players
            .iter()
            .any(|player| player.squad_tier == sim_core::SquadTier::Academy));
        loaded.game.validate().expect("seeded legacy game is valid");
    }

    #[test]
    fn saving_the_same_name_updates_one_slot() {
        let mut game = fresh_game();
        let mut database = Database::open_in_memory().expect("database");
        let first = database.save_game("Career", &game).expect("first save");
        game.advance_days(1).expect("one day");
        let second = database.save_game("Career", &game).expect("second save");

        assert_eq!(first.id, second.id);
        assert_eq!(database.list_saves().expect("list saves").len(), 1);
        assert_eq!(
            database
                .load_game(second.id)
                .expect("load updated save")
                .game
                .date,
            game.date
        );
    }

    #[test]
    fn auto_save_uses_its_own_slot() {
        let game = fresh_game();
        let mut database = Database::open_in_memory().expect("database");
        database.save_game("Manual", &game).expect("manual save");
        let auto = database.auto_save_game(&game).expect("auto save");
        assert!(auto.auto_save);
        assert_eq!(auto.name, AUTOSAVE_NAME);
        assert_eq!(database.list_saves().expect("list saves").len(), 2);
        assert_eq!(
            database
                .latest_save()
                .expect("latest")
                .expect("some save")
                .id,
            auto.id
        );
    }

    #[test]
    fn missing_and_corrupt_saves_fail_loudly() {
        let mut database = Database::open_in_memory().expect("database");
        assert!(matches!(
            database.load_game(404),
            Err(DbError::SaveNotFound(404))
        ));

        let game = fresh_game();
        let saved = database.save_game("Broken", &game).expect("save game");
        database
            .connection()
            .execute(
                "UPDATE game_saves SET state_json = '{\"nope\":true}' WHERE id = ?1",
                [saved.id],
            )
            .expect("corrupt the payload");
        assert!(matches!(
            database.load_game(saved.id),
            Err(DbError::CorruptSave(_))
        ));
    }

    #[test]
    fn ironman_lock_survives_a_save_and_cannot_be_flipped_back_on() {
        let locked = Game::new(NewGameConfig {
            editor_enabled: false,
            ..NewGameConfig::default()
        })
        .expect("locked game");
        let mut database = Database::open_in_memory().expect("database");
        let saved = database.save_game("Ironman", &locked).expect("save");
        assert!(!saved.editor_enabled);
        assert!(
            !database
                .load_game(saved.id)
                .expect("load")
                .game
                .editor_enabled
        );

        // Even a payload that claims the editor is enabled cannot reopen the
        // slot once SQLite has stored the lock.
        let mut tampered = locked.clone();
        tampered.editor_enabled = true;
        let rewritten = database
            .save_game("Ironman", &tampered)
            .expect("rewrite save");
        assert!(!rewritten.editor_enabled);
        assert!(
            !database
                .load_game(rewritten.id)
                .expect("reload")
                .game
                .editor_enabled
        );
        assert!(
            !database
                .save_summary(saved.id)
                .expect("summary")
                .editor_enabled
        );
    }

    #[test]
    fn save_names_are_trimmed_and_bounded() {
        let game = fresh_game();
        let mut database = Database::open_in_memory().expect("database");
        assert!(matches!(
            database.save_game("   ", &game),
            Err(DbError::InvalidSaveName)
        ));
        let long = "x".repeat(81);
        assert!(matches!(
            database.save_game(&long, &game),
            Err(DbError::InvalidSaveName)
        ));
        let saved = database.save_game("  Season One  ", &game).expect("save");
        assert_eq!(saved.name, "Season One");
    }
}
