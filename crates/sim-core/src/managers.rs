//! Named AI managers, head-to-head records, and realistic manager movement.
//!
//! Managers are lightweight career data attached to the `Game`, not to the
//! immutable `World` pack. Every AI club gets one culturally local manager on
//! world creation and on legacy-save backfill. Sackings are deliberately rare
//! and deterministic: a 180-day honeymoon protects new appointments, mid-season
//! reviews only punish severe collapses, and season rollovers only act on clear
//! board failures.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::career::DayReport;
use crate::identity::{
    default_formation_for_club, seed_ai_identity, ClubIdentity, IdentityPreset, TacticalAxes,
};
use crate::inbox::{InboxEntity, InboxKind};
use crate::match_engine::Formation;
use crate::personality::deterministic_roll;
use crate::rng::SplitMix64;
use crate::stats::LeagueTable;
use crate::{ClubId, Game, GameDate, LeagueId};

pub type AiManagerId = u32;

/// Free-agent manager pool seeded alongside the AI clubs.
pub const AI_MANAGER_FREE_AGENT_POOL: usize = 14;
/// A newly hired manager cannot be sacked for this many days unless the club
/// suffers a catastrophic collapse.
pub const MANAGER_HONEYMOON_DAYS: u32 = 180;

/// One head-to-head result from the user manager's point of view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeadToHeadResult {
    Win,
    Draw,
    Loss,
}

impl HeadToHeadResult {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Win => "W",
            Self::Draw => "D",
            Self::Loss => "L",
        }
    }
}

/// User-vs-manager record across all competitions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct HeadToHeadRecord {
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    /// Most recent three results, oldest first.
    #[serde(default)]
    pub last_results: Vec<HeadToHeadResult>,
}

impl HeadToHeadRecord {
    pub fn record(&mut self, result: HeadToHeadResult, goals_for: u8, goals_against: u8) {
        match result {
            HeadToHeadResult::Win => self.wins = self.wins.saturating_add(1),
            HeadToHeadResult::Draw => self.draws = self.draws.saturating_add(1),
            HeadToHeadResult::Loss => self.losses = self.losses.saturating_add(1),
        }
        self.goals_for = self.goals_for.saturating_add(u32::from(goals_for));
        self.goals_against = self.goals_against.saturating_add(u32::from(goals_against));
        self.last_results.push(result);
        while self.last_results.len() > 3 {
            self.last_results.remove(0);
        }
    }

    pub fn total_matches(&self) -> u32 {
        self.wins
            .saturating_add(self.draws)
            .saturating_add(self.losses)
    }

    pub fn summary_label(&self) -> String {
        format!("{}W {}D {}L", self.wins, self.draws, self.losses)
    }
}

/// A named AI manager in the living world.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiManager {
    pub id: AiManagerId,
    pub name: String,
    pub nationality: String,
    pub age: u8,
    pub reputation: u8,
    pub preferred_identity: IdentityPreset,
    pub preferred_formation: Formation,
    pub club_id: Option<ClubId>,
    pub hired_date: GameDate,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub trophies: u32,
    /// Retired player lineage when this manager came from a playing career.
    #[serde(default)]
    pub former_player_id: Option<crate::PlayerId>,
    /// The club where the manager retired or built the bulk of his career.
    #[serde(default)]
    pub mentor_club_id: Option<ClubId>,
    /// True when the former player appeared for the user's club.
    #[serde(default)]
    pub former_player_of_user: bool,
    /// Appearances the former player made under the user's management.
    #[serde(default)]
    pub career_apps_for_user: u16,
}

/// Lightweight audit trail used by the soak report and tests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagerSackingRecord {
    pub season: u16,
    pub date: GameDate,
    pub club_id: ClubId,
    pub league_id: LeagueId,
    pub manager_id: AiManagerId,
    pub manager_name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ManagerWindow {
    Midseason,
    Rollover,
}

/// Deterministically seed one manager per AI club plus a small free-agent pool.
/// Idempotent: existing managers and already-filled clubs are left untouched.
pub(crate) fn ensure_ai_managers(game: &mut Game) {
    let world = &game.world;
    let opening_day = GameDate::new(world.season_start_year.max(1), 7, 1)
        .expect("the opening day is always valid");
    let user_club_id = game.user_club_id;
    let mut filled_clubs: HashSet<ClubId> = game
        .ai_managers
        .iter()
        .filter_map(|manager| manager.club_id)
        .collect();
    let mut next_id = game
        .ai_managers
        .iter()
        .map(|manager| manager.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut used_names: HashSet<String> = game
        .ai_managers
        .iter()
        .map(|manager| manager.name.clone())
        .collect();
    let mut name_rng = SplitMix64::new(world.seed ^ 0x4149_4D47_524E_474D);
    let mut attr_rng = SplitMix64::new(world.seed ^ 0x4149_4D47_4154_5452);

    let mut additions = Vec::new();
    let mut clubs: Vec<&crate::Club> = world
        .clubs
        .iter()
        .filter(|club| club.id != user_club_id)
        .collect();
    clubs.sort_by_key(|club| club.id);

    for club in clubs {
        if filled_clubs.contains(&club.id) {
            continue;
        }
        let nation_name = world
            .nation(club.nation_id)
            .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone());
        let identity = club.identity.clone().unwrap_or_else(|| {
            let code = world
                .nation(club.nation_id)
                .map_or("", |nation| nation.code.as_str());
            seed_ai_identity(
                club.id,
                club.reputation,
                code,
                default_formation_for_club(club.id),
            )
        });
        let name = crate::generator::localized_person_name(
            world,
            club.nation_id,
            &mut used_names,
            &mut name_rng,
        );
        let reputation =
            (i16::from(club.reputation) + attr_rng.range_i32(-1, 1) as i16).clamp(3, 20) as u8;
        additions.push(AiManager {
            id: next_id,
            name,
            nationality: nation_name,
            age: attr_rng.range_u8(36, 62),
            reputation,
            preferred_identity: identity.preset,
            preferred_formation: default_formation_for_club(club.id),
            club_id: Some(club.id),
            hired_date: opening_day,
            wins: 0,
            draws: 0,
            losses: 0,
            trophies: 0,
            former_player_id: None,
            mentor_club_id: None,
            former_player_of_user: false,
            career_apps_for_user: 0,
        });
        next_id = next_id.saturating_add(1);
        filled_clubs.insert(club.id);
    }

    let existing_free_agents = game
        .ai_managers
        .iter()
        .filter(|manager| manager.club_id.is_none())
        .count()
        + additions
            .iter()
            .filter(|manager| manager.club_id.is_none())
            .count();
    if existing_free_agents < AI_MANAGER_FREE_AGENT_POOL && !world.nations.is_empty() {
        let missing = AI_MANAGER_FREE_AGENT_POOL.saturating_sub(existing_free_agents);
        for index in 0..missing {
            let nation = &world.nations[(existing_free_agents + index) % world.nations.len()];
            let name = crate::generator::localized_person_name(
                world,
                nation.id,
                &mut used_names,
                &mut name_rng,
            );
            let preset =
                IdentityPreset::ALL[attr_rng.range_usize(0, IdentityPreset::ALL.len() - 1)];
            let formation = Formation::ALL[attr_rng.range_usize(0, Formation::ALL.len() - 1)];
            additions.push(AiManager {
                id: next_id,
                name,
                nationality: nation.name.clone(),
                age: attr_rng.range_u8(34, 59),
                reputation: attr_rng.range_u8(6, 15),
                preferred_identity: preset,
                preferred_formation: formation,
                club_id: None,
                hired_date: opening_day,
                wins: 0,
                draws: 0,
                losses: 0,
                trophies: 0,
                former_player_id: None,
                mentor_club_id: None,
                former_player_of_user: false,
                career_apps_for_user: 0,
            });
            next_id = next_id.saturating_add(1);
        }
    }

    if !additions.is_empty() {
        game.ai_managers.extend(additions);
        game.ai_managers.sort_by_key(|manager| manager.id);
    }
}

/// Deterministic board expectation for every club in a final/current table.
/// Expectations rank resources by wage budget and reputation, matching the
/// existing Manager of the Season model, then apply any tycoon expectation
/// boost.
pub(crate) fn board_expectations_for_table(
    game: &Game,
    table: &LeagueTable,
) -> BTreeMap<ClubId, u16> {
    let mut ranked: Vec<(ClubId, u32, u8)> = table
        .rows
        .iter()
        .map(|row| {
            let club = game.world.club(row.club_id);
            (
                row.club_id,
                club.map_or(0, |club| club.wage_budget),
                club.map_or(0, |club| club.reputation),
            )
        })
        .collect();
    ranked.sort_by_key(|(club_id, budget, reputation)| {
        (Reverse(*budget), Reverse(*reputation), *club_id)
    });
    ranked
        .into_iter()
        .enumerate()
        .map(|(index, (club_id, _, _))| {
            let base = index as u16 + 1;
            let boost = game
                .board_expectation_boost
                .get(&club_id)
                .copied()
                .unwrap_or(0);
            let mut expected = base.saturating_sub(u16::from(boost)).max(1);
            if let Some(cap) = game
                .world
                .club(club_id)
                .and_then(crate::charter::board_expectation_cap)
            {
                expected = expected.min(cap);
            }
            (club_id, expected)
        })
        .collect()
}

impl Game {
    pub fn ensure_ai_managers(&mut self) {
        ensure_ai_managers(self);
    }

    pub fn ai_managers(&self) -> &[AiManager] {
        &self.ai_managers
    }

    pub fn ai_manager(&self, manager_id: AiManagerId) -> Option<&AiManager> {
        self.ai_managers
            .iter()
            .find(|manager| manager.id == manager_id)
    }

    pub fn ai_manager_for_club(&self, club_id: ClubId) -> Option<&AiManager> {
        self.ai_managers
            .iter()
            .find(|manager| manager.club_id == Some(club_id))
    }

    pub fn head_to_head_vs_manager(&self, manager_id: AiManagerId) -> Option<&HeadToHeadRecord> {
        self.manager_h2h.get(&manager_id)
    }

    pub fn free_agent_managers(&self) -> Vec<&AiManager> {
        self.ai_managers
            .iter()
            .filter(|manager| manager.club_id.is_none())
            .collect()
    }

    /// Pre-season/current board expectation for one club (1 = title favourite).
    pub fn board_expectation_for_club(&self, club_id: ClubId) -> u16 {
        let Some(club) = self.world.club(club_id) else {
            return 1;
        };
        if let Some(table) = self.tables.get(&club.league_id) {
            if let Some(expected) = board_expectations_for_table(self, table).get(&club_id) {
                return *expected;
            }
        }
        let mut ranked: Vec<(ClubId, u32, u8)> = self
            .world
            .clubs_in_league(club.league_id)
            .map(|club| (club.id, club.wage_budget, club.reputation))
            .collect();
        ranked
            .sort_by_key(|(id, budget, reputation)| (Reverse(*budget), Reverse(*reputation), *id));
        let position = ranked
            .iter()
            .position(|(id, _, _)| *id == club_id)
            .map_or(1, |index| index as u16 + 1);
        let boost = self
            .board_expectation_boost
            .get(&club_id)
            .copied()
            .unwrap_or(0);
        let mut expected = position.saturating_sub(u16::from(boost)).max(1);
        if let Some(cap) = crate::charter::board_expectation_cap(club) {
            expected = expected.min(cap);
        }
        expected
    }

    pub fn board_expectations_for_league(&self, league_id: LeagueId) -> BTreeMap<ClubId, u16> {
        if let Some(table) = self.tables.get(&league_id) {
            return board_expectations_for_table(self, table);
        }
        let mut ranked: Vec<(ClubId, u32, u8)> = self
            .world
            .clubs_in_league(league_id)
            .map(|club| (club.id, club.wage_budget, club.reputation))
            .collect();
        ranked
            .sort_by_key(|(id, budget, reputation)| (Reverse(*budget), Reverse(*reputation), *id));
        ranked
            .into_iter()
            .enumerate()
            .map(|(index, (club_id, _, _))| {
                let base = index as u16 + 1;
                let boost = self
                    .board_expectation_boost
                    .get(&club_id)
                    .copied()
                    .unwrap_or(0);
                let mut expected = base.saturating_sub(u16::from(boost)).max(1);
                if let Some(cap) = self
                    .world
                    .club(club_id)
                    .and_then(crate::charter::board_expectation_cap)
                {
                    expected = expected.min(cap);
                }
                (club_id, expected)
            })
            .collect()
    }
}

fn combined_result(goals_for: u8, goals_against: u8) -> HeadToHeadResult {
    match goals_for.cmp(&goals_against) {
        std::cmp::Ordering::Greater => HeadToHeadResult::Win,
        std::cmp::Ordering::Equal => HeadToHeadResult::Draw,
        std::cmp::Ordering::Less => HeadToHeadResult::Loss,
    }
}

impl Game {
    /// Update AI manager career records and user-vs-manager head-to-head data
    /// after one committed match. Pure bookkeeping: no match maths involved.
    pub(crate) fn record_ai_manager_match_result(
        &mut self,
        home_club_id: ClubId,
        away_club_id: ClubId,
        home_goals: u8,
        away_goals: u8,
    ) {
        let user_home = home_club_id == self.user_club_id;
        let user_away = away_club_id == self.user_club_id;
        if user_home || user_away {
            let (opponent_club_id, user_goals, opponent_goals, home_for_opponent) = if user_home {
                (away_club_id, home_goals, away_goals, false)
            } else {
                (home_club_id, away_goals, home_goals, true)
            };
            let Some(manager_id) = self
                .ai_managers
                .iter()
                .find(|manager| manager.club_id == Some(opponent_club_id))
                .map(|manager| manager.id)
            else {
                return;
            };
            if let Some(manager) = self
                .ai_managers
                .iter_mut()
                .find(|manager| manager.id == manager_id)
            {
                let (gf, ga) = if home_for_opponent {
                    (home_goals, away_goals)
                } else {
                    (away_goals, home_goals)
                };
                match gf.cmp(&ga) {
                    std::cmp::Ordering::Greater => manager.wins = manager.wins.saturating_add(1),
                    std::cmp::Ordering::Equal => manager.draws = manager.draws.saturating_add(1),
                    std::cmp::Ordering::Less => manager.losses = manager.losses.saturating_add(1),
                }
            }
            let record = self.manager_h2h.entry(manager_id).or_default();
            record.record(
                combined_result(user_goals, opponent_goals),
                user_goals,
                opponent_goals,
            );
        } else {
            for (club_id, gf, ga) in [
                (home_club_id, home_goals, away_goals),
                (away_club_id, away_goals, home_goals),
            ] {
                let Some(manager_id) = self
                    .ai_managers
                    .iter()
                    .find(|manager| manager.club_id == Some(club_id))
                    .map(|manager| manager.id)
                else {
                    continue;
                };
                if let Some(manager) = self
                    .ai_managers
                    .iter_mut()
                    .find(|manager| manager.id == manager_id)
                {
                    match gf.cmp(&ga) {
                        std::cmp::Ordering::Greater => {
                            manager.wins = manager.wins.saturating_add(1)
                        }
                        std::cmp::Ordering::Equal => {
                            manager.draws = manager.draws.saturating_add(1)
                        }
                        std::cmp::Ordering::Less => {
                            manager.losses = manager.losses.saturating_add(1)
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn award_ai_manager_trophies(&mut self) {
        let mut winner_clubs: Vec<ClubId> = Vec::new();
        for table in self.tables.values() {
            if let Some(row) = table.rows.iter().find(|row| row.position == 1) {
                winner_clubs.push(row.club_id);
            }
        }
        let season = self.season_start_year;
        for cup in self
            .cups
            .domestic
            .iter()
            .filter(|cup| cup.season_start_year == season)
        {
            if let Some(winner) = cup.winner {
                winner_clubs.push(winner);
            }
        }
        if let Some(winner) = self
            .cups
            .continental
            .as_ref()
            .filter(|cup| cup.season_start_year == season)
            .and_then(|cup| cup.winner)
        {
            winner_clubs.push(winner);
        }
        winner_clubs.sort_unstable();
        winner_clubs.dedup();
        for club_id in winner_clubs {
            if let Some(manager) = self
                .ai_managers
                .iter_mut()
                .find(|manager| manager.club_id == Some(club_id))
            {
                manager.trophies = manager.trophies.saturating_add(1);
            }
        }
    }

    fn update_ai_manager_reputations(&mut self, tables: &BTreeMap<LeagueId, LeagueTable>) {
        for table in tables.values() {
            let expected_map = board_expectations_for_table(self, table);
            for row in &table.rows {
                let Some(expected) = expected_map.get(&row.club_id).copied() else {
                    continue;
                };
                let overperformance = i32::from(expected) - i32::from(row.position);
                let delta = if overperformance >= 6 {
                    2
                } else if overperformance >= 2 {
                    1
                } else if overperformance <= -6 {
                    -2
                } else if overperformance <= -2 {
                    -1
                } else {
                    0
                };
                if delta == 0 {
                    continue;
                }
                if let Some(manager) = self
                    .ai_managers
                    .iter_mut()
                    .find(|manager| manager.club_id == Some(row.club_id))
                {
                    manager.reputation = (i32::from(manager.reputation) + delta).clamp(1, 20) as u8;
                }
            }
        }
    }

    fn manager_honeymoon_protected(&self, manager: &AiManager, catastrophic: bool) -> bool {
        if catastrophic {
            return false;
        }
        if self.date < manager.hired_date {
            return true;
        }
        manager.hired_date.days_until(self.date) < MANAGER_HONEYMOON_DAYS
    }

    fn manager_sacking_roll(&self, club_id: ClubId, salt: u64) -> u32 {
        deterministic_roll(
            self.seed,
            u64::from(self.season_start_year).wrapping_mul(101) ^ salt,
            u64::from(club_id).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        ) % 100
    }

    fn club_was_just_beaten_by_user(&self, club_id: ClubId) -> bool {
        let mut latest: Option<&crate::Fixture> = None;
        for fixture in &self.world.fixtures {
            if fixture.result.is_none() || fixture.date > self.date {
                continue;
            }
            if fixture.home_club_id != club_id && fixture.away_club_id != club_id {
                continue;
            }
            if latest.is_none_or(|current| (fixture.date, fixture.id) > (current.date, current.id))
            {
                latest = Some(fixture);
            }
        }
        let Some(fixture) = latest else {
            return false;
        };
        if fixture.date.days_until(self.date) > 14 {
            return false;
        }
        let opponent = if fixture.home_club_id == club_id {
            fixture.away_club_id
        } else {
            fixture.home_club_id
        };
        if opponent != self.user_club_id {
            return false;
        }
        let result = fixture.result.expect("played fixture has a result");
        let (club_goals, user_goals) = if fixture.home_club_id == club_id {
            (result.home_goals, result.away_goals)
        } else {
            (result.away_goals, result.home_goals)
        };
        club_goals < user_goals
    }

    fn should_announce_manager_change(&self, club_id: ClubId, manager_ids: &[AiManagerId]) -> bool {
        let Some(club) = self.world.club(club_id) else {
            return false;
        };
        if club.league_id == self.user_league_id() {
            return true;
        }
        if self.club_was_just_beaten_by_user(club_id) {
            return true;
        }
        manager_ids.iter().any(|manager_id| {
            self.manager_h2h
                .get(manager_id)
                .is_some_and(|record| record.total_matches() >= 4)
        })
    }

    pub(crate) fn run_midseason_manager_sackings(&mut self, report: &mut DayReport) -> usize {
        let tables: Vec<(LeagueId, LeagueTable)> = self
            .tables
            .iter()
            .map(|(league_id, table)| (*league_id, table.clone()))
            .collect();
        let mut total = 0usize;
        for (league_id, table) in tables {
            let team_count = table.rows.len() as u16;
            if team_count == 0 {
                continue;
            }
            let expected_map = board_expectations_for_table(self, &table);
            let mut candidates: Vec<(u16, u16, ClubId, AiManagerId, bool)> = Vec::new();
            for row in &table.rows {
                if row.club_id == self.user_club_id {
                    continue;
                }
                let Some(manager) = self.ai_manager_for_club(row.club_id).cloned() else {
                    continue;
                };
                let expected = expected_map
                    .get(&row.club_id)
                    .copied()
                    .unwrap_or(row.position);
                let places_below = row.position.saturating_sub(expected);
                if places_below < 6 {
                    continue;
                }
                let bottom_five = row.position >= team_count.saturating_sub(4);
                let expected_top_three = expected <= 3;
                let bottom_half = row.position > team_count / 2;
                let severe = (bottom_five) || (expected_top_three && bottom_half);
                if !severe {
                    continue;
                }
                let catastrophic = (expected_top_three
                    && row.position >= team_count.saturating_sub(2))
                    || (row.position >= team_count.saturating_sub(1) && places_below >= 10);
                if self.manager_honeymoon_protected(&manager, catastrophic) {
                    continue;
                }
                let roll = self.manager_sacking_roll(row.club_id, 11);
                let threshold = if catastrophic { 100 } else { 65 };
                if roll >= threshold {
                    continue;
                }
                candidates.push((
                    places_below,
                    row.position,
                    row.club_id,
                    manager.id,
                    catastrophic,
                ));
            }
            candidates.sort_by(|first, second| {
                second
                    .0
                    .cmp(&first.0)
                    .then_with(|| second.1.cmp(&first.1))
                    .then_with(|| first.2.cmp(&second.2))
            });
            let mut sacked_this_league = 0usize;
            for (_, _, club_id, manager_id, _) in candidates {
                if sacked_this_league >= 2 {
                    break;
                }
                let _ = league_id;
                if self.ai_manager_for_club(club_id).map(|manager| manager.id) != Some(manager_id) {
                    continue;
                }
                if self.sack_and_replace_manager(club_id, ManagerWindow::Midseason, report) {
                    total += 1;
                    sacked_this_league += 1;
                }
            }
        }
        total
    }

    pub(crate) fn run_rollover_manager_sackings(
        &mut self,
        old_tables: &BTreeMap<LeagueId, LeagueTable>,
        relegated: &HashSet<ClubId>,
        report: &mut DayReport,
    ) -> usize {
        let mut total = 0usize;
        let mut touched: HashSet<ClubId> = HashSet::new();
        for (league_id, table) in old_tables {
            let team_count = table.rows.len() as u16;
            if team_count == 0 {
                continue;
            }
            let relegation_spots = self
                .world
                .league(*league_id)
                .map_or(0, |league| u16::from(league.relegation_spots));
            let safe_cutoff = team_count.saturating_sub(relegation_spots);
            let expected_map = board_expectations_for_table(self, table);
            let mut candidates: Vec<(u16, u16, ClubId, AiManagerId, bool)> = Vec::new();
            for row in &table.rows {
                if row.club_id == self.user_club_id || touched.contains(&row.club_id) {
                    continue;
                }
                let Some(manager) = self.ai_manager_for_club(row.club_id).cloned() else {
                    continue;
                };
                let expected = expected_map
                    .get(&row.club_id)
                    .copied()
                    .unwrap_or(row.position);
                let places_below = row.position.saturating_sub(expected);
                let is_relegated = relegated.contains(&row.club_id);
                let relegated_when_expected_safe =
                    is_relegated && relegation_spots > 0 && expected <= safe_cutoff;
                let clear_failure = relegated_when_expected_safe || places_below >= 6;
                if !clear_failure {
                    continue;
                }
                let catastrophic = (is_relegated && places_below >= 8)
                    || (row.position >= team_count.saturating_sub(1) && places_below >= 10);
                if self.manager_honeymoon_protected(&manager, catastrophic) {
                    continue;
                }
                let roll = self.manager_sacking_roll(row.club_id, 29);
                let threshold = if catastrophic { 100 } else { 60 };
                if roll >= threshold {
                    continue;
                }
                candidates.push((
                    places_below,
                    row.position,
                    row.club_id,
                    manager.id,
                    catastrophic,
                ));
            }
            candidates.sort_by(|first, second| {
                second
                    .0
                    .cmp(&first.0)
                    .then_with(|| second.1.cmp(&first.1))
                    .then_with(|| first.2.cmp(&second.2))
            });
            let mut sacked_this_league = 0usize;
            for (_, _, club_id, manager_id, _) in candidates {
                if sacked_this_league >= 2 {
                    break;
                }
                if self.ai_manager_for_club(club_id).map(|manager| manager.id) != Some(manager_id) {
                    continue;
                }
                if self.sack_and_replace_manager(club_id, ManagerWindow::Rollover, report) {
                    total += 1;
                    sacked_this_league += 1;
                    touched.insert(club_id);
                }
            }
        }
        total
    }

    fn hire_free_agent_manager(
        &mut self,
        club_id: ClubId,
        rng: &mut SplitMix64,
    ) -> Option<AiManagerId> {
        let club = self.world.club(club_id)?.clone();
        let club_identity = self.club_identity(club_id);
        let mut candidates: Vec<(i32, AiManagerId)> = self
            .ai_managers
            .iter()
            .filter(|manager| manager.club_id.is_none())
            .map(|manager| {
                let reputation_gap =
                    (i32::from(manager.reputation) - i32::from(club.reputation)).abs();
                let mut score = 40 - reputation_gap;
                if manager.preferred_identity == club_identity.preset {
                    score += 6;
                }
                if manager.preferred_formation == default_formation_for_club(club.id) {
                    score += 2;
                }
                (score, manager.id)
            })
            .collect();
        candidates
            .sort_by(|first, second| second.0.cmp(&first.0).then_with(|| first.1.cmp(&second.1)));
        if candidates.is_empty() {
            return None;
        }
        let pool_size = candidates.len().min(4);
        let chosen = candidates[rng.range_usize(0, pool_size - 1)].1;
        let manager = self
            .ai_managers
            .iter_mut()
            .find(|manager| manager.id == chosen)?;
        manager.club_id = Some(club_id);
        manager.hired_date = self.date;
        Some(chosen)
    }

    /// Convert a club's current assistant manager into its permanent AI boss.
    /// Returns `None` when the role is vacant.
    pub(crate) fn promote_assistant_to_ai_manager(
        &mut self,
        club_id: ClubId,
    ) -> Option<AiManagerId> {
        let club = self.world.club(club_id)?.clone();
        let identity = self.club_identity(club_id);
        let assistant_index = self.world.staff.iter().position(|member| {
            member.club_id == Some(club_id)
                && member.role == crate::operations::StaffRole::AssistantManager
        })?;
        let assistant = self.world.staff.remove(assistant_index);
        let nationality = self
            .world
            .nation(assistant.nationality_id)
            .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone());
        let reputation =
            (i16::from(assistant.rating) + i16::from(club.reputation) / 2 - 4).clamp(3, 18) as u8;
        let id = self
            .ai_managers
            .iter()
            .map(|manager| manager.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        self.ai_managers.push(AiManager {
            id,
            name: assistant.name,
            nationality,
            age: assistant.age,
            reputation,
            preferred_identity: identity.preset,
            preferred_formation: default_formation_for_club(club_id),
            club_id: Some(club_id),
            hired_date: self.date,
            wins: 0,
            draws: 0,
            losses: 0,
            trophies: 0,
            former_player_id: assistant.former_player_id,
            mentor_club_id: Some(club_id),
            former_player_of_user: assistant.former_player_of_user,
            career_apps_for_user: assistant.career_apps_for_user,
        });
        self.ai_managers.sort_by_key(|manager| manager.id);
        Some(id)
    }

    /// Fill a vacant AI dugout. Prefer the club's assistant when the user left
    /// a successful project; otherwise hire from the free-agent pool.
    pub(crate) fn fill_vacant_manager(
        &mut self,
        club_id: ClubId,
        prefer_assistant: bool,
    ) -> Option<AiManagerId> {
        if prefer_assistant {
            if let Some(id) = self.promote_assistant_to_ai_manager(club_id) {
                return Some(id);
            }
        }
        let mut rng = SplitMix64::new(
            self.seed
                ^ u64::from(club_id).wrapping_mul(0xC6A1_5EED_77A1_3B4D)
                ^ u64::from(self.season_start_year).wrapping_mul(0x94D0_49BB)
                ^ u64::from(self.date.year()),
        );
        self.hire_free_agent_manager(club_id, &mut rng)
    }

    fn announce_former_player_appointment(
        &mut self,
        club_id: ClubId,
        manager_id: AiManagerId,
        report: &mut DayReport,
    ) {
        let Some(manager) = self.ai_manager(manager_id).cloned() else {
            return;
        };
        if !manager.former_player_of_user || manager.club_id != Some(club_id) {
            return;
        }
        let Some(club) = self.world.club(club_id).cloned() else {
            return;
        };
        let first = format!(
            "Former player under you, {}, has been appointed manager of {}.",
            manager.name, club.name
        );
        let second = format!(
            "He made {} appearances under your management.",
            manager.career_apps_for_user
        );
        self.push_inbox(
            report,
            InboxKind::ManagerNews,
            format!("Protege appointment — {}", club.name),
            vec![first, second],
            vec![InboxEntity::club(club_id, club.name)],
        );
    }

    fn pick_poach_target(&self, club_id: ClubId) -> Option<(ClubId, AiManagerId)> {
        let club = self.world.club(club_id)?;
        let club_tier = self
            .world
            .league(club.league_id)
            .map_or(2, |league| league.tier);
        if club_tier != 1 {
            return None;
        }
        let mut candidates: Vec<(u16, ClubId, AiManagerId)> = Vec::new();
        for manager in &self.ai_managers {
            let Some(other_club_id) = manager.club_id else {
                continue;
            };
            if other_club_id == club_id || other_club_id == self.user_club_id {
                continue;
            }
            let Some(other_club) = self.world.club(other_club_id) else {
                continue;
            };
            let other_tier = self
                .world
                .league(other_club.league_id)
                .map_or(2, |league| league.tier);
            if other_tier <= club_tier {
                continue;
            }
            let Some((_, table)) = self
                .tables
                .iter()
                .find(|(_, table)| table.rows.iter().any(|row| row.club_id == other_club_id))
            else {
                continue;
            };
            let Some(row) = table.row(other_club_id) else {
                continue;
            };
            let expected_map = board_expectations_for_table(self, table);
            let expected = expected_map
                .get(&other_club_id)
                .copied()
                .unwrap_or(row.position);
            let overperformance = expected.saturating_sub(row.position);
            if overperformance >= 4 {
                candidates.push((overperformance, other_club_id, manager.id));
            }
        }
        candidates.sort_by(|first, second| {
            second
                .0
                .cmp(&first.0)
                .then_with(|| first.1.cmp(&second.1))
                .then_with(|| first.2.cmp(&second.2))
        });
        if candidates.is_empty() {
            return None;
        }
        let mut rng = SplitMix64::new(
            self.seed
                ^ u64::from(club_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ u64::from(self.season_start_year).wrapping_mul(0xD6E8_FEB8),
        );
        if !rng.chance(40) {
            return None;
        }
        let pool_size = candidates.len().min(3);
        let picked = candidates[rng.range_usize(0, pool_size - 1)];
        Some((picked.1, picked.2))
    }

    fn shift_club_identity_toward(
        &mut self,
        club_id: ClubId,
        preferred: IdentityPreset,
        fraction: f32,
    ) {
        if preferred == IdentityPreset::Custom {
            return;
        }
        let current = self.club_identity(club_id);
        let mut resolved = preferred;
        if preferred != current.preset && preferred != IdentityPreset::Custom {
            if let Some(league_id) = self.world.club(club_id).map(|club| club.league_id) {
                let total = self
                    .world
                    .clubs
                    .iter()
                    .filter(|club| club.league_id == league_id)
                    .count() as u32;
                let ceiling =
                    ((total * crate::tactical_contagion::PRESET_DIVERSITY_CEILING_PERCENT) / 100)
                        .max(1);
                let target_count = self
                    .world
                    .clubs
                    .iter()
                    .filter(|club| {
                        club.league_id == league_id
                            && self.club_identity(club.id).preset == preferred
                    })
                    .count() as u32;
                if target_count >= ceiling {
                    resolved = current.preset;
                }
            }
        }
        let target = resolved.axes();
        let blend = |old: u8, new: u8| -> u8 {
            ((f32::from(old) * (1.0 - fraction) + f32::from(new) * fraction).round() as u8)
                .clamp(0, 100)
        };
        let axes = TacticalAxes::new(
            blend(current.axes.possession, target.possession),
            blend(current.axes.pressing, target.pressing),
            blend(current.axes.tempo, target.tempo),
            blend(current.axes.attacking_risk, target.attacking_risk),
        );
        let identity = ClubIdentity::new(resolved, axes, current.squad_ethos);
        if let Some(club) = self.world.clubs.iter_mut().find(|club| club.id == club_id) {
            club.identity = Some(identity);
        }
    }

    pub(crate) fn gradually_shift_ai_identities(&mut self) {
        let moves: Vec<(ClubId, IdentityPreset)> = self
            .ai_managers
            .iter()
            .filter_map(|manager| {
                let club_id = manager.club_id?;
                (manager.preferred_identity != IdentityPreset::Custom)
                    .then_some((club_id, manager.preferred_identity))
            })
            .collect();
        for (club_id, preferred) in moves {
            self.shift_club_identity_toward(club_id, preferred, 0.25);
        }
    }

    fn sack_and_replace_manager(
        &mut self,
        club_id: ClubId,
        window: ManagerWindow,
        report: &mut DayReport,
    ) -> bool {
        let Some(old_index) = self
            .ai_managers
            .iter()
            .position(|manager| manager.club_id == Some(club_id))
        else {
            return false;
        };
        let old_manager = self.ai_managers[old_index].clone();
        let Some(club) = self.world.club(club_id).cloned() else {
            return false;
        };
        let league_id = club.league_id;
        self.manager_sacking_log.push(ManagerSackingRecord {
            season: self.season_start_year,
            date: self.date,
            club_id,
            league_id,
            manager_id: old_manager.id,
            manager_name: old_manager.name.clone(),
        });
        self.ai_managers[old_index].club_id = None;

        let mut poached_old_club: Option<(ClubId, AiManagerId)> = None;
        let mut new_manager_id = None;
        if matches!(window, ManagerWindow::Rollover) {
            if let Some((other_club_id, target_id)) = self.pick_poach_target(club_id) {
                if let Some(target) = self
                    .ai_managers
                    .iter_mut()
                    .find(|manager| manager.id == target_id)
                {
                    target.club_id = Some(club_id);
                    target.hired_date = self.date;
                    new_manager_id = Some(target_id);
                    poached_old_club = Some((other_club_id, target_id));
                }
            }
        }
        if new_manager_id.is_none() {
            let mut rng = SplitMix64::new(
                self.seed
                    ^ u64::from(club_id).wrapping_mul(0xB5AD_4ECE_DA10_3D5D)
                    ^ u64::from(self.season_start_year).wrapping_mul(0x94D0_49BB),
            );
            new_manager_id = self.hire_free_agent_manager(club_id, &mut rng);
        }
        let Some(new_manager_id) = new_manager_id else {
            return false;
        };
        if let Some(new_manager) = self.ai_manager(new_manager_id).cloned() {
            self.shift_club_identity_toward(club_id, new_manager.preferred_identity, 0.5);
            if self.should_announce_manager_change(club_id, &[old_manager.id, new_manager.id]) {
                let club_name = club.name.clone();
                let preferred = new_manager.preferred_identity.label();
                let formation = new_manager.preferred_formation.code();
                let reason = match window {
                    ManagerWindow::Midseason => "a poor run left the board out of patience",
                    ManagerWindow::Rollover => "the board acted after a clear seasonal failure",
                };
                let first = format!(
                    "{club_name} have sacked {} after {reason}.",
                    old_manager.name
                );
                let second = format!(
                    "{} takes charge · {} · {}.",
                    new_manager.name, preferred, formation
                );
                self.push_inbox(
                    report,
                    InboxKind::ManagerNews,
                    format!("Manager change — {club_name}"),
                    vec![first, second],
                    vec![InboxEntity::club(club_id, club_name)],
                );
            }
            self.announce_former_player_appointment(club_id, new_manager_id, report);
        }

        if let Some((other_club_id, poached_manager_id)) = poached_old_club {
            let mut rng = SplitMix64::new(
                self.seed
                    ^ u64::from(other_club_id).wrapping_mul(0xB5AD_4ECE_DA10_3D5D)
                    ^ u64::from(self.season_start_year).wrapping_mul(0x94D0_49BB),
            );
            if let Some(replacement_id) = self.hire_free_agent_manager(other_club_id, &mut rng) {
                if let Some(replacement) = self.ai_manager(replacement_id).cloned() {
                    self.shift_club_identity_toward(
                        other_club_id,
                        replacement.preferred_identity,
                        0.5,
                    );
                    if self.should_announce_manager_change(
                        other_club_id,
                        &[poached_manager_id, replacement.id],
                    ) {
                        if let (Some(other_club), Some(poached)) = (
                            self.world.club(other_club_id).cloned(),
                            self.ai_manager(poached_manager_id).cloned(),
                        ) {
                            let first = format!(
                                "{} have appointed {} after {} joined {}.",
                                other_club.name, replacement.name, poached.name, club.name
                            );
                            let second = format!(
                                "Preferred style: {} · {}.",
                                replacement.preferred_identity.label(),
                                replacement.preferred_formation.code()
                            );
                            self.push_inbox(
                                report,
                                InboxKind::ManagerNews,
                                format!("Manager appointment — {}", other_club.name),
                                vec![first, second],
                                vec![InboxEntity::club(other_club_id, other_club.name)],
                            );
                        }
                    }
                    self.announce_former_player_appointment(other_club_id, replacement_id, report);
                }
            }
        }
        true
    }

    pub(crate) fn run_rollover_manager_lifecycle(
        &mut self,
        old_tables: &BTreeMap<LeagueId, LeagueTable>,
        relegated: &HashSet<ClubId>,
        report: &mut DayReport,
    ) {
        self.award_ai_manager_trophies();
        self.gradually_shift_ai_identities();
        self.update_ai_manager_reputations(old_tables);
        let _ = self.run_rollover_manager_sackings(old_tables, relegated, report);
    }
}

/// AI clubs relegated from the season that just finished, based on old tables.
pub(crate) fn relegated_clubs_from_tables(
    game: &Game,
    tables: &BTreeMap<LeagueId, LeagueTable>,
) -> HashSet<ClubId> {
    let mut clubs = HashSet::new();
    for (league_id, table) in tables {
        let Some(league) = game.world.league(*league_id) else {
            continue;
        };
        let spots = usize::from(league.relegation_spots);
        if spots == 0 {
            continue;
        }
        for row in table.rows.iter().rev().take(spots) {
            if row.club_id != game.user_club_id {
                clubs.insert(row.club_id);
            }
        }
    }
    clubs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{DayReport, Game};
    use crate::{generate_world, NewGameConfig, WorldGenConfig};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn ai_managers_are_deterministically_seeded_and_backfilled() {
        let first = game();
        let second = game();
        assert_eq!(first.ai_managers, second.ai_managers);
        let ai_clubs = first
            .world
            .clubs
            .iter()
            .filter(|club| club.id != first.user_club_id)
            .count();
        let club_managers = first
            .ai_managers
            .iter()
            .filter(|manager| manager.club_id.is_some())
            .count();
        let free_agents = first.free_agent_managers().len();
        assert_eq!(club_managers, ai_clubs);
        assert!(
            (12..=18).contains(&free_agents),
            "free agents {free_agents}"
        );
        for manager in first
            .ai_managers
            .iter()
            .filter(|manager| manager.club_id.is_some())
        {
            let club_id = manager.club_id.expect("club manager");
            let club = first.world.club(club_id).expect("club exists");
            assert_ne!(club_id, first.user_club_id);
            assert_eq!(
                manager.preferred_identity,
                first.club_identity(club_id).preset
            );
            assert_eq!(
                manager.preferred_formation,
                default_formation_for_club(club_id)
            );
            assert_eq!(
                manager.nationality,
                first.world.nation(club.nation_id).expect("nation").name
            );
            assert!(!manager.name.trim().is_empty());
        }

        let mut value = serde_json::to_value(&first).expect("serialize");
        let object = value.as_object_mut().expect("object");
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
        let mut legacy: Game = serde_json::from_value(value).expect("legacy save parses");
        assert!(legacy.ai_managers.is_empty());
        legacy.ensure_support_data();
        assert_eq!(legacy.ai_managers, first.ai_managers);
        legacy.validate().expect("legacy backfill valid");
        let snapshot = legacy.ai_managers.clone();
        legacy.ensure_support_data();
        assert_eq!(legacy.ai_managers, snapshot, "backfill is idempotent");

        // A World Pack v1 has no manager data; starting a career from it seeds
        // the same deterministic pool.
        let world = generate_world(&WorldGenConfig::default());
        let from_world = Game::from_world(world, "Pack Manager", 1, true).expect("from world");
        assert_eq!(
            from_world.free_agent_managers().len(),
            AI_MANAGER_FREE_AGENT_POOL
        );
        assert_eq!(
            from_world
                .ai_managers
                .iter()
                .filter(|m| m.club_id.is_some())
                .count(),
            from_world.world.clubs.len() - 1
        );
        from_world.validate().expect("pack game valid");
    }

    #[test]
    fn honeymoon_protection_is_180_days_unless_catastrophic() {
        let mut game = game();
        let manager = game
            .ai_managers
            .iter()
            .find(|manager| manager.club_id.is_some())
            .cloned()
            .expect("manager");
        let start = manager.hired_date;
        game.date = start.add_days(179);
        assert!(game.manager_honeymoon_protected(&manager, false));
        assert!(!game.manager_honeymoon_protected(&manager, true));
        game.date = start.add_days(180);
        assert!(!game.manager_honeymoon_protected(&manager, false));
        game.date = start.add_days(200);
        assert!(!game.manager_honeymoon_protected(&manager, false));

        // A severe mid-season failure does not sack a freshly hired manager.
        game.date = start;
        let user_league = game.user_league_id();
        let expected = game.board_expectations_for_league(user_league);
        let candidate = expected
            .iter()
            .filter(|(club_id, _)| **club_id != game.user_club_id)
            .find(|(_, expected)| **expected == 10)
            .map(|(club_id, _)| *club_id);
        let club_id = candidate.expect("a mid-table club exists");
        let manager = game.ai_manager_for_club(club_id).cloned().expect("manager");
        let table = game.tables.get_mut(&user_league).expect("table");
        let bottom_five_start = table.rows.len().saturating_sub(4) as u16;
        if let Some(row) = table.rows.iter_mut().find(|row| row.club_id == club_id) {
            row.position = bottom_five_start;
        }
        let mut report = DayReport::new(game.date, game.date);
        let _ = game.run_midseason_manager_sackings(&mut report);
        assert_eq!(
            game.ai_manager_for_club(club_id).map(|m| m.id),
            Some(manager.id)
        );
        assert!(!game
            .manager_sacking_log
            .iter()
            .any(|record| record.club_id == club_id));
    }

    #[test]
    fn sacking_volume_stays_under_five_per_league_per_season() {
        let mut game = game();
        let base_season = game.season_start_year;
        for offset in 0..5u16 {
            let season = base_season + offset;
            game.season_start_year = season;
            game.world.season_start_year = season;
            // Build a plausible scrambled table without simulating 380 matches:
            // each season rotates every league so underperformers emerge.
            let mut tables = BTreeMap::new();
            for (league_id, table) in &game.tables {
                let mut table = table.clone();
                let team_count = table.rows.len() as i32;
                for (index, row) in table.rows.iter_mut().enumerate() {
                    let rotated = (index as i32 * 7 + i32::from(offset) * 3) % team_count.max(1);
                    row.position = rotated as u16 + 1;
                }
                table.sort();
                for (index, row) in table.rows.iter_mut().enumerate() {
                    row.position = index as u16 + 1;
                }
                tables.insert(*league_id, table);
            }
            game.tables = tables;
            let old_tables = game.tables.clone();
            let relegated = relegated_clubs_from_tables(&game, &old_tables);
            game.date = GameDate::new(season + 1, 1, 15).expect("midseason date");
            let mut report = DayReport::new(game.date, game.date);
            let _ = game.run_midseason_manager_sackings(&mut report);
            game.date = GameDate::new(season + 1, 7, 1).expect("rollover date");
            let _ = game.run_rollover_manager_sackings(&old_tables, &relegated, &mut report);
        }
        let mut counts: BTreeMap<(u16, LeagueId), usize> = BTreeMap::new();
        for record in &game.manager_sacking_log {
            *counts.entry((record.season, record.league_id)).or_insert(0) += 1;
        }
        assert!(!game.manager_sacking_log.is_empty());
        for ((_season, league_id), count) in counts {
            assert!(
                count <= 5,
                "league {league_id} had {count} sackings in one season"
            );
        }
        assert!(game.manager_sacking_log.len() <= game.world.leagues.len() * 5 * 5);
        for club in &game.world.clubs {
            if club.id != game.user_club_id {
                assert!(game.ai_manager_for_club(club.id).is_some());
            }
        }
    }

    #[test]
    fn head_to_head_updates_and_keeps_last_three_results() {
        let mut game = game();
        let manager = game
            .ai_managers
            .iter()
            .find(|manager| manager.club_id.is_some())
            .cloned()
            .expect("manager");
        let club_id = manager.club_id.expect("club");
        let user_club = game.user_club_id;
        game.record_ai_manager_match_result(user_club, club_id, 3, 1);
        let record = game.manager_h2h.get(&manager.id).expect("h2h").clone();
        assert_eq!((record.wins, record.draws, record.losses), (1, 0, 0));
        assert_eq!((record.goals_for, record.goals_against), (3, 1));
        assert_eq!(record.last_results, vec![HeadToHeadResult::Win]);
        let updated = game.ai_manager(manager.id).expect("manager");
        assert_eq!(updated.losses, 1);

        game.record_ai_manager_match_result(club_id, user_club, 2, 2);
        game.record_ai_manager_match_result(user_club, club_id, 0, 1);
        game.record_ai_manager_match_result(club_id, user_club, 4, 0);
        let record = game.manager_h2h.get(&manager.id).expect("h2h");
        assert_eq!((record.wins, record.draws, record.losses), (1, 1, 2));
        assert_eq!(record.goals_for, 5);
        assert_eq!(record.goals_against, 8);
        assert_eq!(record.last_results.len(), 3);
        assert_eq!(
            record.last_results,
            vec![
                HeadToHeadResult::Draw,
                HeadToHeadResult::Loss,
                HeadToHeadResult::Loss
            ]
        );
        game.validate().expect("h2h game valid");
    }

    #[test]
    fn foreign_league_manager_news_is_suppressed_unless_scoped() {
        let mut game = game();
        let user_league = game.user_league_id();
        let same_league_club = game
            .ai_managers
            .iter()
            .find(|manager| {
                manager.club_id.is_some_and(|club_id| {
                    game.world
                        .club(club_id)
                        .is_some_and(|club| club.league_id == user_league)
                })
            })
            .cloned()
            .expect("same league manager");
        let foreign = game
            .ai_managers
            .iter()
            .find(|manager| {
                manager.club_id.is_some_and(|club_id| {
                    club_id != game.user_club_id
                        && game
                            .world
                            .club(club_id)
                            .is_some_and(|club| club.league_id != user_league)
                })
            })
            .cloned()
            .expect("foreign league manager");
        let same_club = same_league_club.club_id.expect("club");
        let foreign_club = foreign.club_id.expect("club");
        assert!(game.should_announce_manager_change(same_club, &[same_league_club.id]));
        assert!(!game.should_announce_manager_change(foreign_club, &[foreign.id]));

        let mut record = HeadToHeadRecord::default();
        for _ in 0..4 {
            record.record(HeadToHeadResult::Win, 1, 0);
        }
        game.manager_h2h.insert(foreign.id, record);
        assert!(game.should_announce_manager_change(foreign_club, &[foreign.id]));
    }
}
