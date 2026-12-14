//! Finished live-match snapshots.
//!
//! The JSON payload is opaque to this crate: `src-tauri` owns the live DTO and
//! stores it verbatim. Keeping the metadata in real columns means a match can be
//! found and listed without parsing a large event stream.

use rusqlite::{params, OptionalExtension, Row};

use crate::{Database, DbError};

/// A finished live match as stored in SQLite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveMatchRecord {
    pub fixture_id: u32,
    pub season_start_year: u16,
    pub match_date: String,
    pub home_club_id: u32,
    pub away_club_id: u32,
    pub home_goals: u8,
    pub away_goals: u8,
    pub seed: u64,
    pub payload_json: String,
    pub created_at: String,
    pub updated_at: String,
}

impl Database {
    /// Insert or replace the snapshot for one fixture.
    pub fn save_live_match_report(&mut self, record: &LiveMatchRecord) -> Result<(), DbError> {
        if record.payload_json.trim().is_empty() {
            return Err(DbError::CorruptLiveMatch(
                "payload must not be empty".to_string(),
            ));
        }
        self.connection().execute(
            "INSERT INTO live_match_reports (
                 fixture_id, season_start_year, match_date, home_club_id, away_club_id,
                 home_goals, away_goals, seed, payload_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(fixture_id) DO UPDATE SET
                 season_start_year = excluded.season_start_year,
                 match_date = excluded.match_date,
                 home_club_id = excluded.home_club_id,
                 away_club_id = excluded.away_club_id,
                 home_goals = excluded.home_goals,
                 away_goals = excluded.away_goals,
                 seed = excluded.seed,
                 payload_json = excluded.payload_json,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
            params![
                i64::from(record.fixture_id),
                i64::from(record.season_start_year),
                record.match_date,
                i64::from(record.home_club_id),
                i64::from(record.away_club_id),
                i64::from(record.home_goals),
                i64::from(record.away_goals),
                record.seed as i64,
                record.payload_json,
            ],
        )?;
        Ok(())
    }

    /// Load a snapshot by fixture id.
    pub fn load_live_match_report(
        &self,
        fixture_id: u32,
    ) -> Result<Option<LiveMatchRecord>, DbError> {
        self.connection()
            .query_row(
                &format!("{LIVE_SELECT} WHERE fixture_id = ?1"),
                [i64::from(fixture_id)],
                live_record_from_row,
            )
            .optional()
            .map_err(DbError::from)
    }

    /// Every archived live match, newest first.
    pub fn list_live_match_reports(&self) -> Result<Vec<LiveMatchRecord>, DbError> {
        let mut statement = self.connection().prepare(&format!(
            "{LIVE_SELECT} ORDER BY match_date DESC, fixture_id DESC"
        ))?;
        let mut rows = statement.query([])?;
        let mut reports = Vec::new();
        while let Some(row) = rows.next()? {
            reports.push(live_record_from_row(row)?);
        }
        Ok(reports)
    }

    /// Drop every archived snapshot. Used when a brand-new career starts so an
    /// old timeline cannot leak into the new fixture ids.
    pub fn clear_live_match_reports(&mut self) -> Result<usize, DbError> {
        self.connection()
            .execute("DELETE FROM live_match_reports", [])
            .map_err(DbError::from)
    }

    /// Remove one archived snapshot. The career save is unaffected.
    pub fn delete_live_match_report(&mut self, fixture_id: u32) -> Result<bool, DbError> {
        let removed = self.connection().execute(
            "DELETE FROM live_match_reports WHERE fixture_id = ?1",
            [i64::from(fixture_id)],
        )?;
        Ok(removed > 0)
    }
}

const LIVE_SELECT: &str = "SELECT fixture_id, season_start_year, match_date, home_club_id,
         away_club_id, home_goals, away_goals, seed, payload_json, created_at, updated_at
  FROM live_match_reports";

fn live_record_from_row(row: &Row<'_>) -> rusqlite::Result<LiveMatchRecord> {
    let fixture_id: i64 = row.get(0)?;
    let season_start_year: i64 = row.get(1)?;
    let home_club_id: i64 = row.get(3)?;
    let away_club_id: i64 = row.get(4)?;
    let home_goals: i64 = row.get(5)?;
    let away_goals: i64 = row.get(6)?;
    Ok(LiveMatchRecord {
        fixture_id: u32::try_from(fixture_id)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, fixture_id))?,
        season_start_year: u16::try_from(season_start_year)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(1, season_start_year))?,
        match_date: row.get(2)?,
        home_club_id: u32::try_from(home_club_id)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(3, home_club_id))?,
        away_club_id: u32::try_from(away_club_id)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(4, away_club_id))?,
        home_goals: u8::try_from(home_goals)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(5, home_goals))?,
        away_goals: u8::try_from(away_goals)
            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(6, away_goals))?,
        seed: row.get::<_, i64>(7)? as u64,
        payload_json: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(fixture_id: u32) -> LiveMatchRecord {
        LiveMatchRecord {
            fixture_id,
            season_start_year: 2025,
            match_date: "2025-08-09".to_string(),
            home_club_id: 1,
            away_club_id: 2,
            home_goals: 3,
            away_goals: 1,
            seed: 42,
            payload_json: r#"{"fixtureId":1,"minute":90}"#.to_string(),
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[test]
    fn a_live_match_snapshot_round_trips_and_updates() {
        let mut database = Database::open_in_memory().expect("database");
        assert!(database.load_live_match_report(7).expect("query").is_none());

        database
            .save_live_match_report(&record(7))
            .expect("insert snapshot");
        let loaded = database
            .load_live_match_report(7)
            .expect("load")
            .expect("snapshot exists");
        assert_eq!(loaded.fixture_id, 7);
        assert_eq!(loaded.home_goals, 3);
        assert_eq!(loaded.payload_json, record(7).payload_json);

        let mut updated = record(7);
        updated.home_goals = 4;
        updated.payload_json = r#"{"fixtureId":7,"minute":90}"#.to_string();
        database
            .save_live_match_report(&updated)
            .expect("update snapshot");
        assert_eq!(database.list_live_match_reports().expect("list").len(), 1);
        assert_eq!(
            database
                .load_live_match_report(7)
                .expect("load")
                .expect("snapshot")
                .home_goals,
            4
        );

        assert!(database
            .delete_live_match_report(7)
            .expect("delete snapshot"));
        assert!(database.load_live_match_report(7).expect("query").is_none());

        database
            .save_live_match_report(&record(8))
            .expect("insert another");
        assert_eq!(database.clear_live_match_reports().expect("clear"), 1);
        assert!(database.list_live_match_reports().expect("list").is_empty());
    }

    #[test]
    fn empty_snapshots_are_rejected() {
        let mut database = Database::open_in_memory().expect("database");
        let mut broken = record(9);
        broken.payload_json = "  ".to_string();
        assert!(matches!(
            database.save_live_match_report(&broken),
            Err(DbError::CorruptLiveMatch(_))
        ));
    }
}
