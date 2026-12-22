//! `sim-core` is the pure, headless simulation for OpenFootie.
//!
//! It owns the game clock, season progression, and matchday simulation. It has no
//! knowledge of Tauri, SQLite, the filesystem, or the UI, which keeps it runnable
//! in fast CLI soak tests and in parallel worker threads.
//!
//! The crate has three layers:
//! - [`world`] and [`generator`] hold the full football domain: nations, leagues,
//!   clubs, squads, contracts, and fixtures, plus a versioned JSON pack format.
//! - [`match_engine`] turns two team sheets into a deterministic, zone-based
//!   match event stream, with live pause/resume and a parallel season soak.
//! - [`Engine`] is the phase-1 weekly clock, kept as the small headless loop for
//!   status payloads and the original soak tests.

use std::fmt;
use std::time::{Duration, Instant};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub mod analytics;
pub mod attributes;
pub mod board_chapter;
pub mod career;
pub mod casino;
pub mod charter;
pub mod club_memory;
pub mod cup;
pub mod editor;
pub mod familiarity;
pub mod federation;
pub mod finance;
pub mod generator;
pub mod identity;
pub mod inbox;
pub mod intent;
pub mod interest;
pub mod managers;
pub mod market;
pub mod match_engine;
pub mod operations;
pub mod personality;
mod rng;
pub mod schedule;
pub mod scouting;
pub mod search;
pub mod season_wrapped;
pub mod stats;
pub mod storyline;
pub mod synergy;
pub mod tactical_contagion;
pub mod visual;
pub mod wishlist;
pub mod world;
pub mod world_dynamics;
pub mod world_events;

pub use analytics::{
    build_club_analytics, tactic_label, tactic_short_label, ClubAnalytics, ContractHorizonGroup,
    ContractHorizonPlayer, DepthChartCandidate, DepthChartSlot, IdentityGapSummary,
    IdentityMatchLogEntry, PlayerIdentityAudit, RecruitmentPriority, SquadAgeProfile,
    UnitAttributeExpectation, UnitReadiness, WageEfficiencyPlayer, WageEfficiencySummary,
};
pub use attributes::{
    implied_ca_from_attributes, scale_attributes, scale_attributes_to_ca, AttributeDeltas,
    Attributes, HiddenAttributes, PlayerArchetype, Position, PositionGroup,
    CA_ATTRIBUTE_DRIFT_THRESHOLD,
};
pub use board_chapter::{
    board_chapter_preview, BoardChapter, BoardChapterKind, BoardChapterPreview, BoardChapterRecord,
    BoardConfidence, ChapterTrackers, BOARD_CHAPTER_SEASONS, CHAPTER_COMPLETION_CONFIDENCE_BONUS,
    CHAPTER_COMPLETION_REPUTATION_BONUS, IDENTITY_PIVOT_REQUIRED_SEASONS,
    IDENTITY_PIVOT_TARGET_ALIGNMENT, SQUAD_REFRESH_MAX_XI_AGE, SQUAD_REFRESH_REQUIRED_SEASONS,
    STADIUM_FUNDING_DISCOUNT_PERCENT, YOUTH_TRANSITION_MIN_STARTERS,
    YOUTH_TRANSITION_TARGET_PERCENT,
};
pub use career::{
    AdvanceReport, CareerError, DayReport, Game, InjuryStatus, LiveMatchSetup, MatchDetail,
    MatchIdentityPulsePair, MatchKeyEventRecord, MatchSummary, MatchTeamDetail, NewGameConfig,
    NextUserFixture, PlayerKnowledge, ScoutAssignment, SeasonSummary, StopReason,
    TransferNegotiation, TransferNegotiationStatus, TransferOffer, TransferTerms,
    CAREER_FORMAT_VERSION, MAX_DAYS_PER_CONTINUE,
};
pub use charter::{
    attendance_fill_bonus, backfill_nation_regen_quality, board_expectation_cap,
    commercial_draw_multiplier, effective_youth_level, home_morale_dip_multiplier,
    seed_world_charters, signing_nationality_allowed, u21_development_multiplier,
    youth_intake_quality_multiplier, ClubCharter, ACADEMY_FACTORY_SALE_THRESHOLD,
};
pub use club_memory::{
    detect_player_milestones, ensure_world_rivalries, goal_milestone_notes, match_stakes,
    ClubAppearanceRecord, ClubLeagueFinishRecord, ClubMatchRecord, ClubRecordChange,
    ClubRecordChangeKind, ClubRecords, ClubScorerRecord, ClubSeasonGoalRecord, ClubTransferRecord,
    ClubTrophyCount, LiveGoalMilestone, MatchStake, MatchStakeKind, PlayerClubTotal,
    PlayerMilestone, PlayerMilestoneKind,
};
pub use editor::{
    available_squad_numbers, BulkSquadAction, BulkSquadScope, ClubEdit, FacilityEdit,
    ForceTransfer, LeagueEdit, PlayerEdit, StaffEdit,
};
pub use familiarity::{
    adjacent_positions, default_secondary_positions, positional_familiarity,
    positional_familiarity_for, retraining_estimated_weeks, retraining_weekly_gain,
    seeded_secondary_positions, PositionalFamiliarity, PositionalFamiliarityTier,
    ADJACENT_MULTIPLIER, GOALKEEPER_MISMATCH_MULTIPLIER, NATURAL_MULTIPLIER, SECONDARY_MULTIPLIER,
    UNFAMILIAR_MULTIPLIER,
};
pub use federation::{
    FederationDirective, FederationDirectiveKind, DIRECTIVE_DURATION_SEASONS,
    FIRST_DIRECTIVE_SEASON_OFFSET, MAX_DIRECTIVE_START_GAP, MIN_DIRECTIVE_START_GAP,
};
pub use finance::{
    annual_broadcast, annual_commercial_baseline, annual_operations, attendance_for_fixture,
    backfill_legacy_ledgers, backfill_world_fanbases, base_ticket_price,
    baseline_attendance_for_fixture, build_tier_pnl, club_finance_snapshot, club_star_draw_factor,
    cup_prize_for_round, effective_sponsor_contract, ensure_club_fanbase,
    expected_ticket_projection, form_position_attendance_multiplier, gate_income_for_fixture,
    league_position_prize, loan_wage_shares, match_attendance_for_fixture,
    match_gate_income_for_fixture, matchday_cost_per_match, pnl_sanity_issues, seed_fan_loyalty,
    seed_fanbase_size, sponsor_anchor, stakes_attendance_multiplier, ticket_price,
    tier_fanbase_bias, AttendanceContext, ClubFinanceLedger, ClubFinanceSnapshot, FinanceState,
    SponsorBonusResult, SponsorContract, SponsorDealKind, SponsorOffer, SponsorOffers,
    TicketPricingPolicy, TierPnlBreakdown,
};
pub use generator::{
    generate_world, generate_world_with_free_agents, WorldGenConfig, CLUBS_PER_DIVISION,
    DIVISIONS_PER_NATION, FREE_AGENTS, NATIONS, PLAYERS_PER_CLUB,
};
pub use identity::{
    ai_tactics_for_identity, balance_world_identity_diversity, build_identity_verdict,
    build_match_identity_pulse, combine_alignment, default_formation_for_club,
    ensure_world_identities, ethos_alignment, evaluate_identity_fit,
    evaluate_identity_fit_with_baseline, identity_fit_profile, identity_fit_score,
    identity_fit_score_with_baseline, identity_fit_tactical_score, identity_fit_tier,
    identity_fit_tier_with_baseline, marking_fit_penalty, measure_intent_axes, measure_match_axes,
    measure_outcome_axes, player_axis_affinity, season_style_profile, seed_ai_identity,
    tactical_fit_score, ActualStyleProfile, ClubIdentity, ClubIdentityHistoryEntry, IdentityAxis,
    IdentityFit, IdentityFitAttribute, IdentityFitBaseline, IdentityFitTier, IdentityPreset,
    IdentityTag, IdentityVerdict, MatchIdentityPulse, SeasonStyleAccumulator, SquadEthos,
    TacticalAxes,
};
pub use inbox::{
    format_scorer_summary, group_goal_scorers, EntityKind, GroupedGoalScorer, InboxEntity,
    InboxItem, InboxKind, MAX_INBOX_ENTITIES, MAX_INBOX_ITEMS,
};
pub use intent::{
    analyze_enemy_intent, analyze_enemy_intent_with_goals, EnemyIntent, EnemyIntentTone,
};
pub use interest::{
    contract_expiry_status, evaluate_transfer_interest, ContractExpiryFilter, ContractExpiryStatus,
    TransferInterest, TransferInterestAssessment, TransferInterestModel, ONE_YEAR_DAYS,
    SIX_MONTHS_DAYS,
};
pub use managers::{
    AiManager, AiManagerId, HeadToHeadRecord, HeadToHeadResult, ManagerSackingRecord,
    AI_MANAGER_FREE_AGENT_POOL, MANAGER_HONEYMOON_DAYS,
};
pub use market::{
    club_tier, contract_demand, deadline_time_label, in_transfer_window, percentile_f64,
    percentile_i64, player_value, release_clause_multiplier, required_release_clause,
    sell_on_fee_credit, transfer_deadline_day, within_six_months, AwardWinner, DeadlineDayState,
    DeadlineFeedEntry, DeadlineFeedKind, DealLine, LoanAgreement, LoanOffer, PendingTransfer,
    SeasonAwards, SeasonEconomyReport, SquadRole, SquadShape, TierBalance, TransferKind,
    TransferRecord, DEADLINE_BEATS, DEADLINE_CLOSED_BEAT, LOAN_WAGE_SHARE_OPTIONS,
    MAX_INCOMING_LOANS_PER_CLUB, SELL_ON_OPTIONS,
};
pub use match_engine::{
    balanced_bench_order, role_attribute_score, season_soak, simulate_match,
    simulate_match_with_auto_subs, CardReason, Commentary, EventContext, Formation, FormationLine,
    FormationSlot, InjurySeverity, Marking, MatchConfig, MatchError, MatchEvent, MatchPlayer,
    MatchPlayerState, MatchReport, MatchSession, MatchStats, MatchTeam, Mentality, PassingStyle,
    PenaltyKickEvent, PenaltyKickOutcome, PenaltyShootoutDetail, PitchProblem, PitchProblemKind,
    PitchProblemSeverity, PositionalGoalShare, Pressing, PressureState, PressureTrigger, Score,
    ScorerTally, SeasonSoakReport, ShootoutKick, ShootoutResult, ShotRoleShare, StatTag,
    TacticalMatrixReport, Tactics, TeamMatchStats, TeamSide, Zone, LENGTH_ZONES, WIDTH_LANES,
};
pub use operations::{
    assistant_morale_bonus, assistant_recovery_bonus, best_scout_for_club, default_club_facilities,
    default_scouting_level, facility_upgrade_days, facility_upgrade_preview,
    goalkeeper_development_factor, max_scouts_for_level, outfield_development_factor,
    scout_count_for_club, scouting_upgrade_cost, scouting_upgrade_days, scouting_upkeep_weekly,
    stadium_level, stadium_upgrade_cost, stadium_upgrade_days, stadium_upkeep_weekly,
    training_upgrade_cost, weekly_facility_upkeep, youth_development_factor, youth_upgrade_cost,
    ClubFacilities, FacilityProject, FacilityTrack, SquadTier, Staff, StaffId, StaffRole,
    MAX_FACILITY_LEVEL, MAX_SCOUTING_LEVEL, MAX_STADIUM_CAPACITY,
};
pub use personality::{
    active_match_leader, best_captain_for_club, club_has_cult_hero, compute_mentoring_assignments,
    contradictory_traits, defeat_morale_dip_multiplier, ensure_world_club_captains,
    ensure_world_personality, hot_head_active, maybe_inherit_mentored_trait, sanitize_traits,
    seed_player_traits, validate_player_traits, PlayerTrait, MAX_TRAITS,
};
pub use schedule::{
    berger_schedule, berger_schedule_seeded, schedule_seed, verify_league_schedule, ScheduleError,
    ScheduledMatch, ScheduledRound,
};
pub use scouting::{
    ability_spread_for_judging_ability, assignment_first_delay_days, assignment_interval_days,
    attribute_spread_for_judging_ability, build_scouting_report, contract_expires_soon,
    estimate_fee, potential_band_for, scout_grade, scout_pros_cons, PotentialBand, ReportInput,
    ScoutGrade, ScoutingAgeBracket, ScoutingAssignment, ScoutingPositionGroup, ScoutingReport,
    EXPIRING_CONTRACT_DAYS,
};
pub use search::{
    scout_status_for_player, PlayerScoutStatus, PlayerSearchFilter, ScoutStatusFilter,
};
pub use season_wrapped::{
    SeasonWrappedSummary, WrappedMatchHighlight, WrappedPlayerHighlight, WrappedSigningHighlight,
};
pub use stats::{
    league_club_stats, league_player_stats, match_attendance, ClubSeasonStats, LeagueClubStatLine,
    LeaguePlayerStatLine, LeagueTable, LeagueTableRow, MonthlyAwards, MonthlyManagerAward,
    MonthlyPlayerAward, PlayerCareerHonor, PlayerCareerSeason, PlayerMatchRating,
    PlayerSeasonStats, TopScorer,
};
pub use storyline::{
    BestXi, BestXiPlayer, ClubEra, ClubEraSeason, FormerClubPlayer, FormerClubPlayerStatus,
    JobOffer, JobOfferWindow, StorylineHook,
};
pub use synergy::{
    best_synergy_multiplier, canonical_pair, evaluate_lineup_synergies, pair_starts_for,
    pair_starts_subset, record_pair_starts, LineupSynergy, PairKey, SynergyKind, SynergyTier,
    SYNERGY_ACTIVE_STARTS,
};
pub use tactical_contagion::{
    counter_presets_for, LeagueMetaSnapshot, LeagueTacticalShift, TacticalShiftKind,
    MAX_SHIFTS_PER_LEAGUE_PER_SUMMER, PRESET_DIVERSITY_CEILING_PERCENT,
};
pub use visual::{
    contrast_ratio, derive_club_visual_identity, derive_club_visual_identity_with_name,
    ensure_world_visual_identities, relative_luminance, BadgeMotif, BadgePattern, BadgeShape,
    ClubVisualIdentity, KitPattern,
};
pub use wishlist::{auto_wishlist_label, WishlistBrief, WishlistBriefDraft, MAX_WISHLIST_BRIEFS};
pub use world::{
    Club, ClubColors, ClubId, ClubRivalry, Color, CupStage, Fixture, FixtureCompetition, FixtureId,
    IconicNumberRecord, League, LeagueId, MatchResult, Nation, NationId, Player, PlayerId,
    RivalryKind, SellOnClause, Stadium, World, WorldError, WorldPack, WORLD_FORMAT_VERSION,
};
pub use world_dynamics::{
    compute_nation_coefficients, nation_regen_quality_multiplier, NationCoefficientHistory,
    NationCoefficientRow, NationDynamicsSnapshot, NationDynamicsState, BROADCAST_BOOM_MULTIPLIER,
    ECONOMIC_WEATHER_COOLDOWN_SEASONS, ECONOMIC_WEATHER_DURATION_SEASONS,
    MAX_BROADCAST_MULTIPLIER_BP, MAX_NATION_DYNAMIC_SHIFT, MIN_BROADCAST_MULTIPLIER_BP,
    NATION_COEFFICIENT_WINDOW, TRANSFER_CREDIT_CRUNCH_MULTIPLIER,
};
pub use world_events::{WorldEventKind, WorldEventRecord, WORLD_EVENT_MAX_PER_SEASON};

use rng::SplitMix64;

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

    /// Three-letter English month, used in board updates and news headlines.
    pub fn month_name(self) -> &'static str {
        MONTH_NAMES[usize::from(self.month - 1)]
    }

    /// ISO-8601 representation, handy for storage and the IPC boundary.
    pub fn to_iso(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Parse the ISO-8601 form produced by [`GameDate::to_iso`].
    pub fn parse_iso(text: &str) -> Result<Self, DateError> {
        let bytes = text.as_bytes();
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(DateError::InvalidFormat);
        }
        let mut parts = text.split('-');
        let year = parts
            .next()
            .and_then(|part| part.parse::<u16>().ok())
            .ok_or(DateError::InvalidFormat)?;
        let month = parts
            .next()
            .and_then(|part| part.parse::<u8>().ok())
            .ok_or(DateError::InvalidFormat)?;
        let day = parts
            .next()
            .and_then(|part| part.parse::<u8>().ok())
            .ok_or(DateError::InvalidFormat)?;
        if parts.next().is_some() {
            return Err(DateError::InvalidFormat);
        }
        Self::new(year, month, day)
    }

    /// Whole days from this date to `later`. Returns zero for the same day and
    /// saturates for a very distant future so a corrupt save cannot spin here.
    pub fn days_until(self, later: Self) -> u32 {
        if later <= self {
            return 0;
        }
        let mut date = self;
        let mut days = 0u32;
        while date < later && days < 10_000 {
            date = date.add_days(1);
            days += 1;
        }
        days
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

/// Dates cross the JSON boundary as ISO-8601 strings, which keeps hand-edited
/// community world packs readable and makes SQLite storage a plain TEXT lookup.
impl Serialize for GameDate {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_iso())
    }
}

impl<'de> Deserialize<'de> for GameDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse_iso(&text).map_err(serde::de::Error::custom)
    }
}

/// Reasons a [`GameDate`] could not be constructed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateError {
    InvalidFormat,
    InvalidYear,
    InvalidMonth(u8),
    InvalidDay { month: u8, day: u8, last_day: u8 },
}

impl fmt::Display for DateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat => write!(f, "date must be formatted as YYYY-MM-DD"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_validate_and_render() {
        let date = GameDate::new(2025, 7, 1).expect("valid");
        assert_eq!(date.to_string(), "01 Jul 2025");
        assert_eq!(date.to_iso(), "2025-07-01");
        assert_eq!(GameDate::parse_iso("2025-07-01").expect("valid"), date);
        assert_eq!(
            GameDate::parse_iso("2025-7-1"),
            Err(DateError::InvalidFormat)
        );
        assert_eq!(
            GameDate::parse_iso("2025-02-29"),
            Err(DateError::InvalidDay {
                month: 2,
                day: 29,
                last_day: 28
            })
        );
        assert!(GameDate::new(2025, 2, 29).is_err());
        assert!(GameDate::new(2024, 2, 29).is_ok());
        assert!(GameDate::new(2025, 13, 1).is_err());
        assert!(GameDate::new(2025, 4, 31).is_err());
    }

    #[test]
    fn dates_serialize_as_iso_strings() {
        let date = GameDate::new(2025, 7, 1).expect("valid");
        let json = serde_json::to_string(&date).expect("serialize date");
        assert_eq!(json, "\"2025-07-01\"");
        let parsed: GameDate = serde_json::from_str(&json).expect("deserialize date");
        assert_eq!(parsed, date);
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
