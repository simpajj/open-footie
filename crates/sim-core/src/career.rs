//! The day-by-day career loop.
//!
//! A [`Game`] owns the world, the calendar, league tables, player season stats,
//! injuries, transfer gossip, and the inbox. It has no database or UI knowledge:
//! callers step it one day at a time, or call [`Game::advance_day`] to run until
//! the next decision the manager should see.
//!
//! Matchdays split the fixture list into the user's match and every other match.
//! The background matches are simulated with `rayon`, then every result is folded
//! back into the world in fixture order so the season stays deterministic.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::attributes::PlayerArchetype;
use crate::inbox::{InboxEntity, InboxItem, InboxKind, MAX_INBOX_ITEMS};
use crate::match_engine::{
    simulate_match, Formation, InjurySeverity, MatchConfig, MatchError, MatchEvent, MatchReport,
    MatchTeam, Tactics, TeamSide,
};
use crate::rng::SplitMix64;
use crate::schedule::berger_schedule;
use crate::stats::{
    rate_match, record_match_stats, top_scorers, LeagueTable, PlayerMatchRating, PlayerSeasonStats,
    TopScorer,
};
use crate::{
    Club, ClubId, Fixture, FixtureId, GameDate, LeagueId, MatchResult, PlayerId, Season,
    SeasonPhase, World, WorldGenConfig,
};

/// Version of the serialised career format. SQLite stores the whole save so a
/// future migration can reject a payload instead of guessing at its shape.
pub const CAREER_FORMAT_VERSION: u32 = 1;

/// A lifetime cap on how far one Continue click may run. Monthly stops mean a
/// healthy calendar never gets close, but a corrupt fixture list should not hang.
const MAX_DAYS_PER_CONTINUE: u32 = 400;

const KNOCK_DAYS: u16 = 5;
const MINOR_DAYS: u16 = 14;
const SERIOUS_DAYS: u16 = 35;

const TRAINING_KNOCK_DAYS: u16 = 4;
const TRAINING_MINOR_DAYS: u16 = 12;
const TRAINING_SERIOUS_DAYS: u16 = 30;

/// Everything needed to start a career. The world generator fills the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewGameConfig {
    pub seed: u64,
    pub manager_name: String,
    pub user_club_id: ClubId,
    pub season_start_year: u16,
}

impl Default for NewGameConfig {
    fn default() -> Self {
        Self {
            seed: 42,
            manager_name: "A. Newman".to_string(),
            user_club_id: 1,
            season_start_year: 2025,
        }
    }
}

/// Errors raised by the career loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CareerError {
    UnknownClub { club_id: ClubId },
    UnknownLeague { league_id: LeagueId },
    InvalidManagerName,
    InvalidState(String),
    Match(MatchError),
}

impl fmt::Display for CareerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownClub { club_id } => write!(f, "club {club_id} does not exist"),
            Self::UnknownLeague { league_id } => {
                write!(f, "league {league_id} does not exist")
            }
            Self::InvalidManagerName => write!(f, "manager name must not be empty"),
            Self::InvalidState(message) => write!(f, "career state is invalid: {message}"),
            Self::Match(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for CareerError {}

impl From<MatchError> for CareerError {
    fn from(error: MatchError) -> Self {
        Self::Match(error)
    }
}

/// Why Continue stopped. Every reason is actionable for the manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    UserMatch,
    InjuryToStarter,
    TransferOffer,
    MonthEnd,
    SeasonEnd,
}

impl StopReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserMatch => "Matchday",
            Self::InjuryToStarter => "Injury",
            Self::TransferOffer => "Transfer offer",
            Self::MonthEnd => "End of month",
            Self::SeasonEnd => "End of season",
        }
    }
}

/// A compact match result for IPC and inbox links.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchSummary {
    pub fixture_id: FixtureId,
    pub date: GameDate,
    pub league_id: LeagueId,
    pub league_name: String,
    pub matchday: u16,
    pub home_club_id: ClubId,
    pub home_name: String,
    pub away_club_id: ClubId,
    pub away_name: String,
    pub home_goals: u8,
    pub away_goals: u8,
}

impl MatchSummary {
    pub fn scoreline(&self) -> String {
        format!(
            "{} {}-{} {}",
            self.home_name, self.home_goals, self.away_goals, self.away_name
        )
    }

    pub fn total_goals(&self) -> u8 {
        self.home_goals + self.away_goals
    }
}

/// Metadata and team sheets for the user's next interactively played match.
///
/// The live session is built from this snapshot. It never mutates the career
/// until [`Game::commit_live_match`] folds the finished report back in.
#[derive(Debug, Clone)]
pub struct LiveMatchSetup {
    pub fixture_id: FixtureId,
    pub league_id: LeagueId,
    pub league_name: String,
    pub matchday: u16,
    pub season_start_year: u16,
    pub date: GameDate,
    pub venue_name: String,
    pub home_club_id: ClubId,
    pub away_club_id: ClubId,
    pub home_name: String,
    pub away_name: String,
    pub home_short: String,
    pub away_short: String,
    pub home_primary: String,
    pub home_secondary: String,
    pub away_primary: String,
    pub away_secondary: String,
    pub user_side: TeamSide,
    pub config: MatchConfig,
}

/// An injury that keeps a player out for a number of days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InjuryStatus {
    pub player_id: PlayerId,
    pub club_id: ClubId,
    pub severity: InjurySeverity,
    pub days_remaining: u16,
    pub occurred_on: GameDate,
}

/// A bid from an AI club. Phase four alerts the manager; accepting the bid is a
/// later transfer-screen concern.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferOffer {
    pub id: u64,
    pub player_id: PlayerId,
    pub from_club_id: ClubId,
    pub to_club_id: ClubId,
    pub fee: i64,
    pub received_on: GameDate,
    pub expires_on: GameDate,
}

impl TransferOffer {
    pub fn is_active_on(&self, date: GameDate) -> bool {
        self.expires_on >= date
    }
}

/// Result of one simulated day.
#[derive(Debug, Clone, PartialEq)]
pub struct DayReport {
    pub from: GameDate,
    pub to: GameDate,
    pub matches_played: u32,
    pub goals_scored: u32,
    pub user_match: Option<MatchSummary>,
    pub new_inbox: Vec<InboxItem>,
    pub stop: Option<StopReason>,
    pub month_changed: bool,
    pub season_changed: bool,
    pub injury_to_starter: bool,
    pub transfer_offer_received: bool,
}

impl DayReport {
    fn new(from: GameDate, to: GameDate) -> Self {
        Self {
            from,
            to,
            matches_played: 0,
            goals_scored: 0,
            user_match: None,
            new_inbox: Vec::new(),
            stop: None,
            month_changed: false,
            season_changed: false,
            injury_to_starter: false,
            transfer_offer_received: false,
        }
    }
}

/// Result of one Continue action, potentially many days and matches.
#[derive(Debug, Clone, PartialEq)]
pub struct AdvanceReport {
    pub from: GameDate,
    pub to: GameDate,
    pub days_advanced: u32,
    pub matches_played: u32,
    pub goals_scored: u32,
    pub stop: Option<StopReason>,
    pub user_match: Option<MatchSummary>,
    pub new_inbox: Vec<InboxItem>,
    pub month_changed: bool,
    pub season_changed: bool,
}

impl AdvanceReport {
    pub fn stopped_at_match(&self) -> bool {
        self.stop == Some(StopReason::UserMatch)
    }
}

/// One completed season, kept for the season-review screen and the CLI soak.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonSummary {
    pub season_label: String,
    pub season_start_year: u16,
    pub matches: u32,
    pub goals: u32,
    pub home_wins: u32,
    pub draws: u32,
    pub away_wins: u32,
    pub top_points: u16,
    pub bottom_points: u16,
    pub user_position: u16,
    pub user_points: u16,
    pub top_scorer: Option<TopScorer>,
}

/// The running career.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub format_version: u32,
    pub world: World,
    pub seed: u64,
    pub manager_name: String,
    pub user_club_id: ClubId,
    #[serde(default)]
    pub user_tactics: Tactics,
    /// Explicit starting XI in formation-slot order. Empty means the engine
    /// picks the best available eleven.
    #[serde(default)]
    pub user_lineup: Vec<PlayerId>,
    pub date: GameDate,
    pub season_start_year: u16,
    pub days_simulated: u32,
    pub matches_played: u32,
    pub goals_scored: u32,
    pub home_wins: u32,
    pub draws: u32,
    pub away_wins: u32,
    pub season_matches: u32,
    pub season_goals: u32,
    pub season_home_wins: u32,
    pub season_draws: u32,
    pub season_away_wins: u32,
    pub tables: BTreeMap<LeagueId, LeagueTable>,
    pub player_stats: BTreeMap<PlayerId, PlayerSeasonStats>,
    pub inbox: Vec<InboxItem>,
    pub next_inbox_id: u64,
    pub injuries: BTreeMap<PlayerId, InjuryStatus>,
    pub transfer_offers: Vec<TransferOffer>,
    pub next_transfer_offer_id: u64,
    pub season_summaries: Vec<SeasonSummary>,
    rng: SplitMix64,
}

impl Game {
    /// Generate a fresh world and start a career on 1 July.
    pub fn new(config: NewGameConfig) -> Result<Self, CareerError> {
        Self::new_with_free_agents(config, crate::generator::FREE_AGENTS)
    }

    /// Start a career with a deeper free-agent scouting pool.
    ///
    /// Club squads and fixture generation are unchanged; only the extra
    /// unattached players differ, so simulation results remain deterministic.
    pub fn new_with_free_agents(
        config: NewGameConfig,
        free_agents: usize,
    ) -> Result<Self, CareerError> {
        let manager_name = config.manager_name.trim();
        if manager_name.is_empty() {
            return Err(CareerError::InvalidManagerName);
        }
        let season_start_year = config.season_start_year.max(1);
        let world = crate::generate_world_with_free_agents(
            &WorldGenConfig {
                seed: config.seed,
                name: format!("OpenFootie {season_start_year}"),
                season_start_year,
            },
            free_agents,
        );
        if world.club(config.user_club_id).is_none() {
            return Err(CareerError::UnknownClub {
                club_id: config.user_club_id,
            });
        }

        let date = GameDate::new(season_start_year, 7, 1)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        let season_label = Season::new(season_start_year).label();
        let tables = build_tables(&world, &season_label);
        let game = Self {
            format_version: CAREER_FORMAT_VERSION,
            world,
            seed: config.seed,
            manager_name: manager_name.to_string(),
            user_club_id: config.user_club_id,
            user_tactics: Tactics::default(),
            user_lineup: Vec::new(),
            date,
            season_start_year,
            days_simulated: 0,
            matches_played: 0,
            goals_scored: 0,
            home_wins: 0,
            draws: 0,
            away_wins: 0,
            season_matches: 0,
            season_goals: 0,
            season_home_wins: 0,
            season_draws: 0,
            season_away_wins: 0,
            tables,
            player_stats: BTreeMap::new(),
            inbox: Vec::new(),
            next_inbox_id: 1,
            injuries: BTreeMap::new(),
            transfer_offers: Vec::new(),
            next_transfer_offer_id: 1,
            season_summaries: Vec::new(),
            rng: SplitMix64::new(config.seed ^ 0xC0DE_CAFE_1234_5678),
        };
        game.validate()?;
        Ok(game)
    }

    // ----- Basic accessors -------------------------------------------------

    pub fn user_club(&self) -> &Club {
        self.world
            .club(self.user_club_id)
            .expect("a validated game always has its user club")
    }

    pub fn user_league_id(&self) -> LeagueId {
        self.user_club().league_id
    }

    pub fn user_league(&self) -> &crate::League {
        self.world
            .league(self.user_league_id())
            .expect("a validated game always has the user league")
    }

    pub fn season(&self) -> Season {
        Season::new(self.season_start_year)
    }

    pub fn season_label(&self) -> String {
        self.season().label()
    }

    pub fn phase(&self) -> SeasonPhase {
        SeasonPhase::for_date(self.date)
    }

    pub fn goals_per_match(&self) -> f64 {
        if self.matches_played == 0 {
            0.0
        } else {
            f64::from(self.goals_scored) / f64::from(self.matches_played)
        }
    }

    pub fn league_table(&self, league_id: LeagueId) -> Option<&LeagueTable> {
        self.tables.get(&league_id)
    }

    pub fn user_table(&self) -> &LeagueTable {
        self.tables
            .get(&self.user_league_id())
            .expect("a validated game always has the user league table")
    }

    pub fn user_position(&self) -> Option<u16> {
        self.user_table().position_of(self.user_club_id)
    }

    /// Newest first, capped at `limit`.
    pub fn recent_inbox(&self, limit: usize) -> Vec<InboxItem> {
        self.inbox.iter().rev().take(limit).cloned().collect()
    }

    pub fn unread_inbox_count(&self) -> u32 {
        self.inbox.iter().filter(|item| !item.read).count() as u32
    }

    pub fn mark_inbox_read(&mut self, item_id: u64) -> bool {
        if let Some(item) = self.inbox.iter_mut().find(|item| item.id == item_id) {
            item.mark_read();
            true
        } else {
            false
        }
    }

    pub fn active_transfer_offers(&self) -> Vec<&TransferOffer> {
        self.transfer_offers
            .iter()
            .filter(|offer| offer.is_active_on(self.date))
            .collect()
    }

    pub fn top_scorers(&self, limit: usize) -> Vec<TopScorer> {
        top_scorers(&self.player_stats, &self.world, limit)
    }

    pub fn is_injured(&self, player_id: PlayerId) -> bool {
        self.injuries.contains_key(&player_id)
    }

    /// The user's unplayed fixture on the current date, if kick-off is pending.
    pub fn pending_user_fixture(&self) -> Option<&Fixture> {
        self.world.fixtures.iter().find(|fixture| {
            fixture.date == self.date
                && fixture.result.is_none()
                && (fixture.home_club_id == self.user_club_id
                    || fixture.away_club_id == self.user_club_id)
        })
    }

    /// Whether the UI can offer an interactive kick-off for this fixture.
    pub fn live_match_available(&self, fixture_id: FixtureId) -> bool {
        self.pending_user_fixture()
            .is_some_and(|fixture| fixture.id == fixture_id)
    }

    /// Prepare the user's match for a live `MatchSession` without committing it.
    ///
    /// The seed and team sheets match the instant `advance_day` path exactly, so
    /// a live match with no interventions produces the same result as an instant
    /// simulation.
    pub fn live_match_setup(&self, fixture_id: FixtureId) -> Result<LiveMatchSetup, CareerError> {
        let fixture = self
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.id == fixture_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("fixture {fixture_id} does not exist"))
            })?;
        if fixture.result.is_some() {
            return Err(CareerError::InvalidState(format!(
                "fixture {fixture_id} has already been played"
            )));
        }
        if fixture.date != self.date {
            return Err(CareerError::InvalidState(format!(
                "fixture {fixture_id} is scheduled for {}, not {}",
                fixture.date.to_iso(),
                self.date.to_iso()
            )));
        }
        let user_side = if fixture.home_club_id == self.user_club_id {
            TeamSide::Home
        } else if fixture.away_club_id == self.user_club_id {
            TeamSide::Away
        } else {
            return Err(CareerError::InvalidState(format!(
                "fixture {fixture_id} does not involve the user's club"
            )));
        };

        let home_team = self.build_team(fixture.home_club_id)?;
        let away_team = self.build_team(fixture.away_club_id)?;
        let home_club = self.world.club(fixture.home_club_id);
        let away_club = self.world.club(fixture.away_club_id);
        let league = self.world.league(fixture.league_id);
        let seed = match_seed(self.seed, fixture.id, fixture.season_start_year);
        let colours = |club: Option<&Club>| -> (String, String) {
            club.map_or_else(
                || ("#78F2AD".to_string(), "#0C120E".to_string()),
                |club| (club.colors.primary.to_hex(), club.colors.secondary.to_hex()),
            )
        };
        let (home_primary, home_secondary) = colours(home_club);
        let (away_primary, away_secondary) = colours(away_club);

        Ok(LiveMatchSetup {
            fixture_id: fixture.id,
            league_id: fixture.league_id,
            league_name: league.map_or_else(|| "League".to_string(), |league| league.name.clone()),
            matchday: fixture.matchday,
            season_start_year: fixture.season_start_year,
            date: fixture.date,
            venue_name: home_club.map_or_else(
                || "Home ground".to_string(),
                |club| club.stadium.name.clone(),
            ),
            home_club_id: fixture.home_club_id,
            away_club_id: fixture.away_club_id,
            home_name: home_team.name.clone(),
            away_name: away_team.name.clone(),
            home_short: home_club.map_or_else(|| "HOM".to_string(), |club| club.short_name.clone()),
            away_short: away_club.map_or_else(|| "AWY".to_string(), |club| club.short_name.clone()),
            home_primary,
            home_secondary,
            away_primary,
            away_secondary,
            user_side,
            config: MatchConfig::new(seed, home_team, away_team),
        })
    }

    // ----- The calendar ----------------------------------------------------

    /// Continue until the next actionable stop.
    ///
    /// The Tauri command uses this directly: a click advances whole days until a
    /// match, injury, bid, month end, or season end needs the manager's attention.
    pub fn advance_day(&mut self) -> Result<AdvanceReport, CareerError> {
        let from = self.date;
        let inbox_start = self.next_inbox_id;
        let mut days_advanced = 0u32;
        let mut matches_played = 0u32;
        let mut goals_scored = 0u32;
        let mut month_changed = false;
        let mut season_changed = false;

        loop {
            if days_advanced >= MAX_DAYS_PER_CONTINUE {
                let new_inbox = self
                    .inbox
                    .iter()
                    .filter(|item| item.id >= inbox_start)
                    .cloned()
                    .collect();
                return Ok(AdvanceReport {
                    from,
                    to: self.date,
                    days_advanced,
                    matches_played,
                    goals_scored,
                    stop: None,
                    user_match: None,
                    new_inbox,
                    month_changed,
                    season_changed,
                });
            }

            let day = self.step_day()?;
            days_advanced += 1;
            matches_played += day.matches_played;
            goals_scored += day.goals_scored;
            month_changed |= day.month_changed;
            season_changed |= day.season_changed;

            if let Some(stop) = day.stop {
                let new_inbox = self
                    .inbox
                    .iter()
                    .filter(|item| item.id >= inbox_start)
                    .cloned()
                    .collect();
                return Ok(AdvanceReport {
                    from,
                    to: day.to,
                    days_advanced,
                    matches_played,
                    goals_scored,
                    stop: Some(stop),
                    user_match: day.user_match,
                    new_inbox,
                    month_changed,
                    season_changed,
                });
            }
        }
    }

    /// Continue to the user's next kick-off.
    ///
    /// Unlike [`Game::advance_day`], the user's fixture is left unplayed and the
    /// stop carries `user_match: None` so the UI can start a live session. Every
    /// other fixture on that date is simulated and committed, so the league table
    /// is current before kick-off. If the current date already has an unplayed
    /// user fixture, this returns immediately without advancing the clock.
    pub fn advance_to_matchday(&mut self) -> Result<AdvanceReport, CareerError> {
        let from = self.date;
        let inbox_start = self.next_inbox_id;
        let mut days_advanced = 0u32;
        let mut matches_played = 0u32;
        let mut goals_scored = 0u32;
        let mut month_changed = false;
        let mut season_changed = false;

        if self.pending_user_fixture().is_some() {
            return Ok(AdvanceReport {
                from,
                to: self.date,
                days_advanced: 0,
                matches_played: 0,
                goals_scored: 0,
                stop: Some(StopReason::UserMatch),
                user_match: None,
                new_inbox: Vec::new(),
                month_changed: false,
                season_changed: false,
            });
        }

        loop {
            if days_advanced >= MAX_DAYS_PER_CONTINUE {
                let new_inbox = self
                    .inbox
                    .iter()
                    .filter(|item| item.id >= inbox_start)
                    .cloned()
                    .collect();
                return Ok(AdvanceReport {
                    from,
                    to: self.date,
                    days_advanced,
                    matches_played,
                    goals_scored,
                    stop: None,
                    user_match: None,
                    new_inbox,
                    month_changed,
                    season_changed,
                });
            }

            let day = self.step_day_with_mode(true)?;
            days_advanced += 1;
            matches_played += day.matches_played;
            goals_scored += day.goals_scored;
            month_changed |= day.month_changed;
            season_changed |= day.season_changed;

            if let Some(stop) = day.stop {
                let new_inbox = self
                    .inbox
                    .iter()
                    .filter(|item| item.id >= inbox_start)
                    .cloned()
                    .collect();
                return Ok(AdvanceReport {
                    from,
                    to: day.to,
                    days_advanced,
                    matches_played,
                    goals_scored,
                    stop: Some(stop),
                    user_match: day.user_match,
                    new_inbox,
                    month_changed,
                    season_changed,
                });
            }
        }
    }

    /// Advance exactly one day, simulating whatever is scheduled and returning
    /// any stop reason the day produced.
    pub fn step_day(&mut self) -> Result<DayReport, CareerError> {
        self.step_day_with_mode(false)
    }

    /// Step a day, optionally leaving the user's fixture unplayed.
    ///
    /// The live-match flow needs the matchday's background results committed so
    /// tables and player fitness are ready before kick-off, but the user's own
    /// fixture must stay open for the interactive session.
    fn step_day_with_mode(&mut self, defer_user_match: bool) -> Result<DayReport, CareerError> {
        let from = self.date;
        let to = from.add_days(1);
        self.date = to;
        self.days_simulated = self.days_simulated.saturating_add(1);

        let mut report = DayReport::new(from, to);

        if self.should_rollover_season() {
            self.rollover_season(&mut report)?;
        }

        self.recover_players();

        let mut fixtures_today: Vec<usize> = self
            .world
            .fixtures
            .iter()
            .enumerate()
            .filter(|(_, fixture)| fixture.date == self.date && fixture.result.is_none())
            .map(|(index, _)| index)
            .collect();
        let is_user_fixture = |fixture: &Fixture| {
            fixture.home_club_id == self.user_club_id || fixture.away_club_id == self.user_club_id
        };
        let deferred_user_match = defer_user_match
            && fixtures_today
                .iter()
                .any(|index| is_user_fixture(&self.world.fixtures[*index]));
        if deferred_user_match {
            fixtures_today.retain(|index| !is_user_fixture(&self.world.fixtures[*index]));
        }
        let user_fixture_index = if deferred_user_match {
            None
        } else {
            fixtures_today
                .iter()
                .copied()
                .find(|index| is_user_fixture(&self.world.fixtures[*index]))
        };

        if !fixtures_today.is_empty() {
            self.simulate_day(&fixtures_today, user_fixture_index, &mut report)?;
        } else if !deferred_user_match {
            self.maybe_training_injury(&mut report);
        }

        if self.maybe_transfer_offer(&mut report) {
            report.transfer_offer_received = true;
        }

        report.month_changed = from.month() != to.month();
        if report.month_changed && !report.season_changed {
            self.add_board_update(&mut report);
        }

        report.stop = if report.user_match.is_some() || deferred_user_match {
            Some(StopReason::UserMatch)
        } else if report.injury_to_starter {
            Some(StopReason::InjuryToStarter)
        } else if report.transfer_offer_received {
            Some(StopReason::TransferOffer)
        } else if report.season_changed {
            Some(StopReason::SeasonEnd)
        } else if report.month_changed {
            Some(StopReason::MonthEnd)
        } else {
            None
        };

        Ok(report)
    }

    /// Step without honouring stops. Used by the headless multi-season soak and
    /// by tests that need a long run.
    pub fn advance_days(&mut self, days: u32) -> Result<(), CareerError> {
        for _ in 0..days {
            self.step_day()?;
        }
        Ok(())
    }

    // ----- Matchday simulation --------------------------------------------

    fn simulate_day(
        &mut self,
        fixture_indices: &[usize],
        user_fixture_index: Option<usize>,
        report: &mut DayReport,
    ) -> Result<(), CareerError> {
        let player_index: HashMap<PlayerId, usize> = self
            .world
            .players
            .iter()
            .enumerate()
            .map(|(index, player)| (player.id, index))
            .collect();

        let background_indices: Vec<usize> = fixture_indices
            .iter()
            .copied()
            .filter(|index| Some(*index) != user_fixture_index)
            .collect();

        // Every non-user fixture on the date is independent. rayon fans them out
        // and `collect` preserves fixture order, so table updates stay deterministic.
        let background: Vec<PlayedFixture> = background_indices
            .par_iter()
            .map(|index| self.play_fixture(*index))
            .collect::<Result<Vec<_>, CareerError>>()?;

        let user_played = match user_fixture_index {
            Some(index) => Some(self.play_fixture(index)?),
            None => None,
        };

        let user_news = user_played
            .as_ref()
            .map(|played| (played.fixture_id, played.report.clone()));

        let mut user_ratings: Option<Vec<PlayerMatchRating>> = None;
        for played in background {
            self.commit_match(played, &player_index, report)?;
        }
        if let Some(played) = user_played {
            let ratings = self.commit_match(played, &player_index, report)?;
            user_ratings = Some(ratings);
        }

        if let Some((fixture_id, match_report)) = user_news {
            if let (Some(ratings), Some(summary)) = (user_ratings, self.match_summary(fixture_id)) {
                report.user_match = Some(summary.clone());
                self.add_user_match_report(fixture_id, &match_report, &ratings, &summary, report);
                self.add_league_roundup(&summary, report);
            }
        }

        Ok(())
    }

    fn play_fixture(&self, fixture_index: usize) -> Result<PlayedFixture, CareerError> {
        let fixture = self
            .world
            .fixtures
            .get(fixture_index)
            .ok_or_else(|| CareerError::InvalidState(format!("missing fixture {fixture_index}")))?
            .clone();
        if fixture.result.is_some() {
            return Err(CareerError::InvalidState(format!(
                "fixture {} has already been played",
                fixture.id
            )));
        }

        let home_team = self.build_team(fixture.home_club_id)?;
        let away_team = self.build_team(fixture.away_club_id)?;
        let seed = match_seed(self.seed, fixture.id, fixture.season_start_year);
        let report = simulate_match(MatchConfig::new(seed, home_team.clone(), away_team.clone()))?;

        Ok(PlayedFixture {
            fixture_index,
            fixture_id: fixture.id,
            league_id: fixture.league_id,
            home_club_id: fixture.home_club_id,
            away_club_id: fixture.away_club_id,
            report,
            home_team,
            away_team,
        })
    }

    /// Fold a finished live match into the career exactly like an instant one.
    ///
    /// The caller passes the same team sheets that built the live session, so
    /// ratings, fitness, form, injuries, debut detection, tables, stats, inbox,
    /// and season counters all follow the existing commit path. `final_tactics`
    /// persists the manager's in-match instructions for the next fixture.
    pub fn commit_live_match(
        &mut self,
        fixture_id: FixtureId,
        report: MatchReport,
        home_team: MatchTeam,
        away_team: MatchTeam,
        final_tactics: Option<Tactics>,
    ) -> Result<DayReport, CareerError> {
        if !report.finished || report.minute < 90 {
            return Err(CareerError::InvalidState(
                "a live match can only be committed after full time".to_string(),
            ));
        }
        let fixture_index = self
            .world
            .fixtures
            .iter()
            .position(|fixture| fixture.id == fixture_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("fixture {fixture_id} does not exist"))
            })?;
        let fixture = &self.world.fixtures[fixture_index];
        if fixture.result.is_some() {
            return Err(CareerError::InvalidState(format!(
                "fixture {fixture_id} has already been played"
            )));
        }
        if fixture.date != self.date {
            return Err(CareerError::InvalidState(format!(
                "fixture {fixture_id} is scheduled for {}, not {}",
                fixture.date.to_iso(),
                self.date.to_iso()
            )));
        }
        let is_user_fixture =
            fixture.home_club_id == self.user_club_id || fixture.away_club_id == self.user_club_id;
        if !is_user_fixture {
            return Err(CareerError::InvalidState(format!(
                "fixture {fixture_id} does not involve the user's club"
            )));
        }
        if report.home_club_id != fixture.home_club_id
            || report.away_club_id != fixture.away_club_id
        {
            return Err(CareerError::InvalidState(
                "the live report does not match the scheduled fixture".to_string(),
            ));
        }

        if let Some(tactics) = final_tactics {
            self.user_tactics = tactics;
        }

        let player_index: HashMap<PlayerId, usize> = self
            .world
            .players
            .iter()
            .enumerate()
            .map(|(index, player)| (player.id, index))
            .collect();
        let match_news = (fixture_id, report.clone());
        let played = PlayedFixture {
            fixture_index,
            fixture_id,
            league_id: fixture.league_id,
            home_club_id: fixture.home_club_id,
            away_club_id: fixture.away_club_id,
            report,
            home_team,
            away_team,
        };

        let mut day = DayReport::new(self.date, self.date);
        let ratings = self.commit_match(played, &player_index, &mut day)?;
        let summary = self.match_summary(fixture_id).ok_or_else(|| {
            CareerError::InvalidState(format!("fixture {fixture_id} did not commit a result"))
        })?;
        day.user_match = Some(summary.clone());
        self.add_user_match_report(fixture_id, &match_news.1, &ratings, &summary, &mut day);
        self.add_league_roundup(&summary, &mut day);
        day.stop = Some(StopReason::UserMatch);
        Ok(day)
    }

    fn build_team(&self, club_id: ClubId) -> Result<MatchTeam, CareerError> {
        let formation = self.tactics_for_club(club_id);
        let unavailable: HashSet<PlayerId> = self
            .injuries
            .values()
            .filter(|injury| injury.club_id == club_id && injury.days_remaining > 0)
            .map(|injury| injury.player_id)
            .collect();

        let team = match MatchTeam::from_world_with_unavailable(
            &self.world,
            club_id,
            formation,
            &unavailable,
        ) {
            Ok(team) => team,
            // A club with a freak injury crisis still has to field a team. Falling
            // back to the fit-enough squad is better than aborting the whole season.
            Err(_) => MatchTeam::from_world(&self.world, club_id, formation)?,
        };

        if club_id != self.user_club_id || self.user_lineup.len() != 11 {
            return Ok(team);
        }
        let unique: HashSet<PlayerId> = self.user_lineup.iter().copied().collect();
        if unique.len() != 11
            || self.user_lineup.iter().any(|player_id| {
                unavailable.contains(player_id) || team.player(*player_id).is_none()
            })
        {
            // Injuries or edits can make an explicit XI stale. Auto-selection is
            // always a valid fallback and keeps a saved game playable.
            return Ok(team);
        }
        MatchTeam::new(
            team.club_id,
            team.name.clone(),
            team.tactics,
            team.players.clone(),
            self.user_lineup.clone(),
        )
        .map_err(CareerError::from)
    }

    /// The starting XI the engine would use for the user's next match.
    pub fn user_starting_xi(&self) -> Vec<PlayerId> {
        self.build_team(self.user_club_id)
            .map(|team| team.starters)
            .unwrap_or_default()
    }

    /// Replace the user's tactical instructions and, optionally, the explicit XI.
    /// Passing `None` for the lineup restores engine auto-selection.
    pub fn set_user_tactics(
        &mut self,
        tactics: Tactics,
        lineup: Option<Vec<PlayerId>>,
    ) -> Result<(), CareerError> {
        if let Some(lineup) = lineup {
            if lineup.len() != 11 {
                return Err(CareerError::InvalidState(format!(
                    "a starting XI must contain exactly 11 players, found {}",
                    lineup.len()
                )));
            }
            let unique: HashSet<PlayerId> = lineup.iter().copied().collect();
            if unique.len() != 11 {
                return Err(CareerError::InvalidState(
                    "a starting XI cannot contain the same player twice".to_string(),
                ));
            }
            for player_id in &lineup {
                let player = self.world.player(*player_id).ok_or_else(|| {
                    CareerError::InvalidState(format!("player {player_id} does not exist"))
                })?;
                if player.club_id != Some(self.user_club_id) {
                    return Err(CareerError::InvalidState(format!(
                        "player {player_id} is not in the user squad"
                    )));
                }
                if self.injuries.contains_key(player_id) {
                    return Err(CareerError::InvalidState(format!(
                        "player {player_id} is injured"
                    )));
                }
            }
            self.user_lineup = lineup;
        } else {
            self.user_lineup.clear();
        }
        self.user_tactics = tactics;
        Ok(())
    }

    /// Move one player between the XI and the bench with a sensible replacement.
    pub fn toggle_user_starter(&mut self, player_id: PlayerId) -> Result<(), CareerError> {
        let current = self.user_starting_xi();
        if current.len() != 11 {
            return Err(CareerError::InvalidState(
                "the user squad cannot field a starting XI".to_string(),
            ));
        }
        let player = self.world.player(player_id).ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id != Some(self.user_club_id) {
            return Err(CareerError::InvalidState(format!(
                "player {player_id} is not in the user squad"
            )));
        }
        if self.injuries.contains_key(&player_id) {
            return Err(CareerError::InvalidState(format!(
                "{player_id} is injured and cannot be selected"
            )));
        }

        let available: Vec<&crate::Player> = self
            .world
            .players_of_club(self.user_club_id)
            .filter(|candidate| !self.injuries.contains_key(&candidate.id))
            .collect();
        let slots = self.user_tactics.formation.slots();
        let score = |candidate: &crate::Player, slot: crate::FormationSlot| {
            slot.positional_fit(candidate.position) * f32::from(candidate.hidden.current_ability)
        };

        let mut next = current.clone();
        if let Some(index) = current.iter().position(|id| *id == player_id) {
            // Drop the selected starter and promote the best unused fit for the
            // vacated slot.
            next.remove(index);
            let slot = slots[index.min(slots.len() - 1)];
            let replacement = available
                .iter()
                .filter(|candidate| !next.contains(&candidate.id))
                .filter(|candidate| slot.positional_fit(candidate.position) > 0.0)
                .max_by(|first, second| {
                    score(first, slot)
                        .partial_cmp(&score(second, slot))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            let Some(replacement) = replacement else {
                return Err(CareerError::InvalidState(format!(
                    "no fit replacement for the {} slot",
                    slot.position.label()
                )));
            };
            next.insert(index, replacement.id);
        } else {
            // Put the player into the slot where he improves the XI most.
            let mut best: Option<(usize, f32)> = None;
            for (index, slot) in slots.iter().enumerate() {
                if slot.positional_fit(player.position) <= 0.0 {
                    continue;
                }
                let incumbent = next
                    .get(index)
                    .and_then(|id| self.world.player(*id))
                    .map_or(0.0, |incumbent| score(incumbent, *slot));
                let gain = score(player, *slot) - incumbent;
                if best.is_none_or(|(_, best_gain)| gain > best_gain) {
                    best = Some((index, gain));
                }
            }
            let Some((index, _)) = best else {
                return Err(CareerError::InvalidState(format!(
                    "{} cannot play in a {}",
                    player.position.label(),
                    self.user_tactics.formation.code()
                )));
            };
            next[index] = player_id;
        }

        self.user_lineup = next;
        Ok(())
    }

    /// Restore engine auto-selection for the user's starting XI.
    pub fn auto_pick_user_lineup(&mut self) {
        self.user_lineup.clear();
    }

    fn tactics_for_club(&self, club_id: ClubId) -> Tactics {
        if club_id == self.user_club_id {
            return self.user_tactics;
        }
        let formation = Formation::ALL[(club_id as usize) % Formation::ALL.len()];
        Tactics::with_formation(formation)
    }

    fn commit_match(
        &mut self,
        played: PlayedFixture,
        player_index: &HashMap<PlayerId, usize>,
        report: &mut DayReport,
    ) -> Result<Vec<PlayerMatchRating>, CareerError> {
        let fixture = self
            .world
            .fixtures
            .get_mut(played.fixture_index)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("missing fixture {}", played.fixture_id))
            })?;
        if fixture.result.is_some() {
            return Err(CareerError::InvalidState(format!(
                "fixture {} was committed twice",
                played.fixture_id
            )));
        }
        let result = MatchResult {
            home_goals: played.report.home_goals,
            away_goals: played.report.away_goals,
        };
        fixture.result = Some(result);

        if let Some(table) = self.tables.get_mut(&played.league_id) {
            table.apply_result(
                played.home_club_id,
                played.away_club_id,
                result.home_goals,
                result.away_goals,
            );
        }

        self.matches_played = self.matches_played.saturating_add(1);
        self.goals_scored = self
            .goals_scored
            .saturating_add(played.report.total_goals().into());
        self.season_matches = self.season_matches.saturating_add(1);
        self.season_goals = self
            .season_goals
            .saturating_add(played.report.total_goals().into());
        match played.report.winner() {
            Some(TeamSide::Home) => {
                self.home_wins = self.home_wins.saturating_add(1);
                self.season_home_wins = self.season_home_wins.saturating_add(1);
            }
            Some(TeamSide::Away) => {
                self.away_wins = self.away_wins.saturating_add(1);
                self.season_away_wins = self.season_away_wins.saturating_add(1);
            }
            None => {
                self.draws = self.draws.saturating_add(1);
                self.season_draws = self.season_draws.saturating_add(1);
            }
        }
        report.matches_played = report.matches_played.saturating_add(1);
        report.goals_scored = report
            .goals_scored
            .saturating_add(played.report.total_goals().into());

        let ratings = rate_match(&played.report, &played.home_team, &played.away_team);
        let debuts = self.detect_debuts(&played, &ratings);
        record_match_stats(&mut self.player_stats, &ratings);
        self.apply_match_fitness(&ratings, player_index);
        if self.apply_match_injuries(&played, player_index, report) {
            report.injury_to_starter = true;
        }
        // One debut story per day is enough; a wall of teenagers would stop
        // being a treat and start being a spreadsheet.
        if !report
            .new_inbox
            .iter()
            .any(|item| item.kind == InboxKind::WonderkidDebut)
        {
            if let Some(debut) = debuts.into_iter().next() {
                self.add_wonderkid_debut(debut, report);
            }
        }

        Ok(ratings)
    }

    fn apply_match_fitness(
        &mut self,
        ratings: &[PlayerMatchRating],
        player_index: &HashMap<PlayerId, usize>,
    ) {
        for rating in ratings {
            let Some(index) = player_index.get(&rating.player_id) else {
                continue;
            };
            let player = &mut self.world.players[*index];
            let stamina = u16::from(player.attributes.stamina);
            let load = 20 + (20u16.saturating_sub(stamina));
            let fatigue = ((u32::from(load) * u32::from(rating.minutes)) / 90) as u8;
            player.fitness = player.fitness.saturating_sub(fatigue);

            // Form is a gentle 1–20 moving average of recent match ratings.
            let target = (rating.rating * 2.0).round().clamp(1.0, 20.0) as u16;
            player.form = ((u16::from(player.form) * 4 + target) / 5).clamp(1, 20) as u8;
        }
    }

    fn apply_match_injuries(
        &mut self,
        played: &PlayedFixture,
        player_index: &HashMap<PlayerId, usize>,
        report: &mut DayReport,
    ) -> bool {
        let mut injured_starter = false;
        for event in &played.report.events {
            let MatchEvent::Injury {
                ctx,
                player,
                severity,
            } = event
            else {
                continue;
            };
            let Some(side) = ctx.side else {
                continue;
            };
            let (club_id, team, is_user_side) = match side {
                TeamSide::Home => (
                    played.home_club_id,
                    &played.home_team,
                    played.home_club_id == self.user_club_id,
                ),
                TeamSide::Away => (
                    played.away_club_id,
                    &played.away_team,
                    played.away_club_id == self.user_club_id,
                ),
            };
            let user_starter = is_user_side && team.starters.contains(player);
            if self.record_injury(
                *player,
                club_id,
                *severity,
                match severity {
                    InjurySeverity::Knock => KNOCK_DAYS,
                    InjurySeverity::Minor => MINOR_DAYS,
                    InjurySeverity::Serious => SERIOUS_DAYS,
                },
                Some(played.fixture_id),
                player_index,
                user_starter,
                club_id == self.user_club_id,
                report,
            ) && user_starter
            {
                injured_starter = true;
            }
        }
        injured_starter
    }

    fn detect_debuts(&self, played: &PlayedFixture, ratings: &[PlayerMatchRating]) -> Vec<Debut> {
        let mut debuts = Vec::new();
        if played.league_id != self.user_league_id() {
            return debuts;
        }
        for rating in ratings {
            let Some(player) = self.world.player(rating.player_id) else {
                continue;
            };
            let first_appearance = self
                .player_stats
                .get(&rating.player_id)
                .is_none_or(|stats| stats.apps == 0);
            if !first_appearance || player.age > 19 || player.hidden.potential < 165 {
                continue;
            }
            let story_player = player.archetype == PlayerArchetype::Wonderkid
                || player.archetype == PlayerArchetype::AcademyGraduate
                || player.hidden.potential >= 175;
            if !story_player {
                continue;
            }
            debuts.push(Debut {
                player_id: rating.player_id,
                club_id: rating.club_id,
                age: player.age,
                potential: player.hidden.potential,
                rating: rating.rating,
                started: rating.started,
                fixture_id: played.fixture_id,
                score: if rating.club_id == played.home_club_id {
                    (played.report.home_goals, played.report.away_goals)
                } else {
                    (played.report.away_goals, played.report.home_goals)
                },
            });
            if debuts.len() >= 2 {
                break;
            }
        }
        debuts
    }

    // ----- Daily recovery, injuries, and gossip ---------------------------

    fn recover_players(&mut self) {
        for player in &mut self.world.players {
            let recovery = 3 + player.attributes.stamina / 3;
            player.fitness = player.fitness.saturating_add(recovery).min(100);
        }

        for injury in self.injuries.values_mut() {
            injury.days_remaining = injury.days_remaining.saturating_sub(1);
        }
        self.injuries.retain(|_, injury| injury.days_remaining > 0);
    }

    fn maybe_training_injury(&mut self, report: &mut DayReport) {
        if !self.rng.chance(1) {
            return;
        }
        let Ok(team) = self.build_team(self.user_club_id) else {
            return;
        };
        let candidates: Vec<PlayerId> = team
            .starters
            .iter()
            .copied()
            .filter(|player_id| !self.injuries.contains_key(player_id))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let player_id = candidates[self.rng.range_usize(0, candidates.len() - 1)];
        let roll = self.rng.range_u8(0, 99);
        let severity = if roll < 5 {
            InjurySeverity::Serious
        } else if roll < 30 {
            InjurySeverity::Minor
        } else {
            InjurySeverity::Knock
        };
        let days = match severity {
            InjurySeverity::Knock => TRAINING_KNOCK_DAYS,
            InjurySeverity::Minor => TRAINING_MINOR_DAYS,
            InjurySeverity::Serious => TRAINING_SERIOUS_DAYS,
        };
        let player_index: HashMap<PlayerId, usize> = self
            .world
            .players
            .iter()
            .enumerate()
            .map(|(index, player)| (player.id, index))
            .collect();
        if self.record_injury(
            player_id,
            self.user_club_id,
            severity,
            days,
            None,
            &player_index,
            true,
            true,
            report,
        ) {
            report.injury_to_starter = true;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn record_injury(
        &mut self,
        player_id: PlayerId,
        club_id: ClubId,
        severity: InjurySeverity,
        days: u16,
        fixture_id: Option<FixtureId>,
        player_index: &HashMap<PlayerId, usize>,
        user_starter: bool,
        notify: bool,
        report: &mut DayReport,
    ) -> bool {
        let player_name = self.world.player(player_id).map_or_else(
            || format!("Player {player_id}"),
            |player| player.name.clone(),
        );
        let club_name = self
            .world
            .club(club_id)
            .map_or_else(|| format!("Club {club_id}"), |club| club.name.clone());

        self.injuries
            .entry(player_id)
            .and_modify(|injury| {
                injury.days_remaining = injury.days_remaining.max(days);
                injury.severity = injury.severity.max(severity);
                injury.occurred_on = self.date;
            })
            .or_insert(InjuryStatus {
                player_id,
                club_id,
                severity,
                days_remaining: days,
                occurred_on: self.date,
            });

        if let Some(index) = player_index.get(&player_id) {
            let player = &mut self.world.players[*index];
            player.fitness = player.fitness.min(55);
        }

        if notify {
            let mut entities = vec![
                InboxEntity::player(player_id, player_name.clone()),
                InboxEntity::club(club_id, club_name.clone()),
            ];
            if let Some(fixture_id) = fixture_id {
                entities.push(InboxEntity::match_item(
                    fixture_id,
                    "Match report".to_string(),
                ));
            }
            let second_line = if user_starter {
                "He was in your starting XI.".to_string()
            } else {
                "The squad loses another body.".to_string()
            };
            self.push_inbox(
                report,
                InboxKind::InjuryReport,
                format!("Injury: {player_name} ({club_name})"),
                vec![
                    format!("{} — out for {days} days.", severity.label()),
                    second_line,
                ],
                entities,
            );
        }
        user_starter
    }

    fn maybe_transfer_offer(&mut self, report: &mut DayReport) -> bool {
        if !self.rng.chance(3) {
            return false;
        }

        let squad: Vec<PlayerId> = self
            .world
            .players
            .iter()
            .filter(|player| player.club_id == Some(self.user_club_id))
            .filter(|player| !self.injuries.contains_key(&player.id))
            .filter(|player| {
                !self
                    .transfer_offers
                    .iter()
                    .any(|offer| offer.player_id == player.id && offer.is_active_on(self.date))
            })
            .map(|player| player.id)
            .collect();
        if squad.is_empty() {
            return false;
        }
        let player_id = squad[self.rng.range_usize(0, squad.len() - 1)];
        let Some(player) = self.world.player(player_id) else {
            return false;
        };
        let player_name = player.name.clone();
        let current_ability = player.hidden.current_ability;
        let age = player.age;

        let bidders: Vec<(ClubId, String)> = self
            .world
            .clubs
            .iter()
            .filter(|club| club.id != self.user_club_id)
            .map(|club| (club.id, club.name.clone()))
            .collect();
        if bidders.is_empty() {
            return false;
        }
        let (bidder_id, bidder_name) = bidders[self.rng.range_usize(0, bidders.len() - 1)].clone();
        let fee = offer_fee(current_ability, age);
        let offer_id = self.next_transfer_offer_id;
        self.next_transfer_offer_id = self.next_transfer_offer_id.saturating_add(1);
        let expires_on = self.date.add_days(7);
        self.transfer_offers.push(TransferOffer {
            id: offer_id,
            player_id,
            from_club_id: bidder_id,
            to_club_id: self.user_club_id,
            fee,
            received_on: self.date,
            expires_on,
        });

        self.push_inbox(
            report,
            InboxKind::TransferBid,
            format!("Bid received: {player_name}"),
            vec![
                format!("{bidder_name} have bid {} for {player_name}.", money(fee)),
                format!("The offer expires on {expires_on}."),
            ],
            vec![
                InboxEntity::player(player_id, player_name),
                InboxEntity::club(bidder_id, bidder_name),
                InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
            ],
        );
        true
    }

    // ----- News -----------------------------------------------------------

    fn push_inbox(
        &mut self,
        report: &mut DayReport,
        kind: InboxKind,
        headline: impl Into<String>,
        body: Vec<String>,
        entities: Vec<InboxEntity>,
    ) {
        let item = InboxItem::new(
            self.next_inbox_id,
            self.date,
            kind,
            headline,
            body,
            entities,
        );
        self.next_inbox_id = self.next_inbox_id.saturating_add(1);
        self.inbox.push(item.clone());
        if self.inbox.len() > MAX_INBOX_ITEMS {
            let overflow = self.inbox.len() - MAX_INBOX_ITEMS;
            self.inbox.drain(0..overflow);
        }
        report.new_inbox.push(item);
    }

    fn add_user_match_report(
        &mut self,
        fixture_id: FixtureId,
        match_report: &MatchReport,
        ratings: &[PlayerMatchRating],
        summary: &MatchSummary,
        report: &mut DayReport,
    ) {
        let scorers: Vec<String> = match_report
            .events
            .iter()
            .filter_map(|event| match event {
                MatchEvent::Goal { ctx, scorer, .. } => {
                    Some(format!("{} {}'", self.player_name(*scorer), ctx.minute))
                }
                _ => None,
            })
            .collect();

        // A striker's brace reads better than a wall of timestamps.
        let scorer_line = match scorers.len() {
            0 => "A goalless afternoon; clear chances were scarce.".to_string(),
            1 => format!("Scorer: {}.", scorers[0]),
            2 => format!("Scorers: {}, {}.", scorers[0], scorers[1]),
            _ => format!("Scorers: {}, {}, {}.", scorers[0], scorers[1], scorers[2]),
        };

        let top = ratings
            .iter()
            .max_by(|first, second| {
                first
                    .rating
                    .partial_cmp(&second.rating)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .copied();
        let position = self
            .user_position()
            .map_or_else(|| "unplaced".to_string(), ordinal);
        let second_line = match top {
            Some(top) => format!(
                "Star man: {} ({:.1}) · {position} in the league.",
                self.player_name(top.player_id),
                top.rating
            ),
            None => format!("The table has you {position}."),
        };

        let mut entities = vec![
            InboxEntity::match_item(fixture_id, summary.scoreline()),
            InboxEntity::club(summary.home_club_id, summary.home_name.clone()),
            InboxEntity::club(summary.away_club_id, summary.away_name.clone()),
        ];
        if let Some(top) = top {
            entities.push(InboxEntity::player(
                top.player_id,
                self.player_name(top.player_id),
            ));
        }
        self.push_inbox(
            report,
            InboxKind::MatchReport,
            summary.scoreline(),
            vec![scorer_line, second_line],
            entities,
        );
    }

    fn add_league_roundup(&mut self, summary: &MatchSummary, report: &mut DayReport) {
        let league_id = summary.league_id;
        let mut results: Vec<(FixtureId, u8, String)> = self
            .world
            .fixtures
            .iter()
            .filter(|fixture| {
                fixture.league_id == league_id
                    && fixture.date == self.date
                    && fixture.result.is_some()
            })
            .map(|fixture| {
                let result = fixture.result.expect("filtered to played results");
                let home = self
                    .world
                    .club(fixture.home_club_id)
                    .map_or("HOM".to_string(), |club| club.short_name.clone());
                let away = self
                    .world
                    .club(fixture.away_club_id)
                    .map_or("AWY".to_string(), |club| club.short_name.clone());
                (
                    fixture.id,
                    result.home_goals + result.away_goals,
                    format!("{home} {}-{} {away}", result.home_goals, result.away_goals),
                )
            })
            .collect();
        if results.is_empty() {
            return;
        }
        results
            .sort_by(|first, second| second.1.cmp(&first.1).then_with(|| first.0.cmp(&second.0)));
        let picked: Vec<&str> = results
            .iter()
            .take(3)
            .map(|(_, _, text)| text.as_str())
            .collect();
        let line = format!("Results: {}.", picked.join(" · "));
        let league = self
            .world
            .league(league_id)
            .map_or("League".to_string(), |league| league.name.clone());
        let line_two = self
            .tables
            .get(&league_id)
            .and_then(|table| table.leader())
            .map_or_else(
                || "The table is still blank.".to_string(),
                |leader| {
                    let user_position = self
                        .user_position()
                        .map_or_else(|| "—".to_string(), ordinal);
                    format!(
                        "Leaders: {} {} pts · You are {user_position}.",
                        leader.club_name, leader.points
                    )
                },
            );
        let mut entities = Vec::new();
        if let Some(leader) = self.tables.get(&league_id).and_then(|table| table.leader()) {
            entities.push(InboxEntity::club(leader.club_id, leader.club_name.clone()));
        }
        entities.push(InboxEntity::club(
            self.user_club_id,
            self.user_club().name.clone(),
        ));
        if let Some((fixture_id, _, _)) = results.first() {
            entities.push(InboxEntity::match_item(*fixture_id, "Match report"));
        }
        self.push_inbox(
            report,
            InboxKind::LeagueRoundup,
            format!("{league} — matchday {}", summary.matchday),
            vec![line, line_two],
            entities,
        );
    }

    fn add_board_update(&mut self, report: &mut DayReport) {
        let Some(row) = self.user_table().row(self.user_club_id).cloned() else {
            return;
        };
        let league_name = self.user_league().name.clone();
        let team_count = self.user_table().rows.len();
        let mood = if row.played == 0 {
            "The board is patient. Build something worth watching.".to_string()
        } else if row.position <= 5 {
            "The board is delighted with the push at the top.".to_string()
        } else if row.position <= 12 {
            "The board is satisfied with a solid mid-table base.".to_string()
        } else {
            "The board wants a reaction before the table gets ugly.".to_string()
        };
        let first = if row.played == 0 {
            format!("{league_name}: the season is about to begin.")
        } else {
            format!(
                "{league_name}: {} of {team_count} after {} games, {} pts.",
                row.position, row.played, row.points
            )
        };
        let month_label = format!("{} {}", self.date.month_name(), self.date.year());
        self.push_inbox(
            report,
            InboxKind::BoardUpdate,
            format!("Board update — {month_label}"),
            vec![first, mood],
            vec![InboxEntity::club(row.club_id, row.club_name)],
        );
    }

    fn add_wonderkid_debut(&mut self, debut: Debut, report: &mut DayReport) {
        let player_name = self.player_name(debut.player_id);
        let club_name = self
            .world
            .club(debut.club_id)
            .map_or_else(|| "his club".to_string(), |club| club.name.clone());
        let outcome = if debut.score.0 > debut.score.1 {
            "win"
        } else if debut.score.0 < debut.score.1 {
            "defeat"
        } else {
            "draw"
        };
        let entry = if debut.started {
            format!("At {} he started for {club_name}", debut.age)
        } else {
            format!("At {} he came off the bench for {club_name}", debut.age)
        };
        self.push_inbox(
            report,
            InboxKind::WonderkidDebut,
            format!("Wonderkid debut: {player_name}"),
            vec![
                format!(
                    "{entry} in a {}-{} {outcome}.",
                    debut.score.0, debut.score.1
                ),
                format!(
                    "Rated {:.1}/10 on debut. Potential: {}.",
                    debut.rating, debut.potential
                ),
            ],
            vec![
                InboxEntity::player(debut.player_id, player_name),
                InboxEntity::club(debut.club_id, club_name),
                InboxEntity::match_item(debut.fixture_id, "Match report"),
            ],
        );
    }

    // ----- Season rollover -------------------------------------------------

    fn should_rollover_season(&self) -> bool {
        self.date.month() == 7
            && self.date.day() == 1
            && self.date.year() == self.season_start_year.saturating_add(1)
    }

    fn rollover_season(&mut self, report: &mut DayReport) -> Result<(), CareerError> {
        let summary = self.build_season_summary();
        if summary.matches > 0 {
            self.add_season_review(&summary, report);
            self.season_summaries.push(summary);
        }

        self.season_start_year = self.season_start_year.saturating_add(1);
        self.generate_next_season_fixtures()?;
        let season_label = self.season_label();
        self.tables = build_tables(&self.world, &season_label);
        self.player_stats.clear();
        self.season_matches = 0;
        self.season_goals = 0;
        self.season_home_wins = 0;
        self.season_draws = 0;
        self.season_away_wins = 0;
        for player in &mut self.world.players {
            player.fitness = player.fitness.max(90);
            player.form = 10;
        }
        self.transfer_offers
            .retain(|offer| offer.is_active_on(self.date));
        report.season_changed = true;
        Ok(())
    }

    fn build_season_summary(&self) -> SeasonSummary {
        let top_points = self
            .tables
            .values()
            .filter_map(|table| table.leader().map(|row| row.points))
            .max()
            .unwrap_or(0);
        let bottom_points = self
            .tables
            .values()
            .filter_map(|table| table.rows.last().map(|row| row.points))
            .min()
            .unwrap_or(0);
        let user_row = self.user_table().row(self.user_club_id);
        SeasonSummary {
            season_label: self.season_label(),
            season_start_year: self.season_start_year,
            matches: self.season_matches,
            goals: self.season_goals,
            home_wins: self.season_home_wins,
            draws: self.season_draws,
            away_wins: self.season_away_wins,
            top_points,
            bottom_points,
            user_position: user_row.map_or(0, |row| row.position),
            user_points: user_row.map_or(0, |row| row.points),
            top_scorer: self.top_scorers(usize::MAX).into_iter().find(|scorer| {
                self.world
                    .player(scorer.player_id)
                    .and_then(|player| player.club_id)
                    == Some(self.user_club_id)
            }),
        }
    }

    fn add_season_review(&mut self, summary: &SeasonSummary, report: &mut DayReport) {
        let club_name = self.user_club().name.clone();
        let league_name = self.user_league().name.clone();
        let first = format!(
            "{club_name} finished {} in the {league_name} with {} pts.",
            ordinal(summary.user_position),
            summary.user_points
        );
        let second = match &summary.top_scorer {
            Some(scorer) => format!(
                "Top scorer: {} ({} goals).",
                scorer.player_name, scorer.goals
            ),
            None => "No goals were scored. A season to forget.".to_string(),
        };
        let mut entities = vec![InboxEntity::club(self.user_club_id, club_name)];
        if let Some(scorer) = &summary.top_scorer {
            entities.push(InboxEntity::player(
                scorer.player_id,
                scorer.player_name.clone(),
            ));
        }
        self.push_inbox(
            report,
            InboxKind::SeasonReview,
            format!("Season review — {}", summary.season_label),
            vec![first, second],
            entities,
        );
    }

    fn generate_next_season_fixtures(&mut self) -> Result<(), CareerError> {
        let mut next_fixture_id = self
            .world
            .fixtures
            .iter()
            .map(|fixture| fixture.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let kickoff = GameDate::new(self.season_start_year, 8, 9)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        let leagues: Vec<LeagueId> = self.world.leagues.iter().map(|league| league.id).collect();

        for league_id in leagues {
            let mut teams: Vec<ClubId> = self
                .world
                .clubs
                .iter()
                .filter(|club| club.league_id == league_id)
                .map(|club| club.id)
                .collect();
            teams.sort_unstable();
            let rounds = berger_schedule(&teams)
                .map_err(|error| CareerError::InvalidState(error.to_string()))?;
            for round in rounds {
                let date = kickoff.add_days(u32::from(round.matchday - 1) * 7);
                for scheduled in round.matches {
                    self.world.fixtures.push(Fixture {
                        id: next_fixture_id,
                        league_id,
                        season_start_year: self.season_start_year,
                        matchday: round.matchday,
                        date,
                        home_club_id: scheduled.home,
                        away_club_id: scheduled.away,
                        result: None,
                    });
                    next_fixture_id = next_fixture_id.saturating_add(1);
                }
            }
        }
        Ok(())
    }

    // ----- Helpers and validation -----------------------------------------

    pub fn match_summary(&self, fixture_id: FixtureId) -> Option<MatchSummary> {
        let fixture = self
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.id == fixture_id)?;
        let result = fixture.result?;
        let league = self.world.league(fixture.league_id);
        Some(MatchSummary {
            fixture_id: fixture.id,
            date: fixture.date,
            league_id: fixture.league_id,
            league_name: league.map_or_else(|| "League".to_string(), |league| league.name.clone()),
            matchday: fixture.matchday,
            home_club_id: fixture.home_club_id,
            home_name: self.club_name(fixture.home_club_id),
            away_club_id: fixture.away_club_id,
            away_name: self.club_name(fixture.away_club_id),
            home_goals: result.home_goals,
            away_goals: result.away_goals,
        })
    }

    fn club_name(&self, club_id: ClubId) -> String {
        self.world
            .club(club_id)
            .map_or_else(|| format!("Club {club_id}"), |club| club.name.clone())
    }

    fn player_name(&self, player_id: PlayerId) -> String {
        self.world.player(player_id).map_or_else(
            || format!("Player {player_id}"),
            |player| player.name.clone(),
        )
    }

    /// Assert saved state is internally consistent before it drives a UI.
    pub fn validate(&self) -> Result<(), CareerError> {
        if self.format_version != CAREER_FORMAT_VERSION {
            return Err(CareerError::InvalidState(format!(
                "save format version {} is not {}",
                self.format_version, CAREER_FORMAT_VERSION
            )));
        }
        if self.manager_name.trim().is_empty() {
            return Err(CareerError::InvalidManagerName);
        }
        self.world
            .validate()
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        if self.world.club(self.user_club_id).is_none() {
            return Err(CareerError::UnknownClub {
                club_id: self.user_club_id,
            });
        }
        if !self.user_lineup.is_empty() {
            if self.user_lineup.len() != 11 {
                return Err(CareerError::InvalidState(format!(
                    "the user starting XI has {} players",
                    self.user_lineup.len()
                )));
            }
            let mut lineup = HashSet::new();
            for player_id in &self.user_lineup {
                if !lineup.insert(*player_id) {
                    return Err(CareerError::InvalidState(format!(
                        "the user starting XI repeats player {player_id}"
                    )));
                }
                let player = self.world.player(*player_id).ok_or_else(|| {
                    CareerError::InvalidState(format!(
                        "the user starting XI references missing player {player_id}"
                    ))
                })?;
                if player.club_id != Some(self.user_club_id) {
                    return Err(CareerError::InvalidState(format!(
                        "player {player_id} in the user starting XI belongs to another club"
                    )));
                }
            }
        }
        if self.tables.len() != self.world.leagues.len() {
            return Err(CareerError::InvalidState(format!(
                "{} league tables for {} leagues",
                self.tables.len(),
                self.world.leagues.len()
            )));
        }
        for league in &self.world.leagues {
            let table = self.tables.get(&league.id).ok_or_else(|| {
                CareerError::InvalidState(format!("missing table for league {}", league.id))
            })?;
            table.validate().map_err(CareerError::InvalidState)?;
            let club_count = self
                .world
                .clubs
                .iter()
                .filter(|club| club.league_id == league.id)
                .count();
            if table.rows.len() != club_count {
                return Err(CareerError::InvalidState(format!(
                    "league {} table has {} rows for {} clubs",
                    league.id,
                    table.rows.len(),
                    club_count
                )));
            }
            if table.season_label.is_empty() {
                return Err(CareerError::InvalidState(format!(
                    "league {} table has no season label",
                    league.id
                )));
            }
        }

        for stats in self.player_stats.values() {
            if !stats.rating_total.is_finite() || !stats.average_rating().is_finite() {
                return Err(CareerError::InvalidState(format!(
                    "player {} has a non-finite rating",
                    stats.player_id
                )));
            }
            if stats.apps == 0 || stats.minutes == 0 {
                return Err(CareerError::InvalidState(format!(
                    "player {} has stats but no appearance",
                    stats.player_id
                )));
            }
            if stats.starts > stats.apps {
                return Err(CareerError::InvalidState(format!(
                    "player {} has more starts than appearances",
                    stats.player_id
                )));
            }
            if stats.rating_count > 0 {
                let average = stats.average_rating();
                if !(1.0..=10.0).contains(&average) {
                    return Err(CareerError::InvalidState(format!(
                        "player {} average rating {average} is outside 1.0..=10.0",
                        stats.player_id
                    )));
                }
            }
        }

        for item in &self.inbox {
            item.validate().map_err(CareerError::InvalidState)?;
            if item.id >= self.next_inbox_id {
                return Err(CareerError::InvalidState(format!(
                    "inbox item {} is newer than the next id",
                    item.id
                )));
            }
        }
        for injury in self.injuries.values() {
            if injury.days_remaining == 0 {
                return Err(CareerError::InvalidState(format!(
                    "player {} has a zero-day injury",
                    injury.player_id
                )));
            }
        }
        for offer in &self.transfer_offers {
            if offer.fee <= 0 || offer.player_id == 0 {
                return Err(CareerError::InvalidState(format!(
                    "transfer offer {} is malformed",
                    offer.id
                )));
            }
        }
        if let Some(last) = self.season_summaries.last() {
            if last.season_start_year >= self.season_start_year {
                return Err(CareerError::InvalidState(
                    "a completed season summary is not in the past".to_string(),
                ));
            }
        }

        Ok(())
    }
}

struct PlayedFixture {
    fixture_index: usize,
    fixture_id: FixtureId,
    league_id: LeagueId,
    home_club_id: ClubId,
    away_club_id: ClubId,
    report: MatchReport,
    home_team: MatchTeam,
    away_team: MatchTeam,
}

struct Debut {
    player_id: PlayerId,
    club_id: ClubId,
    age: u8,
    potential: u8,
    rating: f64,
    started: bool,
    fixture_id: FixtureId,
    score: (u8, u8),
}

fn build_tables(world: &World, season_label: &str) -> BTreeMap<LeagueId, LeagueTable> {
    world
        .leagues
        .iter()
        .filter_map(|league| {
            LeagueTable::new(world, league.id, season_label).map(|table| (league.id, table))
        })
        .collect()
}

fn match_seed(seed: u64, fixture_id: FixtureId, season_start_year: u16) -> u64 {
    let mut value = seed
        ^ u64::from(fixture_id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(season_start_year).wrapping_mul(0xD6E8_FEB8_6659_FD93);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn offer_fee(current_ability: u8, age: u8) -> i64 {
    let base = f64::from(current_ability) * f64::from(current_ability) * 450.0;
    let age_factor = match age {
        0..=23 => 1.35,
        24..=28 => 1.0,
        29..=32 => 0.72,
        _ => 0.45,
    };
    (base * age_factor).max(100_000.0) as i64
}

fn money(amount: i64) -> String {
    if amount >= 1_000_000 {
        format!("£{:.1}M", amount as f64 / 1_000_000.0)
    } else if amount >= 1_000 {
        format!("£{}K", amount / 1_000)
    } else {
        format!("£{amount}")
    }
}

fn ordinal(value: u16) -> String {
    let suffix = match value % 100 {
        11..=13 => "th",
        _ => match value % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    };
    format!("{value}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn advance_until_user_match(game: &mut Game) -> AdvanceReport {
        for _ in 0..20 {
            let report = game.advance_day().expect("continue");
            if report.stop == Some(StopReason::UserMatch) {
                return report;
            }
        }
        panic!("no user matchday within twenty Continue clicks");
    }

    fn advance_to_pending_match(game: &mut Game) -> AdvanceReport {
        for _ in 0..20 {
            let report = game.advance_to_matchday().expect("continue to matchday");
            if report.stop == Some(StopReason::UserMatch) && game.pending_user_fixture().is_some() {
                return report;
            }
        }
        panic!("no pending user matchday within twenty Continue clicks");
    }

    #[test]
    fn a_new_game_has_a_full_world_and_empty_tables() {
        let game = game();
        assert_eq!(game.date.to_iso(), "2025-07-01");
        assert_eq!(game.season_label(), "2025/26");
        assert_eq!(game.phase(), SeasonPhase::PreSeason);
        assert_eq!(game.tables.len(), game.world.leagues.len());
        assert_eq!(game.user_table().rows.len(), 20);
        assert!(game.inbox.is_empty());
        game.validate().expect("new game is valid");
    }

    #[test]
    fn continue_stops_at_the_month_end_then_the_user_match() {
        let mut game = game();

        let first = game.advance_day().expect("continue");
        assert_eq!(first.stop, Some(StopReason::MonthEnd));
        assert_eq!(first.to.to_iso(), "2025-08-01");
        assert_eq!(first.days_advanced, 31);
        assert_eq!(game.inbox.len(), 1);
        assert_eq!(game.inbox[0].kind, InboxKind::BoardUpdate);

        let second = advance_until_user_match(&mut game);
        assert_eq!(second.stop, Some(StopReason::UserMatch));
        assert_eq!(second.to.to_iso(), "2025-08-09");
        let summary = second.user_match.expect("user match summary");
        assert_eq!(summary.date.to_iso(), "2025-08-09");
        assert_eq!(game.matches_played, 60);
        assert!(game.player_stats.len() >= 22);
        for stats in game.player_stats.values() {
            assert!(stats.rating_total.is_finite());
            assert!(stats.average_rating() >= 1.0);
            assert!(stats.average_rating() <= 10.0);
        }
        let played_in_user_league = game
            .world
            .fixtures
            .iter()
            .filter(|fixture| fixture.date.to_iso() == "2025-08-09" && fixture.result.is_some())
            .count();
        assert_eq!(played_in_user_league, 60);
        game.validate().expect("advanced game is valid");
    }

    #[test]
    fn live_matchday_defers_the_user_fixture_but_still_plays_the_round() {
        let mut game = game();
        let report = advance_to_pending_match(&mut game);
        assert_eq!(report.to.to_iso(), "2025-08-09");
        assert_eq!(report.stop, Some(StopReason::UserMatch));
        assert!(
            report.user_match.is_none(),
            "the user fixture is still open"
        );

        let fixture_id = game.pending_user_fixture().expect("pending fixture").id;
        assert!(game.live_match_available(fixture_id));
        let played_that_day = game
            .world
            .fixtures
            .iter()
            .filter(|fixture| fixture.date.to_iso() == "2025-08-09" && fixture.result.is_some())
            .count();
        assert_eq!(played_that_day, 59, "background matches are committed");

        let again = game.advance_to_matchday().expect("already pending");
        assert_eq!(again.days_advanced, 0);
        assert_eq!(again.stop, Some(StopReason::UserMatch));

        let setup = game.live_match_setup(fixture_id).expect("live match setup");
        assert!(setup.user_side == TeamSide::Home || setup.user_side == TeamSide::Away);
        assert_eq!(setup.fixture_id, fixture_id);
    }

    #[test]
    fn live_and_instant_matches_produce_the_same_result() {
        let mut live = game();
        let mut instant = game();

        let instant_report = advance_until_user_match(&mut instant);
        let _pending = advance_to_pending_match(&mut live);
        let fixture_id = live.pending_user_fixture().expect("pending fixture").id;
        let setup = live.live_match_setup(fixture_id).expect("live match setup");
        let report = simulate_match(setup.config.clone()).expect("live match simulates");
        let day = live
            .commit_live_match(
                fixture_id,
                report.clone(),
                setup.config.home.clone(),
                setup.config.away.clone(),
                Some(live.user_tactics),
            )
            .expect("live match commits");

        let instant_summary = instant_report.user_match.expect("instant user match");
        let live_summary = day.user_match.expect("live user match");
        assert_eq!(live_summary.home_goals, instant_summary.home_goals);
        assert_eq!(live_summary.away_goals, instant_summary.away_goals);
        assert_eq!(
            report.score(),
            (instant_summary.home_goals, instant_summary.away_goals)
        );
        assert_eq!(live.matches_played, instant.matches_played);
        assert_eq!(live.date, instant.date);
        assert_eq!(live.tables, instant.tables);
        assert_eq!(live.player_stats, instant.player_stats);
        assert_eq!(
            live.world
                .fixtures
                .iter()
                .map(|fixture| fixture.result)
                .collect::<Vec<_>>(),
            instant
                .world
                .fixtures
                .iter()
                .map(|fixture| fixture.result)
                .collect::<Vec<_>>()
        );
        assert!(live.pending_user_fixture().is_none());
        live.validate().expect("live-committed game is valid");
    }

    #[test]
    fn background_fixtures_update_every_league_table() {
        let mut game = game();
        // Reach the first matchday, then assert all six 20-club divisions moved.
        let _ = advance_until_user_match(&mut game);
        for league in &game.world.leagues {
            let table = game.league_table(league.id).expect("table");
            let played: u16 = table.rows.iter().map(|row| row.played).sum();
            assert_eq!(played, 20, "league {} should play 10 matches", league.id);
            table.validate().expect("table arithmetic");
        }
    }

    #[test]
    fn inbox_items_are_short_and_link_to_entities() {
        let mut game = game();
        let _ = advance_until_user_match(&mut game);
        assert!(!game.inbox.is_empty());
        for item in &game.inbox {
            item.validate().expect("short news");
            assert!(!item.entities.is_empty());
            for entity in &item.entities {
                assert!(entity.id > 0);
                assert!(!entity.label.trim().is_empty());
            }
        }
    }

    #[test]
    fn season_rollover_creates_next_seasons_fixtures() {
        let mut game = game();
        game.advance_days(365).expect("one full year");
        assert_eq!(game.season_start_year, 2026);
        assert_eq!(game.season_label(), "2026/27");
        assert_eq!(game.season_summaries.len(), 1);
        assert!(game
            .world
            .fixtures
            .iter()
            .any(|fixture| { fixture.season_start_year == 2026 && fixture.result.is_none() }));
        let table = game.user_table();
        assert!(table.rows.iter().all(|row| row.played == 0));
        assert!(game.player_stats.is_empty());
        game.validate().expect("rolled-over game is valid");
    }

    #[test]
    fn five_seasons_produce_healthy_tables_and_ratings() {
        let mut game = game();
        let mut checked_seasons = 0;
        let mut days = 0u32;
        let mut transfer_stops = 0;
        let mut injury_stops = 0;
        let mut matchday_stops = 0;
        let mut month_stops = 0;
        while game.season_summaries.len() < 5 {
            let report = game.advance_day().expect("continue");
            days = days.saturating_add(report.days_advanced);
            assert!(days < 2_500, "five seasons should finish within budget");
            match report.stop {
                Some(StopReason::UserMatch) => matchday_stops += 1,
                Some(StopReason::InjuryToStarter) => injury_stops += 1,
                Some(StopReason::TransferOffer) => transfer_stops += 1,
                Some(StopReason::MonthEnd) => month_stops += 1,
                Some(StopReason::SeasonEnd) => {}
                None => panic!("Continue stalled without a stop"),
            }
            if game.season_summaries.len() > checked_seasons {
                checked_seasons = game.season_summaries.len();
                game.validate().expect("season checkpoint is valid");
                for stats in game.player_stats.values() {
                    if stats.rating_count > 0 {
                        let average = stats.average_rating();
                        assert!(
                            average.is_finite() && (1.0..=10.0).contains(&average),
                            "rating {average} outside 1.0..=10.0"
                        );
                    }
                }
            }
        }
        game.validate().expect("final season checkpoint is valid");
        assert_eq!(game.season_summaries.len(), 5);
        assert!(matchday_stops >= 5 * 30);
        assert!(month_stops >= 5 * 8);
        assert!(injury_stops > 0, "no injury stops across five seasons");
        assert!(transfer_stops > 0, "no transfer stops across five seasons");
        for summary in &game.season_summaries {
            assert!(summary.matches > 2_000, "{} matches", summary.matches);
            let average = f64::from(summary.goals) / f64::from(summary.matches);
            assert!((1.8..=3.6).contains(&average), "goals {average}");
            assert!(
                summary.top_points >= 50,
                "top points {}",
                summary.top_points
            );
            assert!(
                summary.bottom_points < 50,
                "bottom points {}",
                summary.bottom_points
            );
            assert!(summary.top_points > summary.bottom_points);
        }
        assert!(game.matches_played > 11_000);
    }

    #[test]
    fn tactics_and_lineup_survive_a_save_round_trip() {
        let mut game = game();
        let tactics = Tactics::new(
            Formation::ThreeFiveTwo,
            crate::Mentality::Attacking,
            crate::PassingStyle::Direct,
            crate::Pressing::High,
        );
        let bench_player = game
            .world
            .players_of_club(game.user_club_id)
            .map(|player| player.id)
            .find(|player_id| !game.user_starting_xi().contains(player_id))
            .expect("a bench player exists");
        game.toggle_user_starter(bench_player)
            .expect("bench player can be promoted");
        game.set_user_tactics(tactics, Some(game.user_starting_xi()))
            .expect("explicit lineup is accepted");
        assert_eq!(game.user_tactics, tactics);
        assert!(game.user_starting_xi().contains(&bench_player));

        let json = serde_json::to_string(&game).expect("serialize game");
        let restored: Game = serde_json::from_str(&json).expect("deserialize game");
        assert_eq!(restored.user_tactics, tactics);
        assert_eq!(restored.user_lineup, game.user_lineup);
        restored.validate().expect("tactics state is valid");
    }

    #[test]
    fn save_state_round_trips_through_json() {
        let mut game = game();
        let _ = game.advance_day().expect("month end");
        let _ = game.advance_day().expect("matchday");
        let json = serde_json::to_string(&game).expect("serialize game");
        let restored: Game = serde_json::from_str(&json).expect("deserialize game");
        assert_eq!(restored, game);
        restored.validate().expect("restored game is valid");
    }
}
