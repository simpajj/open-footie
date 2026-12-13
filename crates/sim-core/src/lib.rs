//! `sim-core` is the pure, headless simulation for OpenFootie.
//!
//! It owns the game clock, season progression, and matchday simulation. It has no
//! knowledge of Tauri, SQLite, the filesystem, or the UI, which keeps it runnable
//! in fast CLI soak tests and in parallel worker threads.
//!
//! Phase 1 deliberately models a thin slice: a calendar, seasons, and weekly
//! matchdays. The shape is built to grow into fixtures, squads, tactics, and AI.

use std::fmt;
use std::time::{Duration, Instant};

/// Semantic version of the simulation core, surfaced in the app status panel.
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

const MONTH_NAMES: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// A calendar date in the game world.
///
/// Dates are intentionally small and copyable. Construction validates the date so
/// the rest of the simulation can trust it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GameDate {
    year: u16,
    month: u8,
    day: u8,
}

impl GameDate {
    /// Create a validated date.
    pub fn new(year: u16, month: u8, day: u8) -> Result<Self, DateError> {
        if year == 0 {
            return Err(DateError::InvalidYear);
        }
        if !(1..=12).contains(&month) {
            return Err(DateError::InvalidMonth(month));
        }
        let last_day = days_in_month(year, month);
        if day == 0 || day > last_day {
            return Err(DateError::InvalidDay {
                month,
                day,
                last_day,
            });
        }
        Ok(Self { year, month, day })
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }

    /// ISO-8601 representation, handy for storage and the IPC boundary.
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Advance by a whole number of days, rolling months and years correctly.
    pub fn add_days(self, mut days: u32) -> Self {
        let mut date = self;
        while days > 0 {
            let remaining_in_month = u32::from(days_in_month(date.year, date.month) - date.day);
            if days <= remaining_in_month {
                date.day += days as u8;
                break;
            }
            days -= remaining_in_month + 1;
            date.day = 1;
            if date.month == 12 {
                date.month = 1;
                date.year = date.year.saturating_add(1);
            } else {
                date.month += 1;
            }
        }
        date
    }
}

impl fmt::Display for GameDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02} {} {:04}",
            self.day,
            MONTH_NAMES[usize::from(self.month - 1)],
            self.year
        )
    }
}

/// Reasons a [`GameDate`] could not be constructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateError {
    InvalidYear,
    InvalidMonth(u8),
    InvalidDay { month: u8, day: u8, last_day: u8 },
}

impl fmt::Display for DateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidYear => write!(f, "year must be at least 1"),
            Self::InvalidMonth(month) => write!(f, "month {month} is outside 1..=12"),
            Self::InvalidDay {
                month,
                day,
                last_day,
            } => write!(f, "day {day} is invalid for month {month} (1..={last_day})"),
        }
    }
}

impl std::error::Error for DateError {}

fn is_leap_year(year: u16) -> bool {
    (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400)
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// A season runs July through June, labelled by its starting year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Season {
    start_year: u16,
}

impl Season {
    pub const fn new(start_year: u16) -> Self {
        Self { start_year }
    }

    /// The season containing a date. July is the boundary month.
    pub fn containing(date: GameDate) -> Self {
        let start_year = if date.month() >= 7 {
            date.year()
        } else {
            date.year().saturating_sub(1)
        };
        Self { start_year }
    }

    pub fn start_year(self) -> u16 {
        self.start_year
    }

    /// CM-style shorthand, e.g. `2025/26`.
    pub fn label(self) -> String {
        format!("{}/{:02}", self.start_year, (self.start_year + 1) % 100)
    }
}

/// Coarse season phase used by the UI and by future scheduling rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeasonPhase {
    PreSeason,
    League,
    OffSeason,
}

impl SeasonPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::PreSeason => "Pre-season",
            Self::League => "League",
            Self::OffSeason => "Off-season",
        }
    }

    fn for_date(date: GameDate) -> Self {
        match date.month() {
            7 | 8 => Self::PreSeason,
            6 => Self::OffSeason,
            _ => Self::League,
        }
    }
}

/// Configuration for a fresh simulation. Kept plain so world packs can supply it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineConfig {
    pub seed: u64,
    pub season_start: GameDate,
    pub clubs: u32,
    pub players_per_club: u32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            seed: 0x00F0_017E,
            season_start: GameDate::new(2025, 7, 1).expect("default season start is valid"),
            clubs: 20,
            players_per_club: 24,
        }
    }
}

/// Snapshot of the simulation used by IPC, CLI output, and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationStatus {
    pub engine_version: &'static str,
    pub date: GameDate,
    pub season: Season,
    pub phase: SeasonPhase,
    pub clubs: u32,
    pub players: u32,
    pub days_simulated: u32,
    pub matches_played: u32,
    pub goals_scored: u32,
    pub seed: u64,
}

impl SimulationStatus {
    /// Average goals per completed match, or `0.0` before the first matchday.
    pub fn goals_per_match(&self) -> f64 {
        if self.matches_played == 0 {
            0.0
        } else {
            f64::from(self.goals_scored) / f64::from(self.matches_played)
        }
    }
}

/// The headless simulation engine.
#[derive(Debug, Clone)]
pub struct Engine {
    config: EngineConfig,
    date: GameDate,
    days_simulated: u32,
    matches_played: u32,
    goals_scored: u32,
    rng: SplitMix64,
}

impl Engine {
    pub fn new(config: EngineConfig) -> Self {
        Self {
            date: config.season_start,
            rng: SplitMix64::new(config.seed),
            config,
            days_simulated: 0,
            matches_played: 0,
            goals_scored: 0,
        }
    }

    pub fn config(&self) -> EngineConfig {
        self.config
    }

    pub fn date(&self) -> GameDate {
        self.date
    }

    pub fn season(&self) -> Season {
        Season::containing(self.date)
    }

    pub fn phase(&self) -> SeasonPhase {
        SeasonPhase::for_date(self.date)
    }

    pub fn status(&self) -> SimulationStatus {
        SimulationStatus {
            engine_version: ENGINE_VERSION,
            date: self.date,
            season: self.season(),
            phase: self.phase(),
            clubs: self.config.clubs,
            players: self
                .config
                .clubs
                .saturating_mul(self.config.players_per_club),
            days_simulated: self.days_simulated,
            matches_played: self.matches_played,
            goals_scored: self.goals_scored,
            seed: self.config.seed,
        }
    }

    /// Advance the world by a single day. Every seventh day is a matchday.
    pub fn advance_day(&mut self) {
        self.date = self.date.add_days(1);
        self.days_simulated = self.days_simulated.saturating_add(1);
        if self.days_simulated.is_multiple_of(7) {
            self.simulate_matchday();
        }
    }

    /// Advance by several days at once. Each day is stepped so matchdays are exact.
    pub fn advance_days(&mut self, days: u32) {
        for _ in 0..days {
            self.advance_day();
        }
    }

    fn simulate_matchday(&mut self) {
        let matches = self.config.clubs / 2;
        let mut goals = 0u32;
        for _ in 0..matches {
            // Total goals in a match: a deliberately simple 0-4 distribution for
            // phase 1. The RNG boundary is deterministic so soak tests reproduce.
            goals += self.rng.range_inclusive(0, 4);
        }
        self.matches_played = self.matches_played.saturating_add(matches);
        self.goals_scored = self.goals_scored.saturating_add(goals);
    }
}

/// Options for a headless soak run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoakOptions {
    pub days: u32,
    pub seed: Option<u64>,
}

impl Default for SoakOptions {
    fn default() -> Self {
        Self {
            days: 365,
            seed: None,
        }
    }
}

/// Result of a headless soak run, suitable for CI assertions and CLI output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoakReport {
    pub final_status: SimulationStatus,
    pub elapsed: Duration,
}

/// Run the simulation headlessly for `options.days`.
pub fn run_soak(options: SoakOptions) -> SoakReport {
    let mut config = EngineConfig::default();
    if let Some(seed) = options.seed {
        config.seed = seed;
    }
    let mut engine = Engine::new(config);
    let started = Instant::now();
    engine.advance_days(options.days);
    SoakReport {
        final_status: engine.status(),
        elapsed: started.elapsed(),
    }
}

/// Small deterministic PRNG (SplitMix64) so sim-core stays dependency-free.
#[derive(Debug, Clone)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Inclusive range. `max` must be greater than or equal to `min`.
    fn range_inclusive(&mut self, min: u32, max: u32) -> u32 {
        debug_assert!(min <= max);
        let span = u64::from(max - min) + 1;
        min + (self.next_u64() % span) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_validate_and_render() {
        let date = GameDate::new(2025, 7, 1).expect("valid");
        assert_eq!(date.to_string(), "01 Jul 2025");
        assert_eq!(date.to_iso(), "2025-07-01");
        assert!(GameDate::new(2025, 2, 29).is_err());
        assert!(GameDate::new(2024, 2, 29).is_ok());
        assert!(GameDate::new(2025, 13, 1).is_err());
        assert!(GameDate::new(2025, 4, 31).is_err());
    }

    #[test]
    fn dates_roll_across_months_and_years() {
        let start = GameDate::new(2025, 12, 31).expect("valid");
        assert_eq!(start.add_days(1).to_iso(), "2026-01-01");
        assert_eq!(start.add_days(365).to_iso(), "2026-12-31");

        let leap = GameDate::new(2024, 2, 28).expect("valid");
        assert_eq!(leap.add_days(1).to_iso(), "2024-02-29");
        assert_eq!(leap.add_days(2).to_iso(), "2024-03-01");
    }

    #[test]
    fn seasons_start_in_july() {
        assert_eq!(
            Season::containing(GameDate::new(2025, 7, 1).expect("valid")).label(),
            "2025/26"
        );
        assert_eq!(
            Season::containing(GameDate::new(2026, 1, 10).expect("valid")).label(),
            "2025/26"
        );
        assert_eq!(
            Season::containing(GameDate::new(2026, 6, 30).expect("valid")).label(),
            "2025/26"
        );
        assert_eq!(
            Season::containing(GameDate::new(2026, 7, 1).expect("valid")).label(),
            "2026/27"
        );
    }

    #[test]
    fn engine_starts_ready_on_opening_day() {
        let engine = Engine::new(EngineConfig::default());
        let status = engine.status();

        assert_eq!(status.date.to_iso(), "2025-07-01");
        assert_eq!(status.season.label(), "2025/26");
        assert_eq!(status.phase, SeasonPhase::PreSeason);
        assert_eq!(status.clubs, 20);
        assert_eq!(status.players, 480);
        assert_eq!(status.days_simulated, 0);
        assert_eq!(status.matches_played, 0);
    }

    #[test]
    fn matchdays_happen_every_seven_days() {
        let mut engine = Engine::new(EngineConfig::default());
        engine.advance_days(29);

        assert_eq!(engine.status().days_simulated, 29);
        assert_eq!(engine.status().matches_played, 40);
        assert_eq!(engine.date().to_iso(), "2025-07-30");
        assert_eq!(engine.phase(), SeasonPhase::PreSeason);
    }

    #[test]
    fn same_seed_produces_same_results() {
        let mut first = Engine::new(EngineConfig::default());
        let mut second = Engine::new(EngineConfig::default());
        first.advance_days(180);
        second.advance_days(180);
        assert_eq!(first.status(), second.status());
    }

    #[test]
    fn different_seeds_produce_different_goal_totals() {
        let mut first = Engine::new(EngineConfig {
            seed: 1,
            ..EngineConfig::default()
        });
        let mut second = Engine::new(EngineConfig {
            seed: 2,
            ..EngineConfig::default()
        });
        first.advance_days(365);
        second.advance_days(365);
        assert_ne!(first.status().goals_scored, second.status().goals_scored);
    }

    #[test]
    fn soak_reports_a_full_season() {
        let report = run_soak(SoakOptions {
            days: 365,
            seed: Some(42),
        });
        let status = report.final_status;

        assert_eq!(status.days_simulated, 365);
        assert_eq!(status.date.to_iso(), "2026-07-01");
        assert_eq!(status.season.label(), "2026/27");
        assert!(status.matches_played > 500);
        assert!(status.goals_per_match() > 0.0);
    }
}
