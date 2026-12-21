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

        let summary = self.save_summary_by_name(name)?;
        self.sync_game_identity_rows(summary.id, game)?;
        self.sync_game_history_rows(summary.id, game)?;
        self.sync_game_finance_and_cup_rows(summary.id, game)?;
        self.sync_game_club_memory_rows(summary.id, game)?;
        self.sync_game_monthly_awards_and_baselines(summary.id, game)?;
        self.sync_game_transfer_mechanics_rows(summary.id, game)?;
        self.sync_game_living_world_rows(summary.id, game)?;
        self.sync_game_tactical_meta_rows(summary.id, game)?;
        self.sync_game_dynamism_rows(summary.id, game)?;
        Ok(summary)
    }

    /// Mirror career history, honors, and club season stats into SQLite.
    fn sync_game_history_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in [
            "player_career_history",
            "player_honors",
            "club_season_stats",
        ] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO player_career_history (
                     owner_kind, owner_id, player_id, season_start_year, season_label,
                     stint, club_id, club_name, league_id, league_name, apps, starts,
                     minutes, goals, assists, clean_sheets, avg_rating, transfer_fee
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15, ?16, ?17
                 )",
            )?;
            let mut player_ids: Vec<u32> = game.player_career_history.keys().copied().collect();
            player_ids.extend(
                game.player_season_stints
                    .keys()
                    .copied()
                    .filter(|player_id| !game.player_career_history.contains_key(player_id)),
            );
            player_ids.sort_unstable();
            player_ids.dedup();
            for player_id in player_ids {
                let mut rows: Vec<&sim_core::PlayerCareerSeason> = game
                    .player_career_history
                    .get(&player_id)
                    .map_or_else(Vec::new, |rows| rows.iter().collect());
                if let Some(stints) = game.player_season_stints.get(&player_id) {
                    rows.extend(stints.iter());
                }
                let mut stint_by_season: std::collections::HashMap<u16, i64> =
                    std::collections::HashMap::new();
                for row in rows {
                    let next_stint = stint_by_season.entry(row.season_start_year).or_insert(0);
                    let stint = *next_stint;
                    *next_stint += 1;
                    insert.execute(params![
                        save_id,
                        i64::from(player_id),
                        i64::from(row.season_start_year),
                        &row.season,
                        stint,
                        row.club_id.map(i64::from),
                        &row.club_name,
                        row.league_id.map(i64::from),
                        &row.league_name,
                        i64::from(row.apps),
                        i64::from(row.starts),
                        i64::from(row.minutes),
                        i64::from(row.goals),
                        i64::from(row.assists),
                        i64::from(row.clean_sheets),
                        row.avg_rating,
                        row.transfer_fee
                    ])?;
                }
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO player_honors (
                     owner_kind, owner_id, player_id, honor_index, season_start_year,
                     season_label, kind, label, club_name
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            let mut player_ids: Vec<u32> = game.player_honors.keys().copied().collect();
            player_ids.sort_unstable();
            for player_id in player_ids {
                if let Some(honors) = game.player_honors.get(&player_id) {
                    for (index, honor) in honors.iter().enumerate() {
                        insert.execute(params![
                            save_id,
                            i64::from(player_id),
                            index as i64,
                            i64::from(honor.season_start_year),
                            &honor.season,
                            &honor.kind,
                            &honor.label,
                            &honor.club_name
                        ])?;
                    }
                }
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_season_stats (
                     owner_kind, owner_id, club_id, season_start_year, matches,
                     possession_sum, shots, goals_for, goals_against, clean_sheets,
                     attendance_total, capacity_total, yellow_cards, red_cards,
                     identity_alignment_sum, identity_matches
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15
                 )",
            )?;
            for stats in game.club_season_stats.values() {
                insert.execute(params![
                    save_id,
                    i64::from(stats.club_id),
                    i64::from(game.season_start_year),
                    i64::from(stats.matches),
                    stats.possession_sum,
                    i64::from(stats.shots),
                    i64::from(stats.goals_for),
                    i64::from(stats.goals_against),
                    i64::from(stats.clean_sheets),
                    stats.attendance_total as i64,
                    stats.capacity_total as i64,
                    i64::from(stats.yellow_cards),
                    i64::from(stats.red_cards),
                    i64::from(stats.identity_alignment_sum),
                    i64::from(stats.identity_matches)
                ])?;
            }
        }
        Ok(())
    }

    /// Mirror current-season finance ledgers and cup structures into SQLite.
    fn sync_game_finance_and_cup_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in [
            "club_finance_ledgers",
            "cup_competitions",
            "cup_rounds",
            "cup_groups",
        ] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_finance_ledgers (
                     owner_kind, owner_id, club_id, season_start_year,
                     matchday, commercial, broadcast, prize_money, cup_gates,
                     transfer_income, player_wages, staff_wages, facility_upkeep,
                     matchday_costs, operations, board_dividends, transfer_spend,
                     facility_investment
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15, ?16, ?17
                 )",
            )?;
            for (club_id, ledger) in &game.finance.ledgers {
                insert.execute(params![
                    save_id,
                    i64::from(*club_id),
                    i64::from(ledger.season_start_year),
                    ledger.matchday,
                    ledger.commercial,
                    ledger.broadcast,
                    ledger.prize_money,
                    ledger.cup_gates,
                    ledger.transfer_income,
                    ledger.player_wages,
                    ledger.staff_wages,
                    ledger.facility_upkeep,
                    ledger.matchday_costs,
                    ledger.operations,
                    ledger.board_dividends,
                    ledger.transfer_spend,
                    ledger.facility_investment
                ])?;
            }
        }
        let mut competition_insert = connection.prepare(
            "INSERT INTO cup_competitions (
                 owner_kind, owner_id, season_start_year, cup_id, kind, name,
                 nation_id, winner_club_id, runner_up_club_id
             ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        let mut round_insert = connection.prepare(
            "INSERT INTO cup_rounds (
                 owner_kind, owner_id, season_start_year, cup_id, round_index,
                 stage, date_iso, drawn, completed, fixture_ids_json
             ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        )?;
        let mut group_insert = connection.prepare(
            "INSERT INTO cup_groups (
                 owner_kind, owner_id, season_start_year, cup_id, group_index,
                 name, club_ids_json, fixture_ids_json
             ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        let season = i64::from(game.cups.season_start_year);
        for cup in &game.cups.domestic {
            competition_insert.execute(params![
                save_id,
                season,
                i64::from(cup.id),
                "domestic",
                &cup.name,
                i64::from(cup.nation_id),
                cup.winner.map(i64::from),
                cup.runner_up.map(i64::from)
            ])?;
            for (index, round) in cup.rounds.iter().enumerate() {
                let fixtures_json =
                    serde_json::to_string(&round.fixture_ids).unwrap_or_else(|_| "[]".to_string());
                round_insert.execute(params![
                    save_id,
                    season,
                    i64::from(cup.id),
                    index as i64,
                    format!("{:?}", round.stage).to_ascii_lowercase(),
                    round.date.to_iso(),
                    i64::from(round.drawn),
                    i64::from(round.completed),
                    fixtures_json
                ])?;
            }
        }
        if let Some(cup) = &game.cups.continental {
            competition_insert.execute(params![
                save_id,
                season,
                i64::from(cup.id),
                "continental",
                &cup.name,
                Option::<i64>::None,
                cup.winner.map(i64::from),
                cup.runner_up.map(i64::from)
            ])?;
            for (group_index, group) in cup.groups.iter().enumerate() {
                let clubs_json =
                    serde_json::to_string(&group.club_ids).unwrap_or_else(|_| "[]".to_string());
                let fixtures_json =
                    serde_json::to_string(&group.fixture_ids).unwrap_or_else(|_| "[]".to_string());
                group_insert.execute(params![
                    save_id,
                    season,
                    i64::from(cup.id),
                    group_index as i64,
                    &group.name,
                    clubs_json,
                    fixtures_json
                ])?;
            }
            for (index, round) in cup.knockout.iter().enumerate() {
                let fixtures_json =
                    serde_json::to_string(&round.fixture_ids).unwrap_or_else(|_| "[]".to_string());
                round_insert.execute(params![
                    save_id,
                    season,
                    i64::from(cup.id),
                    index as i64,
                    format!("{:?}", round.stage).to_ascii_lowercase(),
                    round.date.to_iso(),
                    i64::from(round.drawn),
                    i64::from(round.completed),
                    fixtures_json
                ])?;
            }
        }
        Ok(())
    }

    /// Mirror club records, player-club totals, and rivalries into SQLite.
    fn sync_game_club_memory_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in ["club_records", "club_player_totals", "club_rivalries"] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_records (
                     owner_kind, owner_id, club_id,
                     top_scorer_player_id, top_scorer_name, top_scorer_goals,
                     appearance_leader_player_id, appearance_leader_name, appearance_leader_apps,
                     most_goals_player_id, most_goals_player_name, most_goals_goals, most_goals_season,
                     record_paid_player_id, record_paid_player_name, record_paid_fee,
                     record_paid_season, record_paid_counterparty_id, record_paid_counterparty_name,
                     record_received_player_id, record_received_player_name, record_received_fee,
                     record_received_season, record_received_counterparty_id,
                     record_received_counterparty_name,
                     biggest_win_scoreline, biggest_win_goals_for, biggest_win_goals_against,
                     biggest_win_opponent_id, biggest_win_opponent_name, biggest_win_competition,
                     biggest_win_date,
                     heaviest_defeat_scoreline, heaviest_defeat_goals_for,
                     heaviest_defeat_goals_against, heaviest_defeat_opponent_id,
                     heaviest_defeat_opponent_name, heaviest_defeat_competition,
                     heaviest_defeat_date,
                     highest_finish_tier, highest_finish_position, highest_finish_season,
                     league_titles, domestic_cups, continental_cups
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24,
                     ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35, ?36,
                     ?37, ?38, ?39, ?40, ?41, ?42, ?43, ?44
                 )",
            )?;
            for (club_id, records) in &game.club_records {
                let top_scorer = records.top_scorer.as_ref();
                let appearance = records.appearance_leader.as_ref();
                let season_goals = records.most_goals_in_season.as_ref();
                let paid = records.record_transfer_paid.as_ref();
                let received = records.record_transfer_received.as_ref();
                let biggest = records.biggest_win.as_ref();
                let defeat = records.heaviest_defeat.as_ref();
                let finish = records.highest_league_finish.as_ref();
                insert.execute(params![
                    save_id,
                    i64::from(*club_id),
                    top_scorer.map(|record| i64::from(record.player_id)),
                    top_scorer.map(|record| record.player_name.as_str()),
                    top_scorer.map_or(0i64, |record| i64::from(record.goals)),
                    appearance.map(|record| i64::from(record.player_id)),
                    appearance.map(|record| record.player_name.as_str()),
                    appearance.map_or(0i64, |record| i64::from(record.apps)),
                    season_goals.map(|record| i64::from(record.player_id)),
                    season_goals.map(|record| record.player_name.as_str()),
                    season_goals.map_or(0i64, |record| i64::from(record.goals)),
                    season_goals.map(|record| record.season.as_str()),
                    paid.and_then(|record| record.player_id).map(i64::from),
                    paid.map(|record| record.player_name.as_str()),
                    paid.map_or(0i64, |record| record.fee),
                    paid.map(|record| record.season.as_str()),
                    paid.and_then(|record| record.counterparty_club_id)
                        .map(i64::from),
                    paid.map(|record| record.counterparty_club_name.as_str()),
                    received.and_then(|record| record.player_id).map(i64::from),
                    received.map(|record| record.player_name.as_str()),
                    received.map_or(0i64, |record| record.fee),
                    received.map(|record| record.season.as_str()),
                    received
                        .and_then(|record| record.counterparty_club_id)
                        .map(i64::from),
                    received.map(|record| record.counterparty_club_name.as_str()),
                    biggest.map(|record| record.scoreline.as_str()),
                    biggest.map_or(0i64, |record| i64::from(record.goals_for)),
                    biggest.map_or(0i64, |record| i64::from(record.goals_against)),
                    biggest.map(|record| i64::from(record.opponent_club_id)),
                    biggest.map(|record| record.opponent_name.as_str()),
                    biggest.map(|record| record.competition.as_str()),
                    biggest.map(|record| record.date.to_iso()),
                    defeat.map(|record| record.scoreline.as_str()),
                    defeat.map_or(0i64, |record| i64::from(record.goals_for)),
                    defeat.map_or(0i64, |record| i64::from(record.goals_against)),
                    defeat.map(|record| i64::from(record.opponent_club_id)),
                    defeat.map(|record| record.opponent_name.as_str()),
                    defeat.map(|record| record.competition.as_str()),
                    defeat.map(|record| record.date.to_iso()),
                    finish.map(|record| i64::from(record.tier)),
                    finish.map(|record| i64::from(record.position)),
                    finish.map(|record| record.season.as_str()),
                    i64::from(records.trophies.league_titles),
                    i64::from(records.trophies.domestic_cups),
                    i64::from(records.trophies.continental_cups),
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_player_totals (
                     owner_kind, owner_id, club_id, player_id, player_name, apps, goals
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (club_id, players) in &game.player_club_totals {
                for (player_id, total) in players {
                    insert.execute(params![
                        save_id,
                        i64::from(*club_id),
                        i64::from(*player_id),
                        &total.player_name,
                        i64::from(total.apps),
                        i64::from(total.goals)
                    ])?;
                }
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_rivalries (
                     owner_kind, owner_id, club_a, club_b, kind
                 ) VALUES ('save', ?1, ?2, ?3, ?4)",
            )?;
            for rivalry in &game.world.rivalries {
                if rivalry.club_a == rivalry.club_b {
                    continue;
                }
                let (club_a, club_b) = if rivalry.club_a < rivalry.club_b {
                    (rivalry.club_a, rivalry.club_b)
                } else {
                    (rivalry.club_b, rivalry.club_a)
                };
                insert.execute(params![
                    save_id,
                    i64::from(club_a),
                    i64::from(club_b),
                    rivalry.kind.code()
                ])?;
            }
        }
        Ok(())
    }

    /// Mirror monthly awards and attribute baselines into SQLite.
    fn sync_game_monthly_awards_and_baselines(
        &self,
        save_id: i64,
        game: &Game,
    ) -> Result<(), DbError> {
        let connection = self.connection();
        for table in ["monthly_awards", "player_attribute_baselines"] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO monthly_awards (
                     owner_kind, owner_id, season_start_year, award_year, award_month,
                     league_id, league_name, player_id, player_name, player_club_id,
                     player_club_name, player_detail, manager_club_id, manager_club_name,
                     manager_detail, runner_up_club_id, runner_up_club_name,
                     runner_up_detail, shortlist_json
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15, ?16, ?17, ?18
                 )",
            )?;
            for awards in &game.monthly_awards {
                let shortlist_json = serde_json::to_string(&awards.player_shortlist)
                    .unwrap_or_else(|_| "[]".to_string());
                let player = awards.player_of_month.as_ref();
                let manager = awards.manager_of_month.as_ref();
                let runner_up = awards.manager_runner_up.as_ref();
                insert.execute(params![
                    save_id,
                    i64::from(awards.season_start_year),
                    i64::from(awards.year),
                    i64::from(awards.month),
                    i64::from(awards.league_id),
                    &awards.league_name,
                    player.map(|winner| i64::from(winner.player_id)),
                    player.map(|winner| winner.player_name.as_str()),
                    player.and_then(|winner| winner.club_id).map(i64::from),
                    player.map(|winner| winner.club_name.as_str()),
                    player.map(|winner| winner.detail.as_str()),
                    manager.map(|winner| i64::from(winner.club_id)),
                    manager.map(|winner| winner.club_name.as_str()),
                    manager.map(|winner| winner.detail.as_str()),
                    runner_up.map(|winner| i64::from(winner.club_id)),
                    runner_up.map(|winner| winner.club_name.as_str()),
                    runner_up.map(|winner| winner.detail.as_str()),
                    shortlist_json
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO player_attribute_baselines (
                     owner_kind, owner_id, player_id, finishing, passing, dribbling,
                     tackling, marking, crossing, goalkeeping, decisions, vision,
                     composure, work_rate, leadership, pace, stamina, strength
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                     ?13, ?14, ?15, ?16, ?17
                 )",
            )?;
            for (player_id, attributes) in &game.season_attribute_baselines {
                insert.execute(params![
                    save_id,
                    i64::from(*player_id),
                    i64::from(attributes.finishing),
                    i64::from(attributes.passing),
                    i64::from(attributes.dribbling),
                    i64::from(attributes.tackling),
                    i64::from(attributes.marking),
                    i64::from(attributes.crossing),
                    i64::from(attributes.goalkeeping),
                    i64::from(attributes.decisions),
                    i64::from(attributes.vision),
                    i64::from(attributes.composure),
                    i64::from(attributes.work_rate),
                    i64::from(attributes.leadership),
                    i64::from(attributes.pace),
                    i64::from(attributes.stamina),
                    i64::from(attributes.strength)
                ])?;
            }
        }
        Ok(())
    }

    /// Keep the queryable identity tables in step with the JSON career payload.
    /// Mirror named managers, head-to-head records, world events, and Season
    /// Wrapped recaps into SQLite.
    fn sync_game_living_world_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in [
            "ai_managers",
            "manager_head_to_head",
            "world_event_history",
            "season_wrapped_summaries",
            "iconic_numbers",
            "former_club_players",
            "job_offers",
        ] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO ai_managers (
                     owner_kind, owner_id, manager_id, name, nationality, age,
                     reputation, preferred_identity, preferred_formation, club_id,
                     hired_date, wins, draws, losses, trophies,
                     former_player_id, mentor_club_id, former_player_of_user,
                     career_apps_for_user
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                           ?15, ?16, ?17, ?18)",
            )?;
            for manager in &game.ai_managers {
                insert.execute(params![
                    save_id,
                    i64::from(manager.id),
                    &manager.name,
                    &manager.nationality,
                    i64::from(manager.age),
                    i64::from(manager.reputation),
                    manager.preferred_identity.code(),
                    manager.preferred_formation.code(),
                    manager.club_id.map(i64::from),
                    manager.hired_date.to_iso(),
                    i64::from(manager.wins),
                    i64::from(manager.draws),
                    i64::from(manager.losses),
                    i64::from(manager.trophies),
                    manager.former_player_id.map(i64::from),
                    manager.mentor_club_id.map(i64::from),
                    i64::from(manager.former_player_of_user),
                    i64::from(manager.career_apps_for_user)
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO manager_head_to_head (
                     owner_kind, owner_id, manager_id, wins, draws, losses,
                     goals_for, goals_against, last_results_json
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            let mut manager_ids: Vec<u32> = game.manager_h2h.keys().copied().collect();
            manager_ids.sort_unstable();
            for manager_id in manager_ids {
                let Some(record) = game.manager_h2h.get(&manager_id) else {
                    continue;
                };
                let last_results_json = serde_json::to_string(&record.last_results)
                    .map_err(|error| DbError::CorruptSave(error.to_string()))?;
                insert.execute(params![
                    save_id,
                    i64::from(manager_id),
                    i64::from(record.wins),
                    i64::from(record.draws),
                    i64::from(record.losses),
                    i64::from(record.goals_for),
                    i64::from(record.goals_against),
                    last_results_json
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO world_event_history (
                     owner_kind, owner_id, event_index, season, kind, club_id, nation_id
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for (index, record) in game.world_event_history.iter().enumerate() {
                insert.execute(params![
                    save_id,
                    index as i64,
                    i64::from(record.season),
                    record.kind.code(),
                    i64::from(record.club_id),
                    record.nation_id.map(i64::from)
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO season_wrapped_summaries (
                     owner_kind, owner_id, season_start_year, season_label, payload_json, club_id
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5)",
            )?;
            for summary in &game.season_wrapped_summaries {
                let payload_json = serde_json::to_string(summary)
                    .map_err(|error| DbError::CorruptSave(error.to_string()))?;
                insert.execute(params![
                    save_id,
                    i64::from(summary.season_start_year),
                    &summary.season_label,
                    payload_json,
                    summary.club_id.map(i64::from)
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO iconic_numbers (
                     owner_kind, owner_id, club_id, number, legend_name,
                     legend_player_id, retired_season, holder_player_id
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for club in &game.world.clubs {
                for record in &club.iconic_numbers {
                    insert.execute(params![
                        save_id,
                        i64::from(club.id),
                        i64::from(record.number),
                        &record.legend_name,
                        i64::from(record.legend_player_id),
                        i64::from(record.retired_season),
                        record.holder_player_id.map(i64::from)
                    ])?;
                }
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO former_club_players (
                     owner_kind, owner_id, club_id, player_id, player_name, position,
                     departed_season, apps, goals, assists, clean_sheets, avg_rating,
                     transfer_fee, retired
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            )?;
            for record in &game.former_club_players {
                insert.execute(params![
                    save_id,
                    i64::from(record.club_id),
                    i64::from(record.player_id),
                    &record.player_name,
                    record.position.code(),
                    i64::from(record.departed_season),
                    i64::from(record.apps),
                    i64::from(record.goals),
                    i64::from(record.assists),
                    i64::from(record.clean_sheets),
                    record.avg_rating,
                    record.transfer_fee,
                    i64::from(record.retired)
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO job_offers (
                     owner_kind, owner_id, offer_id, club_id, offered_on, expires_on,
                     window, storyline_hook, narrative, former_club_id
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for offer in &game.job_offers {
                let window = match offer.window {
                    sim_core::JobOfferWindow::January => "january",
                    sim_core::JobOfferWindow::Summer => "summer",
                };
                insert.execute(params![
                    save_id,
                    offer.id.min(i64::MAX as u64) as i64,
                    i64::from(offer.club_id),
                    offer.offered_on.to_iso(),
                    offer.expires_on.to_iso(),
                    window,
                    offer.storyline_hook.code(),
                    &offer.narrative,
                    offer.former_club_id.map(i64::from)
                ])?;
            }
        }
        Ok(())
    }

    /// Mirror three-year board chapters, club charters, nation coefficients,
    /// and dynamic nation state into SQLite.
    fn sync_game_dynamism_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in [
            "board_chapters",
            "nation_coefficients",
            "nation_dynamics",
            "club_charters",
        ] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO board_chapters (
                     owner_kind, owner_id, record_kind, record_index, kind, title,
                     start_season, end_season, target_summary, progress_pct,
                     reward_summary, completed
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )?;
            if let Some(chapter) = &game.active_chapter {
                insert.execute(params![
                    save_id,
                    "active",
                    0i64,
                    chapter.kind.code(),
                    &chapter.title,
                    i64::from(chapter.start_season),
                    i64::from(chapter.end_season),
                    &chapter.target_summary,
                    i64::from(chapter.progress_pct),
                    &chapter.reward_summary,
                    0i64
                ])?;
            }
            for (index, record) in game.completed_chapters.iter().enumerate() {
                insert.execute(params![
                    save_id,
                    "completed",
                    index as i64,
                    record.kind.code(),
                    &record.title,
                    i64::from(record.start_season),
                    i64::from(record.end_season),
                    &record.target_summary,
                    i64::from(record.progress_pct),
                    &record.reward_summary,
                    i64::from(record.completed)
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO nation_coefficients (
                     owner_kind, owner_id, season, nation_id, points
                 ) VALUES ('save', ?1, ?2, ?3, ?4)",
            )?;
            for record in &game.nation_coefficients {
                insert.execute(params![
                    save_id,
                    i64::from(record.season),
                    i64::from(record.nation_id),
                    record.points
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO nation_dynamics (
                     owner_kind, owner_id, nation_id, rank, previous_rank,
                     reputation, regen_quality, broadcast_multiplier_bp
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for (nation_id, state) in &game.nation_dynamics {
                let nation = game.world.nation(*nation_id);
                let reputation = nation.map_or(state.baseline_reputation, |n| n.reputation);
                let regen = nation.map_or(state.baseline_regen_quality, |n| n.regen_quality);
                insert.execute(params![
                    save_id,
                    i64::from(*nation_id),
                    i64::from(state.rank.max(1)),
                    i64::from(state.previous_rank.max(1)),
                    i64::from(reputation),
                    i64::from(regen.max(1)),
                    i64::from(state.broadcast_multiplier_bp)
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_charters (
                     owner_kind, owner_id, club_id, charter
                 ) VALUES ('save', ?1, ?2, ?3)",
            )?;
            for club in &game.world.clubs {
                if let Some(charter) = club.charter {
                    insert.execute(params![save_id, i64::from(club.id), charter.code()])?;
                }
            }
        }
        Ok(())
    }

    /// Mirror tactical meta history, summer identity shifts, and federation
    /// directives into SQLite for audits and queries.
    fn sync_game_tactical_meta_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in [
            "league_meta_history",
            "league_tactical_shifts",
            "federation_directives",
        ] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO league_meta_history (
                     owner_kind, owner_id, season, league_id, champion_club_id,
                     champion_preset, preset_counts_json
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for snapshot in &game.league_meta_history {
                let preset_counts_json = serde_json::to_string(&snapshot.preset_counts)
                    .map_err(|error| DbError::CorruptSave(error.to_string()))?;
                insert.execute(params![
                    save_id,
                    i64::from(snapshot.season),
                    i64::from(snapshot.league_id),
                    i64::from(snapshot.champion_club_id),
                    snapshot.champion_preset.code(),
                    preset_counts_json
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO league_tactical_shifts (
                     owner_kind, owner_id, season, league_id, club_id,
                     from_preset, to_preset, dominant_preset, shift_kind
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for shift in &game.league_tactical_shifts {
                insert.execute(params![
                    save_id,
                    i64::from(shift.season),
                    i64::from(shift.league_id),
                    i64::from(shift.club_id),
                    shift.from_preset.code(),
                    shift.to_preset.code(),
                    shift.dominant_preset.code(),
                    shift.kind.code()
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO federation_directives (
                     owner_kind, owner_id, directive_index, kind, start_season,
                     end_season, headline, effect_summary, active
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            let mut index = 0i64;
            for directive in &game.directive_history {
                let active = game.active_directive.as_ref() == Some(directive);
                insert.execute(params![
                    save_id,
                    index,
                    directive.kind.code(),
                    i64::from(directive.start_season),
                    i64::from(directive.end_season),
                    &directive.headline,
                    &directive.effect_summary,
                    i64::from(active)
                ])?;
                index += 1;
            }
            if let Some(directive) = &game.active_directive {
                if !game.directive_history.contains(directive) {
                    insert.execute(params![
                        save_id,
                        index,
                        directive.kind.code(),
                        i64::from(directive.start_season),
                        i64::from(directive.end_season),
                        &directive.headline,
                        &directive.effect_summary,
                        1i64
                    ])?;
                }
            }
        }
        Ok(())
    }

    fn sync_game_identity_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in [
            "club_identities",
            "match_identity_pulses",
            "club_identity_history",
            "loan_agreements",
            "pending_transfers",
        ] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_identities (
                     owner_kind, owner_id, club_id, preset, possession, pressing,
                     tempo, attacking_risk, squad_ethos
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for club in &game.world.clubs {
                let identity = game.club_identity(club.id);
                insert.execute(params![
                    save_id,
                    i64::from(club.id),
                    identity.preset.code(),
                    i64::from(identity.axes.possession),
                    i64::from(identity.axes.pressing),
                    i64::from(identity.axes.tempo),
                    i64::from(identity.axes.attacking_risk),
                    identity.squad_ethos.code()
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO match_identity_pulses (
                     owner_kind, owner_id, fixture_id, club_id, season_start_year,
                     matchday, alignment_score, possession, pressing, tempo,
                     attacking_risk, tags_json, intent_score, outcome_score,
                     verdict, verdict_detail, formation, mentality, passing_style, pressing_style,
                     marking_style
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                     ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20
                 )",
            )?;
            for (fixture_id, pair) in &game.match_identity_pulses {
                let fixture = game
                    .world
                    .fixtures
                    .iter()
                    .find(|fixture| fixture.id == *fixture_id);
                let season_start_year =
                    fixture.map_or(game.season_start_year, |fixture| fixture.season_start_year);
                let matchday = fixture.map_or(0, |fixture| fixture.matchday);
                for pulse in [&pair.home, &pair.away] {
                    let tags = pulse.tags.iter().map(|tag| tag.code()).collect::<Vec<_>>();
                    let tags_json =
                        serde_json::to_string(&tags).unwrap_or_else(|_| "[]".to_string());
                    insert.execute(params![
                        save_id,
                        i64::from(*fixture_id),
                        i64::from(pulse.club_id),
                        i64::from(season_start_year),
                        i64::from(matchday),
                        i64::from(pulse.alignment_score),
                        i64::from(pulse.axes.possession),
                        i64::from(pulse.axes.pressing),
                        i64::from(pulse.axes.tempo),
                        i64::from(pulse.axes.attacking_risk),
                        tags_json,
                        i64::from(pulse.intent_score),
                        i64::from(pulse.outcome_score),
                        pulse.verdict.code(),
                        &pulse.verdict_detail,
                        pulse.tactics.formation.code(),
                        pulse.tactics.mentality.code(),
                        pulse.tactics.passing.code(),
                        pulse.tactics.pressing.code(),
                        pulse.tactics.marking.code()
                    ])?;
                }
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO club_identity_history (
                     owner_kind, owner_id, club_id, season_start_year, season_label,
                     preset, target_possession, target_pressing, target_tempo,
                     target_attacking_risk, actual_possession, actual_pressing,
                     actual_tempo, actual_attacking_risk, squad_ethos,
                     alignment_score, league_position
                 ) VALUES (
                     'save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                     ?14, ?15, ?16
                 )",
            )?;
            for entry in &game.identity_history {
                insert.execute(params![
                    save_id,
                    i64::from(game.user_club_id),
                    i64::from(entry.season_start_year),
                    &entry.season_label,
                    entry.preset.code(),
                    i64::from(entry.target_axes.possession),
                    i64::from(entry.target_axes.pressing),
                    i64::from(entry.target_axes.tempo),
                    i64::from(entry.target_axes.attacking_risk),
                    i64::from(entry.actual_axes.possession),
                    i64::from(entry.actual_axes.pressing),
                    i64::from(entry.actual_axes.tempo),
                    i64::from(entry.actual_axes.attacking_risk),
                    entry.squad_ethos.code(),
                    i64::from(entry.alignment_score),
                    entry.league_position.map(i64::from)
                ])?;
            }
        }
        Ok(())
    }

    /// Mirror active loans and Bosman pre-contracts into SQLite.
    fn sync_game_transfer_mechanics_rows(&self, save_id: i64, game: &Game) -> Result<(), DbError> {
        let connection = self.connection();
        for table in ["loan_agreements", "pending_transfers"] {
            connection.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO loan_agreements (
                     owner_kind, owner_id, player_id, parent_club_id, borrowing_club_id,
                     wage_share_pct, optional_buy_fee, end_date, can_recall
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for loan in &game.loans {
                insert.execute(params![
                    save_id,
                    i64::from(loan.player_id),
                    i64::from(loan.parent_club_id),
                    i64::from(loan.borrowing_club_id),
                    i64::from(loan.wage_share_pct),
                    loan.optional_buy_fee,
                    loan.end_date.to_iso(),
                    i64::from(loan.can_recall)
                ])?;
            }
        }
        {
            let mut insert = connection.prepare(
                "INSERT INTO pending_transfers (
                     owner_kind, owner_id, player_id, from_club_id, to_club_id,
                     wage, contract_years, squad_role, release_clause, effective_date
                 ) VALUES ('save', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for transfer in &game.pending_transfers {
                insert.execute(params![
                    save_id,
                    i64::from(transfer.player_id),
                    i64::from(transfer.from_club_id),
                    i64::from(transfer.to_club_id),
                    i64::from(transfer.wage),
                    i64::from(transfer.contract_years),
                    transfer.squad_role.code(),
                    transfer.release_clause,
                    transfer.effective_date.to_iso()
                ])?;
            }
        }
        Ok(())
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
        let backfilled_players = game.ensure_support_data();
        game.validate()
            .map_err(|error| DbError::CorruptSave(error.to_string()))?;
        if backfilled_players > 0 {
            // Persist the repaired attributes immediately so a hand-edited
            // player cannot come back broken if the session ends without a
            // manual save. The metadata columns are unchanged on purpose: this
            // is a repair, not a new save point.
            eprintln!(
                "repaired {backfilled_players} player record(s) whose attributes had drifted from current ability in save {save_id}"
            );
            let repaired = serde_json::to_string(&game)
                .map_err(|error| DbError::CorruptSave(error.to_string()))?;
            self.connection().execute(
                "UPDATE game_saves SET state_json = ?1 WHERE id = ?2",
                params![repaired, save_id],
            )?;
        }
        // Keep the queryable identity and history tables in sync after
        // upgrading a legacy payload with deterministic defaults.
        self.sync_game_identity_rows(save_id, &game)?;
        self.sync_game_history_rows(save_id, &game)?;
        self.sync_game_finance_and_cup_rows(save_id, &game)?;
        self.sync_game_club_memory_rows(save_id, &game)?;
        self.sync_game_monthly_awards_and_baselines(save_id, &game)?;
        self.sync_game_transfer_mechanics_rows(save_id, &game)?;
        self.sync_game_living_world_rows(save_id, &game)?;
        self.sync_game_tactical_meta_rows(save_id, &game)?;
        self.sync_game_dynamism_rows(save_id, &game)?;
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

    /// Delete one save slot and every mirrored row owned by it.
    ///
    /// Saves live as rows in the app database rather than loose files, so the
    /// safety boundary is the save id: only rows with `owner_kind = 'save'` and
    /// `owner_id = save_id` are touched, never world rows or other slots.
    pub fn delete_save(&self, save_id: i64) -> Result<bool, DbError> {
        if save_id <= 0 {
            return Ok(false);
        }
        let transaction = self.connection().unchecked_transaction()?;
        let exists: bool = transaction.query_row(
            "SELECT EXISTS(SELECT 1 FROM game_saves WHERE id = ?1)",
            [save_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Ok(false);
        }
        for table in [
            "player_career_history",
            "player_honors",
            "club_season_stats",
            "club_finance_ledgers",
            "cup_competitions",
            "cup_rounds",
            "cup_groups",
            "club_records",
            "club_player_totals",
            "club_rivalries",
            "monthly_awards",
            "player_attribute_baselines",
            "club_identities",
            "match_identity_pulses",
            "club_identity_history",
            "ai_managers",
            "manager_head_to_head",
            "world_event_history",
            "season_wrapped_summaries",
            "iconic_numbers",
            "former_club_players",
            "job_offers",
            "league_meta_history",
            "league_tactical_shifts",
            "federation_directives",
        ] {
            transaction.execute(
                &format!("DELETE FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"),
                [save_id],
            )?;
        }
        let removed = transaction.execute("DELETE FROM game_saves WHERE id = ?1", [save_id])?;
        transaction.commit()?;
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
    fn loading_a_save_repairs_and_persists_hand_edited_ability_drift() {
        let mut game = fresh_game();
        let club_id = game.user_club_id;
        let player_id = game
            .world
            .senior_players_of_club(club_id)
            .find(|player| player.position == sim_core::Position::Striker)
            .expect("a striker")
            .id;
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .expect("player");
            player.attributes = sim_core::Attributes::from_values([13; 15]);
            player.attributes.goalkeeping = 4;
            player.hidden.current_ability = 190;
            player.hidden.potential = 190;
        }
        let mut database = Database::open_in_memory().expect("database");
        let saved = database.save_game("Drift", &game).expect("save");

        let loaded = database.load_game(saved.id).expect("load");
        let repaired = loaded.game.world.player(player_id).expect("player");
        assert_eq!(sim_core::implied_ca_from_attributes(repaired), 190);
        assert_eq!(repaired.attributes.goalkeeping, 4);
        assert!((17..=20).contains(&repaired.attributes.finishing));

        // The repair is written back during load, so the stored payload is
        // already consistent even if the session ends without another save.
        let state_json: String = database
            .connection()
            .query_row(
                "SELECT state_json FROM game_saves WHERE id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("stored payload");
        let stored: Game = serde_json::from_str(&state_json).expect("payload parses");
        let stored_player = stored.world.player(player_id).expect("stored player");
        assert_eq!(sim_core::implied_ca_from_attributes(stored_player), 190);
    }

    #[test]
    fn delete_save_is_path_safe_and_cleans_only_the_target_slot() {
        // Save ids are database keys rather than filesystem paths, so traversal
        // cannot address another slot or world row. Cleanup is strictly scoped
        // to owner_kind = 'save' AND owner_id = save_id.
        let game = fresh_game();
        let mut database = Database::open_in_memory().expect("database");
        let keep = database.save_game("Keep", &game).expect("keep save");
        let target = database.save_game("Delete me", &game).expect("target save");
        let kept_rows: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_identities WHERE owner_kind = 'save' AND owner_id = ?1",
                [keep.id],
                |row| row.get(0),
            )
            .expect("kept mirror rows");
        assert!(kept_rows > 0);

        assert!(database.delete_save(target.id).expect("delete target"));
        let remaining = database.list_saves().expect("list saves");
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].id, keep.id);
        let target_rows: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_identities WHERE owner_kind = 'save' AND owner_id = ?1",
                [target.id],
                |row| row.get(0),
            )
            .expect("target mirror rows");
        assert_eq!(target_rows, 0);
        let kept_rows_after: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_identities WHERE owner_kind = 'save' AND owner_id = ?1",
                [keep.id],
                |row| row.get(0),
            )
            .expect("kept mirror rows after");
        assert_eq!(kept_rows_after, kept_rows);

        assert!(!database.delete_save(target.id).expect("already gone"));
        assert!(!database.delete_save(0).expect("zero id"));
        assert!(!database.delete_save(-5).expect("negative id"));
        assert!(!database.delete_save(9_999).expect("unknown id"));
    }

    #[test]
    fn saving_mirrors_attribute_baselines_and_legacy_saves_backfill_them() {
        let game = fresh_game();
        let mut database = Database::open_in_memory().expect("database");
        let saved = database.save_game("Baselines", &game).expect("save game");
        let mirrored: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM player_attribute_baselines
                 WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("baseline count");
        assert_eq!(mirrored as usize, game.season_attribute_baselines.len());

        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "season_attribute_baselines",
            "monthly_player_stats",
            "monthly_awards",
            "deadline_day",
        ] {
            object.remove(key);
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        database
            .connection()
            .execute(
                "UPDATE game_saves SET state_json = ?1 WHERE id = ?2",
                params![legacy_json, saved.id],
            )
            .expect("write legacy payload");

        let loaded = database.load_game(saved.id).expect("load legacy game");
        assert_eq!(
            loaded.game.season_attribute_baselines.len(),
            loaded.game.world.players.len()
        );
        loaded.game.validate().expect("backfilled game valid");
        let reloaded: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM player_attribute_baselines
                 WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("reloaded baseline count");
        assert_eq!(reloaded as usize, loaded.game.world.players.len());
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
            "scouting_assignments",
            "scouting_reports",
            "next_scouting_report_id",
            "last_scouting_digest_on",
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
        let database = Database::open_in_memory().expect("database");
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
            .staff
            .iter()
            .any(|member| member.role == sim_core::StaffRole::Scout));
        assert!(loaded
            .game
            .world
            .facilities
            .iter()
            .all(|facility| (1..=5).contains(&facility.scouting_level)));
        assert!(loaded
            .game
            .world
            .staff
            .iter()
            .filter(|member| member.role == sim_core::StaffRole::Scout)
            .all(|scout| scout.region_specialty.is_some()));
        assert!(loaded
            .game
            .world
            .players
            .iter()
            .any(|player| player.squad_tier == sim_core::SquadTier::Academy));
        loaded.game.validate().expect("seeded legacy game is valid");
    }

    #[test]
    fn legacy_save_without_visual_identity_is_seeded_deterministically() {
        let game = fresh_game();
        let expected = game.world.clubs.clone();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        if let Some(clubs) = value
            .get_mut("world")
            .and_then(|world| world.get_mut("clubs"))
            .and_then(|clubs| clubs.as_array_mut())
        {
            for club in clubs {
                let Some(club) = club.as_object_mut() else {
                    continue;
                };
                for key in [
                    "badge_shape",
                    "badge_pattern",
                    "badge_motif",
                    "home_kit_pattern",
                    "away_primary_color",
                    "away_secondary_color",
                    "away_kit_pattern",
                    "badge_established",
                    "badge_text",
                ] {
                    club.remove(key);
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy visual', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert_eq!(loaded.game.world.clubs, expected);
        loaded.game.validate().expect("seeded legacy game is valid");
        for club in &loaded.game.world.clubs {
            assert!(sim_core::contrast_ratio(club.away_primary_color, club.colors.primary) >= 4.5);
            assert_eq!(
                club.visual_identity(),
                sim_core::derive_club_visual_identity_with_name(club.id, club.colors, &club.name)
            );
        }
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
    fn a_pre_phase_ten_save_loads_with_seeded_club_identities() {
        let game = fresh_game();
        let expected_id = game.club_identity(game.user_club_id);
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "match_identity_pulses",
            "season_style",
            "identity_history",
            "identity_midseason_checked",
        ] {
            object.remove(key);
        }
        if let Some(world) = value
            .get_mut("world")
            .and_then(|world| world.as_object_mut())
        {
            if let Some(clubs) = world
                .get_mut("clubs")
                .and_then(|clubs| clubs.as_array_mut())
            {
                for club in clubs {
                    if let Some(club) = club.as_object_mut() {
                        club.remove("identity");
                    }
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy 9', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert!(loaded
            .game
            .world
            .clubs
            .iter()
            .all(|club| club.identity.is_some()));
        assert_eq!(loaded.game.club_identity(game.user_club_id), expected_id);
        loaded.game.validate().expect("seeded legacy game is valid");
        let identities: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_identities
                 WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("seeded identity count");
        assert_eq!(identities, loaded.game.world.clubs.len() as i64);
    }

    #[test]
    fn identity_rows_are_synced_with_the_save_payload() {
        let mut game = fresh_game();
        let _ = game.advance_day().expect("continue");
        let mut played = false;
        for _ in 0..20 {
            let report = game.advance_day().expect("continue");
            if report.matches_played > 0 || report.user_match.is_some() {
                played = true;
                break;
            }
        }
        assert!(played, "a matchday should be reached");
        game.identity_history
            .push(sim_core::ClubIdentityHistoryEntry {
                season_start_year: 2024,
                season_label: "2024/25".to_string(),
                club_id: Some(game.user_club_id),
                preset: sim_core::IdentityPreset::PragmaticGrind,
                target_axes: sim_core::TacticalAxes::new(48, 48, 45, 42),
                actual_axes: sim_core::TacticalAxes::new(50, 47, 44, 43),
                squad_ethos: sim_core::SquadEthos::BalancedCore,
                alignment_score: 92,
                league_position: Some(6),
            });
        let mut database = Database::open_in_memory().expect("database");
        let saved = database.save_game("Identity", &game).expect("save");
        let identities: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_identities
                 WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("club identity count");
        assert_eq!(identities, game.world.clubs.len() as i64);
        let pulses: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM match_identity_pulses
                 WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("pulse count");
        assert!(pulses >= 2, "completed match should store both pulses");
        let pulse_verdict: (i64, i64, String, String, String, String) = database
            .connection()
            .query_row(
                "SELECT intent_score, outcome_score, verdict, formation, pressing_style, marking_style
                 FROM match_identity_pulses
                 WHERE owner_kind = 'save' AND owner_id = ?1
                 LIMIT 1",
                [saved.id],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ))
                },
            )
            .expect("pulse verdict columns");
        assert!((0..=100).contains(&pulse_verdict.0));
        assert!((0..=100).contains(&pulse_verdict.1));
        assert!(!pulse_verdict.2.is_empty());
        assert!(!pulse_verdict.3.is_empty());
        assert!(!pulse_verdict.4.is_empty());
        assert!(!pulse_verdict.5.is_empty());
        let history: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_identity_history
                 WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("history count");
        assert_eq!(history, 1);

        let club_stats: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_season_stats
                 WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("club stats count");
        assert!(club_stats > 0, "played matches should persist club stats");
        let career_rows: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM player_career_history
                 WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("career history rows");
        assert!(career_rows > 0, "active player stints should persist");
    }

    #[test]
    fn loading_legacy_identity_data_refreshes_axes_and_marks_legacy_pulses() {
        let mut game = fresh_game();
        let mut played = false;
        for _ in 0..30 {
            let report = game.advance_day().expect("continue");
            if report.matches_played > 0 || report.user_match.is_some() {
                played = true;
                break;
            }
        }
        assert!(played, "a matchday should be reached");
        assert!(!game.match_identity_pulses.is_empty());

        let user_club_id = game.user_club_id;
        let mut value = serde_json::to_value(&game).expect("serialize game");
        if let Some(pulses) = value
            .get_mut("match_identity_pulses")
            .and_then(|pulses| pulses.as_object_mut())
        {
            for pair in pulses.values_mut() {
                for side in ["home", "away"] {
                    if let Some(pulse) = pair.get_mut(side).and_then(|pulse| pulse.as_object_mut())
                    {
                        for key in [
                            "intent_score",
                            "outcome_score",
                            "verdict",
                            "verdict_detail",
                            "tactics",
                        ] {
                            pulse.remove(key);
                        }
                    }
                }
            }
        }
        if let Some(clubs) = value
            .get_mut("world")
            .and_then(|world| world.get_mut("clubs"))
            .and_then(|clubs| clubs.as_array_mut())
        {
            for club in clubs {
                let Some(club) = club.as_object_mut() else {
                    continue;
                };
                let club_id = club.get("id").and_then(|id| id.as_u64());
                let Some(identity) = club
                    .get_mut("identity")
                    .and_then(|value| value.as_object_mut())
                else {
                    continue;
                };
                if club_id == Some(u64::from(user_club_id)) {
                    identity.insert(
                        "preset".to_string(),
                        serde_json::Value::String("relentless_attack".to_string()),
                    );
                    identity.insert(
                        "axes".to_string(),
                        serde_json::json!({
                            "possession": 60,
                            "pressing": 82,
                            "tempo": 86,
                            "attacking_risk": 92
                        }),
                    );
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy 9', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        let identity = loaded.game.club_identity(user_club_id);
        assert_eq!(identity.preset, sim_core::IdentityPreset::RelentlessAttack);
        assert_eq!(identity.axes.possession, 45);
        assert_eq!(
            identity.axes,
            sim_core::IdentityPreset::RelentlessAttack.axes()
        );
        let pulse = loaded
            .game
            .match_identity_pulses
            .values()
            .next()
            .and_then(|pair| {
                if pair.home.club_id == user_club_id {
                    Some(&pair.home)
                } else if pair.away.club_id == user_club_id {
                    Some(&pair.away)
                } else {
                    None
                }
            })
            .or_else(|| {
                loaded
                    .game
                    .match_identity_pulses
                    .values()
                    .next()
                    .map(|pair| &pair.home)
            })
            .expect("pulse");
        assert_eq!(pulse.verdict, sim_core::IdentityVerdict::Legacy);
        assert!(pulse.is_legacy());
        assert_ne!(pulse.verdict, sim_core::IdentityVerdict::ExecutedToPlan);
        assert!(pulse.verdict_detail.contains("Legacy"));

        let (verdict, possession): (String, i64) = database
            .connection()
            .query_row(
                "SELECT verdict, possession FROM match_identity_pulses
                 WHERE owner_kind = 'save' AND owner_id = 1 LIMIT 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("synced pulse row");
        assert_eq!(verdict, "legacy");
        assert!(possession >= 0);

        let synced_axes: (i64, i64) = database
            .connection()
            .query_row(
                "SELECT possession, pressing FROM club_identities
                 WHERE owner_kind = 'save' AND owner_id = 1 AND club_id = ?1",
                [i64::from(user_club_id)],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("synced identity row");
        assert_eq!(synced_axes, (45, 75));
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
    #[test]
    fn a_save_without_finance_or_cups_fields_loads_with_seeded_defaults() {
        let game = fresh_game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        object.remove("finance");
        object.remove("cups");
        if let Some(fixtures) = value
            .get_mut("world")
            .and_then(|world| world.get_mut("fixtures"))
            .and_then(|fixtures| fixtures.as_array_mut())
        {
            // Pre-cup saves contain only league fixtures; drop the new cup
            // fixtures and strip the added fixture metadata.
            fixtures
                .retain(|fixture| fixture.get("league_id").and_then(|id| id.as_u64()) != Some(0));
            for fixture in fixtures {
                if let Some(fixture) = fixture.as_object_mut() {
                    fixture.remove("competition");
                    fixture.remove("cup_id");
                    fixture.remove("stage");
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy finance', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert!(!loaded.game.cups.domestic.is_empty());
        assert!(loaded.game.cups.continental.is_some());
        assert!(!loaded.game.finance.ledgers.is_empty());
        assert!(!loaded.game.finance.sponsor_contracts.is_empty());
        loaded.game.validate().expect("seeded legacy game is valid");
        let ledgers: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_finance_ledgers
                 WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("ledger count");
        assert!(ledgers > 0);
        let cups: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM cup_competitions
                 WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("cup count");
        assert!(cups >= 4);
    }
    #[test]
    fn an_in_progress_twelve_club_continental_cup_survives_a_save_round_trip() {
        let mut game = fresh_game();
        if let Some(cup) = game.cups.continental.as_mut() {
            cup.entrants.truncate(12);
        }
        game.date = sim_core::GameDate::new(2025, 9, 20).expect("date");
        let mut database = Database::open_in_memory().expect("database");
        let saved = database.save_game("Legacy cup", &game).expect("save");
        let loaded = database.load_game(saved.id).expect("load");
        let cup = loaded
            .game
            .cups
            .continental
            .as_ref()
            .expect("continental cup");
        assert_eq!(cup.entrants.len(), 12);
        loaded.game.validate().expect("legacy cup save is valid");
    }

    #[test]
    fn legacy_save_without_club_memory_loads_with_seeded_records_and_rivalries() {
        let mut game = fresh_game();
        for _ in 0..20 {
            let report = game.advance_to_matchday().expect("advance");
            if report.stop == Some(sim_core::StopReason::UserMatch)
                && game.pending_user_fixture().is_some()
            {
                break;
            }
        }
        assert!(!game.player_stats.is_empty());
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "club_records",
            "player_club_totals",
            "last_matchday_preview_fixture",
        ] {
            object.remove(key);
        }
        if let Some(world) = value
            .get_mut("world")
            .and_then(|world| world.as_object_mut())
        {
            world.remove("rivalries");
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy memory', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert!(!loaded.game.world.rivalries.is_empty());
        assert_eq!(
            loaded.game.club_records.len(),
            loaded.game.world.clubs.len()
        );
        assert!(!loaded.game.player_club_totals.is_empty());
        loaded.game.validate().expect("seeded legacy game is valid");
        let rivalries: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_rivalries
                 WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("rivalry count");
        assert_eq!(rivalries as usize, loaded.game.world.rivalries.len());
        let records: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_records
                 WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("record count");
        assert_eq!(records as usize, loaded.game.world.clubs.len());
        let totals: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_player_totals
                 WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("player totals count");
        assert!(totals > 0);
    }

    #[test]
    fn legacy_save_without_personality_and_captains_backfills_on_load() {
        let game = fresh_game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "pair_starts",
            "mentor_assignments",
            "mentoring_progress",
            "mentoring_season_gains",
        ] {
            object.remove(key);
        }
        if let Some(world) = value
            .get_mut("world")
            .and_then(|world| world.as_object_mut())
        {
            if let Some(players) = world.get_mut("players").and_then(|v| v.as_array_mut()) {
                for player in players {
                    if let Some(player) = player.as_object_mut() {
                        player.remove("traits");
                    }
                }
            }
            if let Some(clubs) = world.get_mut("clubs").and_then(|v| v.as_array_mut()) {
                for club in clubs {
                    if let Some(club) = club.as_object_mut() {
                        club.remove("captain_id");
                        club.remove("vice_captain_id");
                    }
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy personality', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert!(loaded
            .game
            .world
            .players
            .iter()
            .any(|player| !player.traits.is_empty()));
        assert!(loaded
            .game
            .world
            .clubs
            .iter()
            .all(|club| club.captain_id.is_some() && club.vice_captain_id.is_some()));
        loaded.game.validate().expect("seeded legacy game is valid");
        let traits: Vec<_> = loaded
            .game
            .world
            .players
            .iter()
            .map(|player| (player.id, player.traits.clone()))
            .collect();
        let captains: Vec<_> = loaded
            .game
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.captain_id, club.vice_captain_id))
            .collect();
        let reloaded = database.load_game(1).expect("reload legacy save");
        let traits_again: Vec<_> = reloaded
            .game
            .world
            .players
            .iter()
            .map(|player| (player.id, player.traits.clone()))
            .collect();
        let captains_again: Vec<_> = reloaded
            .game
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.captain_id, club.vice_captain_id))
            .collect();
        assert_eq!(traits, traits_again);
        assert_eq!(captains, captains_again);
    }

    #[test]
    fn legacy_save_without_transfer_mechanics_fields_loads_with_defaults() {
        let game = fresh_game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "loans",
            "loan_list",
            "loan_offers",
            "next_loan_offer_id",
            "loan_option_prompted",
            "loan_option_declined",
            "pending_transfers",
        ] {
            object.remove(key);
        }
        if let Some(players) = value
            .get_mut("world")
            .and_then(|world| world.get_mut("players"))
            .and_then(|players| players.as_array_mut())
        {
            for player in players {
                if let Some(player) = player.as_object_mut() {
                    player.remove("release_clause");
                    player.remove("sell_on_clause");
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy transfer', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert!(loaded.game.loans.is_empty());
        assert!(loaded.game.loan_offers.is_empty());
        assert!(loaded.game.pending_transfers.is_empty());
        assert!(loaded
            .game
            .world
            .players
            .iter()
            .all(|player| player.release_clause.is_none() && player.sell_on_clause.is_none()));
        loaded.game.validate().expect("legacy game valid");
        let mirrored: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM loan_agreements WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("loan mirror count");
        assert_eq!(mirrored, 0);
    }

    #[test]
    fn legacy_save_without_living_world_fields_backfills_managers_and_mirrors_rows() {
        let game = fresh_game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "ai_managers",
            "manager_h2h",
            "manager_sacking_log",
            "world_event_history",
            "season_wrapped_summaries",
            "manager_reputation",
            "manager_midseason_reviewed_season",
            "world_event_midseason_season",
            "world_event_offseason_season",
            "board_expectation_boost",
            "fire_sale_listings",
            "season_record_breaks",
        ] {
            object.remove(key);
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let mut database = Database::open_in_memory().expect("database");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy living', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let loaded = database.load_game(1).expect("legacy save loads");
        assert!(!loaded.game.ai_managers.is_empty());
        assert!((12..=18).contains(&loaded.game.free_agent_managers().len()));
        assert!(loaded.game.world_event_history.is_empty());
        assert!(loaded.game.season_wrapped_summaries.is_empty());
        loaded.game.validate().expect("legacy game valid");
        let managers: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM ai_managers WHERE owner_kind = 'save' AND owner_id = 1",
                [],
                |row| row.get(0),
            )
            .expect("manager mirror count");
        assert_eq!(managers as usize, loaded.game.ai_managers.len());

        let saved = database
            .save_game("Living round trip", &loaded.game)
            .expect("save");
        let reloaded = database.load_game(saved.id).expect("reload");
        assert_eq!(reloaded.game.ai_managers, loaded.game.ai_managers);
        assert!(database.delete_save(saved.id).expect("delete"));
        let remaining: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM ai_managers WHERE owner_kind = 'save' AND owner_id = ?1",
                [saved.id],
                |row| row.get(0),
            )
            .expect("remaining manager rows");
        assert_eq!(remaining, 0);
    }

    #[test]
    fn storyline_mirrors_iconic_numbers_former_players_and_job_offers() {
        let mut game = fresh_game();
        let user_club = game.user_club_id;
        let other_club = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != user_club)
            .map(|club| club.id)
            .expect("other club");
        let player = game
            .world
            .players_of_club(user_club)
            .next()
            .cloned()
            .expect("user player");
        if let Some(club) = game
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == user_club)
        {
            club.iconic_numbers.push(sim_core::IconicNumberRecord {
                number: 9,
                legend_name: "Old Legend".to_string(),
                legend_player_id: player.id.saturating_add(10_000),
                retired_season: 2024,
                holder_player_id: Some(player.id),
            });
        }
        game.former_club_players.push(sim_core::FormerClubPlayer {
            player_id: player.id,
            player_name: player.name.clone(),
            club_id: user_club,
            position: player.position,
            departed_season: 2025,
            apps: 120,
            goals: 45,
            assists: 12,
            clean_sheets: 0,
            avg_rating: 7.1,
            transfer_fee: 0,
            retired: false,
        });
        game.job_offers.push(sim_core::JobOffer {
            id: 1,
            club_id: other_club,
            offered_on: game.date,
            expires_on: game.date.add_days(14),
            window: sim_core::JobOfferWindow::January,
            storyline_hook: sim_core::StorylineHook::FallenGiantRebuild,
            narrative:
                "Relegated giant rebuilding on a tight budget — return to Tier 1 in 1 season"
                    .to_string(),
            former_club_id: None,
        });
        game.next_job_offer_id = 2;
        game.validate().expect("storyline state valid");
        let mut database = Database::open_in_memory().expect("database");
        let saved = database.save_game("Storyline", &game).expect("save");
        for table in ["iconic_numbers", "former_club_players", "job_offers"] {
            let count: i64 = database
                .connection()
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"
                    ),
                    [saved.id],
                    |row| row.get(0),
                )
                .expect("mirror count");
            assert_eq!(count, 1, "{table} mirrored");
        }
        let loaded = database.load_game(saved.id).expect("load");
        assert_eq!(loaded.game.former_club_players, game.former_club_players);
        assert_eq!(loaded.game.job_offers, game.job_offers);
        assert_eq!(
            loaded.game.world.club(user_club).unwrap().iconic_numbers,
            game.world.club(user_club).unwrap().iconic_numbers
        );
        assert!(database.delete_save(saved.id).expect("delete"));
        for table in ["iconic_numbers", "former_club_players", "job_offers"] {
            let count: i64 = database
                .connection()
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"
                    ),
                    [saved.id],
                    |row| row.get(0),
                )
                .expect("remaining count");
            assert_eq!(count, 0, "{table} cleaned up");
        }
    }

    #[test]
    fn tactical_meta_and_directives_round_trip_mirror_and_legacy_defaults() {
        use sim_core::{
            FederationDirective, FederationDirectiveKind, IdentityPreset, LeagueMetaSnapshot,
            LeagueTacticalShift, TacticalShiftKind,
        };
        let mut game = fresh_game();
        let mut database = Database::open_in_memory().expect("database");

        // A legacy payload missing the new fields loads with neutral defaults.
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "league_meta_history",
            "league_tactical_shifts",
            "active_directive",
            "directive_history",
        ] {
            object.remove(key);
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        database
            .connection()
            .execute(
                "INSERT INTO game_saves (
                     name, manager_name, club_id, club_name, season_label, game_date,
                     format_version, is_auto, editor_enabled, state_json
                 ) VALUES ('Legacy meta', 'Old Manager', 1, 'Old Club', '2025/26',
                           '2025-07-01', 1, 0, 1, ?1)",
                [&legacy_json],
            )
            .expect("insert legacy save");
        let legacy = database.load_game(1).expect("legacy save loads");
        assert!(legacy.game.league_meta_history.is_empty());
        assert!(legacy.game.league_tactical_shifts.is_empty());
        assert!(legacy.game.active_directive.is_none());
        assert!(legacy.game.directive_history.is_empty());
        legacy.game.validate().expect("legacy game valid");
        for table in [
            "league_meta_history",
            "league_tactical_shifts",
            "federation_directives",
        ] {
            let count: i64 = database
                .connection()
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM {table} WHERE owner_kind = 'save' AND owner_id = 1"
                    ),
                    [],
                    |row| row.get(0),
                )
                .expect("mirror count");
            assert_eq!(count, 0, "{table} should be empty for legacy save");
        }

        // Populated state round-trips through JSON and mirrors its audit rows.
        let league_id = game.user_league_id();
        let club_id = game
            .world
            .clubs_in_league(league_id)
            .map(|club| club.id)
            .next()
            .expect("club");
        let mut preset_counts = std::collections::BTreeMap::new();
        preset_counts.insert(IdentityPreset::PragmaticGrind, 20);
        game.league_meta_history.push(LeagueMetaSnapshot {
            season: 2025,
            league_id,
            champion_club_id: club_id,
            champion_preset: IdentityPreset::PragmaticGrind,
            preset_counts,
        });
        game.league_tactical_shifts.push(LeagueTacticalShift {
            season: 2026,
            league_id,
            club_id,
            from_preset: IdentityPreset::PragmaticGrind,
            to_preset: IdentityPreset::VerticalGegenpress,
            dominant_preset: IdentityPreset::PragmaticGrind,
            kind: TacticalShiftKind::Copycat,
        });
        let directive =
            FederationDirective::new(FederationDirectiveKind::StrictTacklingDirective, 2026);
        game.directive_history.push(directive.clone());
        game.active_directive = Some(directive);

        let saved = database
            .save_game("Tactical meta", &game)
            .expect("save game");
        let loaded = database.load_game(saved.id).expect("load game");
        assert_eq!(loaded.game.league_meta_history, game.league_meta_history);
        assert_eq!(
            loaded.game.league_tactical_shifts,
            game.league_tactical_shifts
        );
        assert_eq!(loaded.game.active_directive, game.active_directive);
        assert_eq!(loaded.game.directive_history, game.directive_history);
        loaded.game.validate().expect("loaded game valid");
        for (table, expected) in [
            ("league_meta_history", 1i64),
            ("league_tactical_shifts", 1i64),
            ("federation_directives", 1i64),
        ] {
            let count: i64 = database
                .connection()
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"
                    ),
                    [saved.id],
                    |row| row.get(0),
                )
                .expect("mirror count");
            assert_eq!(count, expected, "{table}");
        }
        assert!(database.delete_save(saved.id).expect("delete save"));
        for table in [
            "league_meta_history",
            "league_tactical_shifts",
            "federation_directives",
        ] {
            let count: i64 = database
                .connection()
                .query_row(
                    &format!(
                        "SELECT COUNT(*) FROM {table} WHERE owner_kind = 'save' AND owner_id = ?1"
                    ),
                    [saved.id],
                    |row| row.get(0),
                )
                .expect("mirror count after delete");
            assert_eq!(count, 0, "{table} should be cleaned on delete");
        }
    }
}
