//! Casino Mode persistence.
//!
//! `sim-core` owns the serializable `CasinoMeta` and `CasinoRun` payloads. This
//! store validates their JSON on load and keeps the single active run row so
//! players can quit mid-run and resume seamlessly.

use rusqlite::{params, OptionalExtension};

use sim_core::casino::{CasinoMeta, CasinoRun};

use crate::{Database, DbError};

impl Database {
    /// Load the persistent Codex, Challenges, lifetime stats, and Hall of Fame.
    /// A fresh database returns default meta (the three starter archetypes).
    pub fn load_casino_meta(&self) -> Result<CasinoMeta, DbError> {
        let payload: Option<String> = self
            .connection()
            .query_row(
                "SELECT meta_json FROM casino_meta WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let Some(payload) = payload else {
            return Ok(CasinoMeta::default());
        };
        let mut meta: CasinoMeta = serde_json::from_str(&payload)
            .map_err(|error| DbError::CorruptCasino(error.to_string()))?;
        meta.normalize();
        Ok(meta)
    }

    /// Persist the Casino profile. Upserts the single meta row.
    pub fn save_casino_meta(&mut self, meta: &CasinoMeta) -> Result<(), DbError> {
        let payload = serde_json::to_string(meta)
            .map_err(|error| DbError::CorruptCasino(error.to_string()))?;
        self.connection().execute(
            "INSERT INTO casino_meta (id, meta_json)
             VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET
                 meta_json = excluded.meta_json,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![payload],
        )?;
        Ok(())
    }

    /// Load the active in-progress Casino run, if any.
    pub fn load_casino_run(&self) -> Result<Option<CasinoRun>, DbError> {
        let payload: Option<String> = self
            .connection()
            .query_row(
                "SELECT run_json FROM casino_active_run WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let Some(payload) = payload else {
            return Ok(None);
        };
        let run: CasinoRun = serde_json::from_str(&payload)
            .map_err(|error| DbError::CorruptCasino(error.to_string()))?;
        Ok(Some(run))
    }

    /// Persist the active Casino run. Upserts the single active-run row.
    pub fn save_casino_run(&mut self, run: &CasinoRun) -> Result<(), DbError> {
        let payload = serde_json::to_string(run)
            .map_err(|error| DbError::CorruptCasino(error.to_string()))?;
        self.connection().execute(
            "INSERT INTO casino_active_run (id, run_json)
             VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET
                 run_json = excluded.run_json,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![payload],
        )?;
        Ok(())
    }

    /// Remove the active run (abandon / run over / fresh start).
    pub fn clear_casino_run(&mut self) -> Result<(), DbError> {
        self.connection()
            .execute("DELETE FROM casino_active_run WHERE id = 1", [])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::casino::{evaluate_challenges, start_run, ChallengeId, PerkId, StarterArchetype};

    #[test]
    fn casino_meta_and_active_run_round_trip() {
        let mut database = Database::open_in_memory().expect("database");
        let mut meta = CasinoMeta::default();
        assert_eq!(meta.discovered_perks.len(), 0);
        meta.discovered_perks.insert(PerkId::RocketBoots);
        meta.lifetime_stats.match_wins = 2;
        meta.lifetime_stats.bosses_beaten.insert(5);
        evaluate_challenges(&mut meta, None);
        assert!(meta.completed_challenges.contains(&ChallengeId::FirstBlood));
        database.save_casino_meta(&meta).expect("save meta");
        let loaded = database.load_casino_meta().expect("load meta");
        assert_eq!(loaded.completed_challenges, meta.completed_challenges);
        assert_eq!(loaded.discovered_perks, meta.discovered_perks);
        assert!(loaded.archetype_available(StarterArchetype::ChaosCult));

        let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 42).expect("run");
        run.chips = 777;
        database.save_casino_run(&run).expect("save run");
        let loaded_run = database
            .load_casino_run()
            .expect("load run")
            .expect("run exists");
        assert_eq!(loaded_run.chips, 777);
        assert_eq!(loaded_run.match_number, 1);
        assert_eq!(loaded_run.starters, run.starters);
        assert_eq!(loaded_run.squad.len(), 18);

        database.clear_casino_run().expect("clear run");
        assert!(database.load_casino_run().expect("query").is_none());
    }

    #[test]
    fn corrupt_casino_payload_is_rejected() {
        let mut database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO casino_meta (id, meta_json) VALUES (1, 'not json')",
                [],
            )
            .expect("insert");
        assert!(matches!(
            database.load_casino_meta(),
            Err(DbError::CorruptCasino(_))
        ));
        database
            .connection()
            .execute(
                "INSERT INTO casino_active_run (id, run_json) VALUES (1, '{}')",
                [],
            )
            .expect("insert");
        assert!(matches!(
            database.load_casino_run(),
            Err(DbError::CorruptCasino(_))
        ));
    }
}
