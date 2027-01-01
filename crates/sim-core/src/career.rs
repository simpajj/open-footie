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

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::attributes::{AttributeDeltas, Attributes, PlayerArchetype, PositionGroup};
use crate::board_chapter::{BoardChapter, BoardChapterKind, BoardChapterRecord, BoardConfidence};
use crate::club_memory::{
    detect_player_milestones, ensure_world_rivalries, match_stakes, ClubRecordChange, ClubRecords,
    PlayerClubTotal, PlayerMilestone, PlayerMilestoneKind,
};
use crate::identity::{
    ai_tactics_for_identity, build_match_identity_pulse, default_formation_for_club,
    evaluate_identity_fit_with_baseline, legacy_ai_axes, legacy_ai_identity_fit_tier,
    legacy_measure_match_axes, season_style_profile, ActualStyleProfile, ClubIdentity,
    ClubIdentityHistoryEntry, IdentityFit, IdentityFitBaseline, IdentityFitTier, IdentityPreset,
    MatchIdentityPulse, SeasonStyleAccumulator, SquadEthos, TacticalAxes,
};
use crate::inbox::{
    format_scorer_summary, group_goal_scorers, InboxEntity, InboxItem, InboxKind,
    MAX_INBOX_ENTITIES, MAX_INBOX_ITEMS,
};
use crate::interest::{TransferInterest, TransferInterestModel};
use crate::managers::{AiManager, AiManagerId, HeadToHeadRecord, ManagerSackingRecord};
use crate::market::{
    contract_demand, deadline_time_label, in_transfer_window, percentile_f64, percentile_i64,
    player_value, required_release_clause, sell_on_fee_credit, transfer_deadline_day,
    within_six_months, AwardWinner, DeadlineDayState, DeadlineFeedEntry, DeadlineFeedKind,
    DealLine, LoanAgreement, LoanOffer, PendingTransfer, SeasonAwards, SeasonEconomyReport,
    SquadRole, SquadShape, TierBalance, TransferKind, TransferRecord, DEADLINE_BEATS,
    DEADLINE_CLOSED_BEAT, LOAN_WAGE_SHARE_OPTIONS, MAX_INCOMING_LOANS_PER_CLUB, SELL_ON_OPTIONS,
};
use crate::match_engine::{
    simulate_match_with_auto_subs, InjurySeverity, MatchConfig, MatchError, MatchEvent,
    MatchReport, MatchTeam, Tactics, TeamSide,
};
use crate::operations::{
    assistant_morale_bonus, assistant_recovery_bonus, best_scout_for_club,
    facility_upgrade_preview, goalkeeper_development_factor, max_scouts_for_level,
    outfield_development_factor, scout_count_for_club, weekly_facility_upkeep,
    youth_development_factor, ClubFacilities, FacilityProject, FacilityTrack, SquadTier, Staff,
    StaffId, StaffRole,
};
use crate::personality::{
    active_match_leader, best_captain_for_club, club_has_cult_hero, compute_mentoring_assignments,
    defeat_morale_dip_multiplier, deterministic_roll, ensure_world_club_captains,
    ensure_world_personality, maybe_inherit_mentored_trait, PlayerTrait,
};
use crate::rng::SplitMix64;
use crate::schedule::{berger_schedule_seeded, schedule_seed};
use crate::scouting::{
    assignment_first_delay_days, assignment_interval_days, build_scouting_report,
    scouting_pick_index, ReportInput, ScoutGrade, ScoutingAssignment, ScoutingReport,
};
use crate::season_wrapped::SeasonWrappedSummary;
use crate::stats::{
    rate_match, record_match_stats, top_scorers, ClubSeasonStats, LeagueTable, MonthlyAwards,
    MonthlyManagerAward, MonthlyPlayerAward, PlayerCareerHonor, PlayerCareerSeason,
    PlayerMatchRating, PlayerSeasonStats, TopScorer,
};
use crate::storyline::{FormerClubPlayer, JobOffer, RetiredPlayerSnapshot};
use crate::synergy::{record_pair_starts, PairKey};
use crate::visual::{derive_club_visual_identity, ClubVisualIdentity};
use crate::world::RivalryKind;
use crate::world_dynamics::{
    NationCoefficientHistory, NationDynamicsSnapshot, NationDynamicsState,
};
use crate::world_events::WorldEventRecord;
use crate::{
    Club, ClubId, Fixture, FixtureId, GameDate, LeagueId, MatchResult, Player, PlayerId, Season,
    SeasonPhase, World, WorldGenConfig,
};

/// Version of the serialised career format. SQLite stores the whole save so a
/// future migration can reject a payload instead of guessing at its shape.
pub const CAREER_FORMAT_VERSION: u32 = 1;

/// A lifetime cap on how far one Continue click may run. Monthly stops mean a
/// healthy calendar never gets close, but a corrupt fixture list should not hang.
pub const MAX_DAYS_PER_CONTINUE: u32 = 400;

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
    /// Saved with the career. Once `false`, the in-game editor is locked for
    /// the rest of that save's life.
    #[serde(default = "default_editor_enabled")]
    pub editor_enabled: bool,
}

impl Default for NewGameConfig {
    fn default() -> Self {
        Self {
            seed: 42,
            manager_name: "A. Newman".to_string(),
            user_club_id: 1,
            season_start_year: 2025,
            editor_enabled: true,
        }
    }
}

fn default_editor_enabled() -> bool {
    true
}

fn default_next_scouting_report_id() -> u64 {
    1
}

fn default_next_loan_offer_id() -> u64 {
    1
}

fn default_next_job_offer_id() -> u64 {
    1
}

fn default_manager_reputation() -> u8 {
    10
}

fn default_board_confidence() -> BoardConfidence {
    BoardConfidence::default()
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
    TransferDeadline,
    MonthEnd,
    SeasonEnd,
}

impl StopReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::UserMatch => "Matchday",
            Self::InjuryToStarter => "Injury",
            Self::TransferOffer => "Transfer offer",
            Self::TransferDeadline => "Transfer deadline day",
            Self::MonthEnd => "End of month",
            Self::SeasonEnd => "End of season",
        }
    }
}

/// The user's earliest unplayed fixture across every active competition.
///
/// This is the single source of truth for the top-bar Continue countdown and
/// matchday state. League fixtures, domestic cup ties, and continental cup
/// matches all flow through the same date-ordered resolver.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextUserFixture {
    pub fixture_id: FixtureId,
    pub date: GameDate,
    pub competition: crate::FixtureCompetition,
    pub competition_label: String,
    pub is_cup: bool,
    pub stage_label: Option<String>,
    pub round_label: String,
    pub matchday: u16,
    pub home_club_id: ClubId,
    pub away_club_id: ClubId,
    pub home_name: String,
    pub home_short: String,
    pub away_name: String,
    pub away_short: String,
    pub opponent_club_id: ClubId,
    pub opponent_name: String,
    pub opponent_short: String,
    pub is_home: bool,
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

/// Compact per-team match statistics kept with the career save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchTeamDetail {
    pub shots: u16,
    pub shots_on_target: u16,
    pub fouls: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
}

/// One key moment from a completed match, with player names resolved so an
/// older save can still render a readable timeline without the world graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchKeyEventRecord {
    pub minute: u8,
    pub side: Option<TeamSide>,
    /// `goal`, `yellow_card`, `red_card`, `substitution`, or `injury`.
    pub kind: String,
    pub player_id: Option<PlayerId>,
    pub player_name: String,
    /// Assist for a goal, or the incoming player for a substitution.
    pub partner_id: Option<PlayerId>,
    pub partner_name: Option<String>,
    /// Card reason or injury severity label.
    pub reason: Option<String>,
    pub score_home: Option<u8>,
    pub score_away: Option<u8>,
}

/// The rich report payload persisted for every completed fixture, whether it
/// was played interactively or simulated in the background.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchDetail {
    /// Home possession in tenths of a percent (0-1000).
    pub possession_home_tenths: u16,
    pub home: MatchTeamDetail,
    pub away: MatchTeamDetail,
    pub events: Vec<MatchKeyEventRecord>,
    /// True when a knockout tie went to extra time.
    #[serde(default)]
    pub extra_time: bool,
    /// Knockout penalty shootout summary when the tie finished level.
    #[serde(default)]
    pub shootout: Option<crate::match_engine::ShootoutResult>,
}

/// Both clubs' identity pulses for one completed fixture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchIdentityPulsePair {
    pub home: MatchIdentityPulse,
    pub away: MatchIdentityPulse,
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
    pub home_visual: ClubVisualIdentity,
    pub away_visual: ClubVisualIdentity,
    pub user_side: TeamSide,
    pub config: MatchConfig,
    /// Seeded rivalry between the two clubs, if any.
    pub rivalry_kind: Option<RivalryKind>,
    /// Managed-club players' cumulative goals before kick-off, for live milestone notes.
    pub user_goal_totals: BTreeMap<PlayerId, u32>,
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

/// The terms on the single contract screen: fee, wage, length, role, and the
/// two compact clause controls (sell-on and release clause).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferTerms {
    pub fee: i64,
    pub wage: u32,
    pub contract_years: u8,
    pub role: SquadRole,
    #[serde(default)]
    pub sell_on_pct: u8,
    #[serde(default)]
    pub release_clause: Option<i64>,
}

/// Where a user-initiated negotiation stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferNegotiationStatus {
    Pending,
    Accepted,
    Rejected,
    Countered,
}

impl TransferNegotiationStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Accepted => "Accepted",
            Self::Rejected => "Rejected",
            Self::Countered => "Counter-offer",
        }
    }
}

/// A user bid or free-agent approach. AI clubs answer in one or two days with
/// an accept, a reject, or a single clear counter-offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferNegotiation {
    pub id: u64,
    pub player_id: PlayerId,
    pub player_name: String,
    pub from_club_id: Option<ClubId>,
    pub from_club_name: String,
    pub to_club_id: ClubId,
    pub submitted_on: GameDate,
    pub decision_on: GameDate,
    pub status: TransferNegotiationStatus,
    pub terms: TransferTerms,
    pub counter_terms: Option<TransferTerms>,
    pub message: String,
    /// True for a Bosman pre-contract approach inside the final six months.
    #[serde(default)]
    pub pre_contract: bool,
}

impl TransferNegotiation {
    pub fn is_open(&self) -> bool {
        matches!(
            self.status,
            TransferNegotiationStatus::Pending | TransferNegotiationStatus::Countered
        )
    }
}

/// A lightweight scouting brief. Completion reveals exact attributes; a free
/// agent or a player outside the user's division needs one before he is exact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScoutAssignment {
    pub player_id: PlayerId,
    pub started_on: GameDate,
    pub days_remaining: u16,
    pub cost: i64,
}

/// What the manager currently knows about a player. Unscouted players keep
/// their hidden numbers hidden behind ranges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerKnowledge {
    pub fully_scouted: bool,
    pub days_remaining: Option<u16>,
    pub ability_low: u8,
    pub ability_high: u8,
    pub attributes_low: crate::Attributes,
    pub attributes_high: crate::Attributes,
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
    pub(crate) fn new(from: GameDate, to: GameDate) -> Self {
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
    #[serde(default)]
    pub awards: SeasonAwards,
}

/// The running career.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub format_version: u32,
    pub world: World,
    pub seed: u64,
    pub manager_name: String,
    /// Manager nationality chosen on the new-career screen. Empty on saves
    /// created before the field existed.
    #[serde(default)]
    pub manager_nationality: String,
    pub user_club_id: ClubId,
    /// Ironman lock. New saves default to `true`; older payloads without the
    /// field are treated as editable so they keep working.
    #[serde(default = "default_editor_enabled")]
    pub editor_enabled: bool,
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
    #[serde(default)]
    pub transfer_list: BTreeSet<PlayerId>,
    #[serde(default)]
    pub transfer_negotiations: Vec<TransferNegotiation>,
    #[serde(default)]
    pub next_transfer_negotiation_id: u64,
    #[serde(default)]
    pub transfer_history: Vec<TransferRecord>,
    /// Active season-long loans.
    #[serde(default)]
    pub loans: Vec<LoanAgreement>,
    /// Players the user has listed for loan.
    #[serde(default)]
    pub loan_list: BTreeSet<PlayerId>,
    /// Incoming loan offers for the user's loan-listed players.
    #[serde(default)]
    pub loan_offers: Vec<LoanOffer>,
    #[serde(default = "default_next_loan_offer_id")]
    pub next_loan_offer_id: u64,
    /// Users already nudged about a May/June optional loan buy.
    #[serde(default)]
    pub loan_option_prompted: BTreeSet<PlayerId>,
    /// Users who already declined an optional loan buy this season.
    #[serde(default)]
    pub loan_option_declined: BTreeSet<PlayerId>,
    /// Bosman moves agreed for the summer rollover.
    #[serde(default)]
    pub pending_transfers: Vec<PendingTransfer>,
    #[serde(default)]
    pub scout_assignments: BTreeMap<PlayerId, ScoutAssignment>,
    #[serde(default)]
    pub scouted_players: BTreeSet<PlayerId>,
    /// One focus per hired scout for the structured scouting network.
    #[serde(default)]
    pub scouting_assignments: BTreeMap<StaffId, ScoutingAssignment>,
    /// Structured reports filed by scouts, newest last.
    #[serde(default)]
    pub scouting_reports: Vec<ScoutingReport>,
    #[serde(default = "default_next_scouting_report_id")]
    pub next_scouting_report_id: u64,
    /// Date of the last weekly scouting digest inbox item.
    #[serde(default)]
    pub last_scouting_digest_on: Option<GameDate>,
    /// Lightweight transfer wishlist briefs (capped at three active).
    #[serde(default)]
    pub wishlist_briefs: Vec<crate::wishlist::WishlistBrief>,
    /// Wishlist matches already acknowledged/viewed, keyed by brief id.
    #[serde(default)]
    pub(crate) wishlist_ping_seen: BTreeMap<u64, BTreeSet<PlayerId>>,
    #[serde(default)]
    pub season_transfer_listed: BTreeSet<PlayerId>,
    #[serde(default)]
    pub season_listed_moved: BTreeSet<PlayerId>,
    #[serde(default)]
    pub economy_reports: Vec<SeasonEconomyReport>,
    pub season_summaries: Vec<SeasonSummary>,
    /// Compact reports for every fixture completed this season, covering both
    /// interactive and background matches. Missing on saves predating the field.
    #[serde(default)]
    pub match_details: BTreeMap<FixtureId, MatchDetail>,
    /// Single-match identity pulses for the current season, keyed by fixture.
    #[serde(default)]
    pub match_identity_pulses: BTreeMap<FixtureId, MatchIdentityPulsePair>,
    /// Rolling per-club style totals for the current season.
    #[serde(default)]
    pub season_style: BTreeMap<ClubId, SeasonStyleAccumulator>,
    /// Pre-calibration style totals used only by the weekly identity perk so
    /// simulation balance stays stable across the axis calibration change.
    #[serde(default)]
    legacy_season_style: BTreeMap<ClubId, SeasonStyleAccumulator>,
    /// Archived season-by-season identity snapshots for the managed club.
    #[serde(default)]
    pub identity_history: Vec<ClubIdentityHistoryEntry>,
    /// Whether the Matchday-19 assistant identity check has run this season.
    #[serde(default)]
    pub identity_midseason_checked: bool,
    /// Youth-team appearances and ratings for the academy tab.
    #[serde(default)]
    pub academy_stats: BTreeMap<PlayerId, PlayerSeasonStats>,
    /// Club-scoped youth match and goal totals for the current season.
    #[serde(default)]
    pub academy_matches_by_club: BTreeMap<ClubId, u32>,
    #[serde(default)]
    pub academy_goals_by_club: BTreeMap<ClubId, u32>,
    /// Completed season-by-season player records (with mid-season club stints).
    #[serde(default)]
    pub player_career_history: BTreeMap<PlayerId, Vec<PlayerCareerSeason>>,
    /// Active-season player stints, split whenever a player changes club.
    #[serde(default)]
    pub player_season_stints: BTreeMap<PlayerId, Vec<PlayerCareerSeason>>,
    /// Compact honors and appearance milestones per player.
    #[serde(default)]
    pub player_honors: BTreeMap<PlayerId, Vec<PlayerCareerHonor>>,
    /// Season-level club match totals used by the Club Stats table.
    #[serde(default)]
    pub club_season_stats: BTreeMap<ClubId, ClubSeasonStats>,
    /// Per-club all-time records and honours.
    #[serde(default)]
    pub club_records: BTreeMap<ClubId, ClubRecords>,
    /// Cumulative player appearances and goals per club.
    #[serde(default)]
    pub player_club_totals: BTreeMap<ClubId, BTreeMap<PlayerId, PlayerClubTotal>>,
    /// Last pending user fixture announced by a matchday preview story.
    #[serde(default)]
    pub last_matchday_preview_fixture: Option<FixtureId>,
    /// Facility cash spent this season, captured in the economy report.
    #[serde(default)]
    pub season_facility_investment: i64,
    #[serde(default)]
    pub season_facility_upkeep: i64,
    /// Finance choices, sponsor deals, and current-season per-club ledgers.
    #[serde(default)]
    pub finance: crate::finance::FinanceState,
    /// Cup competitions and brackets for the current season.
    #[serde(default)]
    pub cups: crate::cup::CupState,
    /// Per-month player stats for the user's division, keyed `YYYY-MM`.
    #[serde(default)]
    pub monthly_player_stats: BTreeMap<String, BTreeMap<PlayerId, PlayerSeasonStats>>,
    /// Monthly award history across the whole career.
    #[serde(default)]
    pub monthly_awards: Vec<MonthlyAwards>,
    /// Rolling attribute snapshot used for exact season changes and arrows.
    #[serde(default)]
    pub season_attribute_baselines: BTreeMap<PlayerId, Attributes>,
    /// Active transfer deadline day state, cleared once the calendar moves on.
    #[serde(default)]
    pub deadline_day: Option<DeadlineDayState>,
    /// Match minutes played in a player's retraining slot since the last weekly
    /// tick. Cleared after weekly retraining progress is applied.
    #[serde(default)]
    pub retraining_week_minutes: BTreeMap<PlayerId, u16>,
    /// Pairwise competitive starts together, keyed by canonical `(min, max)`
    /// player ids. Feeds pitch synergy tiers.
    #[serde(default, with = "crate::synergy::pair_starts_serde")]
    pub pair_starts: HashMap<PairKey, u16>,
    /// Active passive mentor for each young player, rebuilt weekly.
    #[serde(default)]
    pub mentor_assignments: BTreeMap<PlayerId, PlayerId>,
    /// Weekly mentoring progress counter (`0..4`) per mentee.
    #[serde(default)]
    mentoring_progress: BTreeMap<PlayerId, u8>,
    /// Bounded mentoring development gains applied this season per mentee.
    #[serde(default)]
    mentoring_season_gains: BTreeMap<PlayerId, u8>,
    /// Named AI managers seeded for every AI club plus the free-agent pool.
    #[serde(default)]
    pub ai_managers: Vec<AiManager>,
    /// User-vs-AI-manager head-to-head records.
    #[serde(default)]
    pub manager_h2h: HashMap<AiManagerId, HeadToHeadRecord>,
    /// Lightweight audit trail of AI manager sackings.
    #[serde(default)]
    pub manager_sacking_log: Vec<ManagerSackingRecord>,
    /// Persistent rare world-event log used for caps and cooldowns.
    #[serde(default)]
    pub world_event_history: Vec<WorldEventRecord>,
    /// Season-by-season tactical meta snapshots for every Tier 1 division.
    #[serde(default)]
    pub league_meta_history: Vec<crate::tactical_contagion::LeagueMetaSnapshot>,
    /// Summer identity shifts for the current pre-season, used by UI and notes.
    #[serde(default)]
    pub league_tactical_shifts: Vec<crate::tactical_contagion::LeagueTacticalShift>,
    /// Optional active world-wide officiating directive.
    #[serde(default)]
    pub active_directive: Option<crate::federation::FederationDirective>,
    /// All announced directives, oldest first, for cadence and history.
    #[serde(default)]
    pub directive_history: Vec<crate::federation::FederationDirective>,
    /// Completed Season Wrapped recaps for the managed club.
    #[serde(default)]
    pub season_wrapped_summaries: Vec<SeasonWrappedSummary>,
    /// Clubs the user has managed during this save, oldest first.
    #[serde(default)]
    pub user_managed_clubs: Vec<ClubId>,
    /// Retired or departed notable players of the managed club.
    #[serde(default)]
    pub former_club_players: Vec<FormerClubPlayer>,
    /// Active mid-save job offers from other clubs.
    #[serde(default)]
    pub job_offers: Vec<JobOffer>,
    #[serde(default = "default_next_job_offer_id")]
    pub next_job_offer_id: u64,
    /// Guards so each half-season window offers jobs at most once.
    #[serde(default)]
    pub job_offer_january_season: Option<u16>,
    #[serde(default)]
    pub job_offer_summer_season: Option<u16>,
    /// Seasons served as club captain, keyed by club then player.
    #[serde(default)]
    pub club_captain_seasons: BTreeMap<ClubId, BTreeMap<PlayerId, u16>>,
    /// Manager reputation tracked across seasons.
    #[serde(default = "default_manager_reputation")]
    pub manager_reputation: u8,
    /// One mid-season review per season.
    #[serde(default)]
    pub manager_midseason_reviewed_season: Option<u16>,
    /// Guards ensuring the mid-season and off-season event hooks share one cap.
    #[serde(default)]
    pub world_event_midseason_season: Option<u16>,
    #[serde(default)]
    pub world_event_offseason_season: Option<u16>,
    /// Tycoon takeovers raise board expectations for the affected club.
    #[serde(default)]
    pub board_expectation_boost: BTreeMap<ClubId, u8>,
    /// Fire-sale asking discounts (percentage of market value) for AI players.
    #[serde(default)]
    pub fire_sale_listings: BTreeMap<PlayerId, u8>,
    /// Highlights of club records broken during the current season.
    #[serde(default)]
    pub season_record_breaks: Vec<String>,
    /// Active three-year board chapter, if the manager has chosen one.
    #[serde(default)]
    pub active_chapter: Option<BoardChapter>,
    /// Completed or expired board chapters, oldest first.
    #[serde(default)]
    pub completed_chapters: Vec<BoardChapterRecord>,
    /// Context-appropriate chapter choices awaiting the manager's pick.
    #[serde(default)]
    pub pending_board_chapters: Vec<BoardChapterKind>,
    /// Persistent board confidence fed by season reviews and chapter progress.
    #[serde(default = "default_board_confidence")]
    pub board_confidence: BoardConfidence,
    /// Unlocked discount on the user's next Stadium expansion (percent).
    #[serde(default)]
    pub pending_stadium_discount_pct: u8,
    /// Permanent commercial income bonus unlocked by IdentityPivot chapters.
    #[serde(default)]
    pub chapter_commercial_bonus_pct: u8,
    /// Season the save began under this manager, used to trigger the Season 2
    /// chapter offer for both new and veteran saves.
    #[serde(default)]
    pub initial_season_start_year: u16,
    /// Rolling Continental Cup coefficient history by season and nation.
    #[serde(default)]
    pub nation_coefficients: Vec<NationCoefficientHistory>,
    /// Persistent nation reputation, regen, and broadcast dynamic state.
    #[serde(default)]
    pub nation_dynamics: BTreeMap<u32, NationDynamicsState>,
    /// Per-season snapshots of the dynamic nation state for UI and reports.
    #[serde(default)]
    pub nation_dynamics_history: Vec<NationDynamicsSnapshot>,
    /// Replay-only legacy names kept so the original RNG stream stays stable
    /// across rollovers. Not shown anywhere in the UI.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) legacy_player_names: BTreeMap<PlayerId, String>,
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
        let manager_name = validate_manager_name(&config.manager_name)?;
        let season_start_year = config.season_start_year.max(1);
        let (world, legacy_player_names) = crate::generator::generate_world_with_legacy_names(
            &WorldGenConfig {
                seed: config.seed,
                name: format!("OpenFootie {season_start_year}"),
                season_start_year,
            },
            free_agents,
        );
        Self::from_world_with_seed_and_legacy(
            world,
            manager_name,
            config.user_club_id,
            config.seed,
            config.editor_enabled,
            legacy_player_names,
        )
    }

    /// Start a career from an existing world, used by the world-pack importer.
    /// The career starts on 1 July of the world's season; fixtures are already
    /// part of the supplied world.
    pub fn from_world(
        world: World,
        manager_name: &str,
        user_club_id: ClubId,
        editor_enabled: bool,
    ) -> Result<Self, CareerError> {
        let seed = world.seed;
        let manager_name = validate_manager_name(manager_name)?;
        Self::from_world_with_seed(world, manager_name, user_club_id, seed, editor_enabled)
    }

    fn from_world_with_seed(
        world: World,
        manager_name: &str,
        user_club_id: ClubId,
        seed: u64,
        editor_enabled: bool,
    ) -> Result<Self, CareerError> {
        Self::from_world_with_seed_and_legacy(
            world,
            manager_name,
            user_club_id,
            seed,
            editor_enabled,
            BTreeMap::new(),
        )
    }

    fn from_world_with_seed_and_legacy(
        mut world: World,
        manager_name: &str,
        user_club_id: ClubId,
        seed: u64,
        editor_enabled: bool,
        legacy_player_names: BTreeMap<PlayerId, String>,
    ) -> Result<Self, CareerError> {
        crate::generator::seed_world_support(&mut world);
        crate::identity::balance_world_identity_diversity(&mut world);
        world
            .validate()
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        if world.club(user_club_id).is_none() {
            return Err(CareerError::UnknownClub {
                club_id: user_club_id,
            });
        }

        let season_start_year = world.season_start_year;
        let opening_day = GameDate::new(season_start_year, 7, 1)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        // Packs may start their fixture calendar before July. Starting the
        // career on the earlier date keeps those opening fixtures playable
        // instead of leaving them stranded in the past.
        let date = world
            .fixtures
            .iter()
            .filter(|fixture| fixture.season_start_year == season_start_year)
            .map(|fixture| fixture.date)
            .min()
            .map_or(opening_day, |first_fixture| first_fixture.min(opening_day));
        let season_label = Season::new(season_start_year).label();
        let tables = build_tables(&world, &season_label);
        let mut game = Self {
            format_version: CAREER_FORMAT_VERSION,
            world,
            seed,
            manager_name: manager_name.to_string(),
            manager_nationality: String::new(),
            user_club_id,
            editor_enabled,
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
            transfer_list: BTreeSet::new(),
            transfer_negotiations: Vec::new(),
            next_transfer_negotiation_id: 1,
            transfer_history: Vec::new(),
            loans: Vec::new(),
            loan_list: BTreeSet::new(),
            loan_offers: Vec::new(),
            next_loan_offer_id: 1,
            loan_option_prompted: BTreeSet::new(),
            loan_option_declined: BTreeSet::new(),
            pending_transfers: Vec::new(),
            scout_assignments: BTreeMap::new(),
            scouted_players: BTreeSet::new(),
            scouting_assignments: BTreeMap::new(),
            scouting_reports: Vec::new(),
            next_scouting_report_id: 1,
            last_scouting_digest_on: None,
            wishlist_briefs: Vec::new(),
            wishlist_ping_seen: BTreeMap::new(),
            season_transfer_listed: BTreeSet::new(),
            season_listed_moved: BTreeSet::new(),
            economy_reports: Vec::new(),
            season_summaries: Vec::new(),
            match_details: BTreeMap::new(),
            match_identity_pulses: BTreeMap::new(),
            season_style: BTreeMap::new(),
            legacy_season_style: BTreeMap::new(),
            identity_history: Vec::new(),
            identity_midseason_checked: false,
            academy_stats: BTreeMap::new(),
            academy_matches_by_club: BTreeMap::new(),
            academy_goals_by_club: BTreeMap::new(),
            player_career_history: BTreeMap::new(),
            player_season_stints: BTreeMap::new(),
            player_honors: BTreeMap::new(),
            club_season_stats: BTreeMap::new(),
            club_records: BTreeMap::new(),
            player_club_totals: BTreeMap::new(),
            last_matchday_preview_fixture: None,
            season_facility_investment: 0,
            season_facility_upkeep: 0,
            finance: crate::finance::FinanceState::default(),
            cups: crate::cup::CupState::default(),
            monthly_player_stats: BTreeMap::new(),
            monthly_awards: Vec::new(),
            season_attribute_baselines: BTreeMap::new(),
            deadline_day: None,
            retraining_week_minutes: BTreeMap::new(),
            pair_starts: HashMap::new(),
            mentor_assignments: BTreeMap::new(),
            mentoring_progress: BTreeMap::new(),
            mentoring_season_gains: BTreeMap::new(),
            ai_managers: Vec::new(),
            manager_h2h: HashMap::new(),
            manager_sacking_log: Vec::new(),
            world_event_history: Vec::new(),
            league_meta_history: Vec::new(),
            league_tactical_shifts: Vec::new(),
            active_directive: None,
            directive_history: Vec::new(),
            season_wrapped_summaries: Vec::new(),
            user_managed_clubs: vec![user_club_id],
            former_club_players: Vec::new(),
            job_offers: Vec::new(),
            next_job_offer_id: 1,
            job_offer_january_season: None,
            job_offer_summer_season: None,
            club_captain_seasons: BTreeMap::new(),
            manager_reputation: 10,
            manager_midseason_reviewed_season: None,
            world_event_midseason_season: None,
            world_event_offseason_season: None,
            board_expectation_boost: BTreeMap::new(),
            fire_sale_listings: BTreeMap::new(),
            season_record_breaks: Vec::new(),
            active_chapter: None,
            completed_chapters: Vec::new(),
            pending_board_chapters: Vec::new(),
            board_confidence: BoardConfidence::default(),
            pending_stadium_discount_pct: 0,
            chapter_commercial_bonus_pct: 0,
            initial_season_start_year: season_start_year,
            nation_coefficients: Vec::new(),
            nation_dynamics: BTreeMap::new(),
            nation_dynamics_history: Vec::new(),
            legacy_player_names,
            rng: SplitMix64::new(seed ^ 0xC0DE_CAFE_1234_5678),
        };
        game.manager_reputation = game
            .world
            .club(user_club_id)
            .map_or(10, |club| (club.reputation / 2 + 5).clamp(5, 15));
        game.ensure_ai_managers();
        game.ensure_attribute_baselines();
        game.ensure_club_memory();
        game.ensure_storyline_data();
        game.ensure_nation_dynamics();
        game.initialize_finance_and_cups();
        game.finance.ledger_tracking_initialized = true;
        if game.finance.sponsor_offers.is_some() {
            let mut report = DayReport::new(game.date, game.date);
            game.finance.sponsor_offer_prompted = true;
            game.push_sponsor_offer_inbox(&mut report);
        }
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
    /// Initialize finance state and current-season cups for a new career or
    /// upgrade an older save. Idempotent: loading a current save changes nothing.
    pub(crate) fn initialize_finance_and_cups(&mut self) {
        self.ensure_finance_state();
        self.ensure_cups_current_season();
    }

    pub(crate) fn ensure_finance_state(&mut self) {
        use crate::finance::{ClubFinanceLedger, SponsorContract, SponsorOffers};
        let season = self.season_start_year;
        self.finance.initialize_club_ledgers(&self.world, season);
        let world_clubs: Vec<Club> = self.world.clubs.clone();
        let user_club_id = self.user_club_id;
        let pre_season = self.date.month() == 7 || self.date.month() == 8;
        if self.finance.sponsor_contracts.is_empty() && self.finance.sponsor_offers.is_none() {
            for club in &world_clubs {
                let tier = self
                    .world
                    .league(club.league_id)
                    .map_or(2, |league| league.tier);
                if club.id == user_club_id {
                    if pre_season {
                        self.finance.sponsor_offers =
                            Some(SponsorOffers::for_club(club, tier, season));
                    } else {
                        self.finance
                            .sponsor_contracts
                            .insert(club.id, SponsorContract::guaranteed_fallback(club, season));
                    }
                } else {
                    self.finance
                        .sponsor_contracts
                        .insert(club.id, SponsorContract::auto_for_ai(club, season));
                }
            }
        } else {
            // Partially populated legacy saves: fill any gaps deterministically.
            for club in &world_clubs {
                if club.id == user_club_id {
                    if !self.finance.sponsor_contracts.contains_key(&club.id)
                        && self.finance.sponsor_offers.is_none()
                    {
                        let tier = self
                            .world
                            .league(club.league_id)
                            .map_or(2, |league| league.tier);
                        if pre_season {
                            self.finance.sponsor_offers =
                                Some(SponsorOffers::for_club(club, tier, season));
                        } else {
                            self.finance.sponsor_contracts.insert(
                                club.id,
                                SponsorContract::guaranteed_fallback(club, season),
                            );
                        }
                    }
                } else {
                    self.finance
                        .sponsor_contracts
                        .entry(club.id)
                        .or_insert_with(|| SponsorContract::auto_for_ai(club, season));
                }
            }
        }
        for club in &world_clubs {
            let ledger = self
                .finance
                .ledgers
                .entry(club.id)
                .or_insert_with(|| ClubFinanceLedger::new(season));
            if ledger.season_start_year != season {
                *ledger = ClubFinanceLedger::new(season);
            }
        }
    }

    fn ensure_cups_current_season(&mut self) {
        crate::cup::ensure_current_season(self);
    }

    pub(crate) fn ledger_entry(
        &mut self,
        club_id: ClubId,
    ) -> &mut crate::finance::ClubFinanceLedger {
        let season = self.season_start_year;
        let ledger = self
            .finance
            .ledgers
            .entry(club_id)
            .or_insert_with(|| crate::finance::ClubFinanceLedger::new(season));
        if ledger.season_start_year != season {
            *ledger = crate::finance::ClubFinanceLedger::new(season);
        }
        ledger
    }

    fn push_sponsor_offer_inbox(&mut self, report: &mut DayReport) {
        let Some(offers) = self.finance.sponsor_offers.clone() else {
            return;
        };
        if offers.offers.is_empty() {
            return;
        }
        let club_name = self.user_club().name.clone();
        let first =
            "Your main sponsor deal needs a decision before the season settles.".to_string();
        let second = offers
            .offers
            .iter()
            .map(|offer| {
                format!(
                    "{}: {} for {} seasons",
                    offer.kind.label(),
                    money(offer.base_seasonal),
                    offer.seasons
                )
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let third = "Open Club → Finances to choose a deal.".to_string();
        self.push_inbox(
            report,
            InboxKind::SponsorOffer,
            format!("Main sponsor offers — {club_name}"),
            vec![first, second, third],
            vec![InboxEntity::club(self.user_club_id, club_name)],
        );
    }

    /// Choose one of the three pending main sponsor offers.
    pub fn choose_sponsor_deal(
        &mut self,
        kind: crate::finance::SponsorDealKind,
    ) -> Result<(), CareerError> {
        let offers = self.finance.sponsor_offers.clone().ok_or_else(|| {
            CareerError::InvalidState("no sponsor offers are pending".to_string())
        })?;
        let offer = offers
            .find(kind)
            .ok_or_else(|| CareerError::InvalidState("sponsor offer is not available".to_string()))?
            .clone();
        let contract = offer.to_contract(self.season_start_year);
        self.finance
            .sponsor_contracts
            .insert(self.user_club_id, contract);
        self.finance.sponsor_offers = None;
        self.finance.sponsor_offer_prompted = true;
        Ok(())
    }

    /// Pending main sponsor offers for the managed club, if any.
    pub fn sponsor_offers(&self) -> Option<&crate::finance::SponsorOffers> {
        self.finance.sponsor_offers.as_ref()
    }

    pub fn ticket_pricing(&self) -> crate::finance::TicketPricingPolicy {
        self.finance.ticket_pricing
    }

    /// Set the managed club's ticket pricing policy.
    pub fn set_ticket_pricing(
        &mut self,
        policy: crate::finance::TicketPricingPolicy,
    ) -> Result<(), CareerError> {
        if policy == crate::finance::TicketPricingPolicy::Premium
            && self.user_club().charter == Some(crate::charter::ClubCharter::FanOwned)
        {
            return Err(CareerError::InvalidState(
                "Fan Owned clubs are locked to Low or Standard ticket pricing".to_string(),
            ));
        }
        self.finance.ticket_pricing = policy;
        Ok(())
    }

    pub fn active_sponsor_contract(&self) -> crate::finance::SponsorContract {
        crate::finance::effective_sponsor_contract(self, self.user_club())
    }

    /// Set the managed club's captain and vice-captain.
    ///
    /// Passing `None` for either role falls back to deterministic auto-selection.
    pub fn set_club_captains(
        &mut self,
        captain_id: Option<PlayerId>,
        vice_captain_id: Option<PlayerId>,
    ) -> Result<(), CareerError> {
        let user_club_id = self.user_club_id;
        let validate_candidate =
            |game: &Game, player_id: PlayerId, role: &str| -> Result<(), CareerError> {
                let player = game.world.player(player_id).ok_or_else(|| {
                    CareerError::InvalidState(format!("player {player_id} does not exist"))
                })?;
                if player.club_id != Some(user_club_id) {
                    return Err(CareerError::InvalidState(format!(
                        "player {player_id} is not in the user squad"
                    )));
                }
                if player.squad_tier != SquadTier::Senior {
                    return Err(CareerError::InvalidState(format!(
                        "an academy player cannot be club {role}"
                    )));
                }
                Ok(())
            };

        let old_captain_id = self.user_club().captain_id;
        let captain = match captain_id {
            Some(player_id) => {
                validate_candidate(self, player_id, "captain")?;
                player_id
            }
            None => best_captain_for_club(&self.world, user_club_id).ok_or_else(|| {
                CareerError::InvalidState("the squad has no eligible captain".to_string())
            })?,
        };
        let vice_captain = match vice_captain_id {
            Some(player_id) => {
                validate_candidate(self, player_id, "vice-captain")?;
                if player_id == captain {
                    return Err(CareerError::InvalidState(
                        "captain and vice-captain must be different players".to_string(),
                    ));
                }
                player_id
            }
            None => {
                let mut candidates: Vec<&Player> = self
                    .world
                    .senior_players_of_club(user_club_id)
                    .filter(|player| player.id != captain)
                    .collect();
                candidates.sort_by_key(|player| {
                    (
                        std::cmp::Reverse(
                            i32::from(player.attributes.leadership) * 10
                                + i32::from(player.age) * 2
                                + i32::from(player.hidden.consistency) * 2,
                        ),
                        player.id,
                    )
                });
                candidates.first().map(|player| player.id).ok_or_else(|| {
                    CareerError::InvalidState("the squad has no eligible vice-captain".to_string())
                })?
            }
        };

        let old_captain = old_captain_id.and_then(|id| self.world.player(id).cloned());
        let new_captain = self.world.player(captain).cloned();
        let club_name = self.user_club().name.clone();
        {
            let club = self
                .world
                .clubs
                .iter_mut()
                .find(|club| club.id == user_club_id)
                .ok_or(CareerError::UnknownClub {
                    club_id: user_club_id,
                })?;
            club.captain_id = Some(captain);
            club.vice_captain_id = Some(vice_captain);
        }

        if old_captain_id != Some(captain) {
            if let (Some(old), Some(new)) = (old_captain, new_captain) {
                if old.id != new.id {
                    let old_apps = self
                        .player_club_totals
                        .get(&user_club_id)
                        .and_then(|players| players.get(&old.id))
                        .map_or(0, |total| total.apps);
                    let long_serving = old.age >= 29 || old_apps >= 40;
                    let young_graduate = new.age <= 22;
                    if long_serving || young_graduate {
                        let headline = if young_graduate {
                            format!("New captain: {} takes the armband", new.name)
                        } else {
                            format!("Captaincy change: {} steps down", old.name)
                        };
                        let first = if young_graduate {
                            format!(
                                "{} hands the armband to {} ({}, {}), a young graduate trusted with the dressing room.",
                                old.name, new.name, new.age, new.position.code()
                            )
                        } else {
                            format!(
                                "{} has served as {} captain with {} appearances and passes the armband on.",
                                old.name, club_name, old_apps
                            )
                        };
                        let second = if long_serving && young_graduate {
                            format!(
                                "The long-serving {} steps aside for academy graduate {} at {}.",
                                old.name, new.name, club_name
                            )
                        } else if young_graduate {
                            format!(
                                "The homegrown {} will lead {} for the foreseeable future.",
                                new.name, club_name
                            )
                        } else {
                            format!(
                                "{} ({}) now leads {} as the new club captain.",
                                new.name, new.age, club_name
                            )
                        };
                        let mut report = DayReport::new(self.date, self.date);
                        self.push_inbox(
                            &mut report,
                            InboxKind::BoardUpdate,
                            headline,
                            vec![first, second],
                            vec![
                                InboxEntity::player(new.id, new.name.clone()),
                                InboxEntity::player(old.id, old.name.clone()),
                                InboxEntity::club(user_club_id, club_name.clone()),
                            ],
                        );
                    }
                }
            }
        }
        Ok(())
    }

    /// Backfill support data for a save or world created before Phase 9, and
    /// upgrade identity data when loading saves written before calibration.
    ///
    /// Returns the number of players whose visible attributes had drifted far
    /// enough from their stored current ability to need a repair. A freshly
    /// generated world always returns zero.
    pub fn ensure_support_data(&mut self) -> u32 {
        let had_ai_managers = !self.ai_managers.is_empty();
        crate::generator::seed_world_support(&mut self.world);
        ensure_world_personality(&mut self.world);
        crate::finance::backfill_world_fanbases(&mut self.world);
        for player in &mut self.world.players {
            if player.secondary_positions.is_empty()
                && player.position != crate::Position::Goalkeeper
            {
                player.secondary_positions =
                    crate::seeded_secondary_positions(player.position, player.age);
            }
            if player.retraining_position.is_some_and(|target| {
                target == player.position || player.secondary_positions.contains(&target)
            }) {
                player.retraining_position = None;
                player.retraining_progress = 0;
            }
        }
        let backfilled_players = self.backfill_player_attribute_drift();
        ensure_world_rivalries(&mut self.world);
        self.ensure_club_memory();
        self.initialize_finance_and_cups();
        self.ensure_nation_dynamics();
        if self.initial_season_start_year == 0 {
            self.initial_season_start_year = self.season_start_year;
        }
        self.board_confidence.score = self.board_confidence.score.clamp(0, 100);
        self.pending_stadium_discount_pct = self.pending_stadium_discount_pct.min(25);
        self.chapter_commercial_bonus_pct = self.chapter_commercial_bonus_pct.min(25);
        self.nation_coefficients
            .retain(|record| self.world.nation(record.nation_id).is_some());
        self.nation_dynamics
            .retain(|nation_id, _| self.world.nation(*nation_id).is_some());
        crate::finance::backfill_legacy_ledgers(self);
        let max_report_id = self
            .scouting_reports
            .iter()
            .map(|report| report.id)
            .max()
            .unwrap_or(0);
        if self.next_scouting_report_id <= max_report_id {
            self.next_scouting_report_id = max_report_id.saturating_add(1);
        }
        if self.next_scouting_report_id == 0 {
            self.next_scouting_report_id = 1;
        }
        self.ensure_wishlist_state();
        let user_club_id = self.user_club_id;
        let valid_scouts: HashSet<StaffId> = self
            .world
            .staff
            .iter()
            .filter(|member| {
                member.role == StaffRole::Scout && member.club_id == Some(user_club_id)
            })
            .map(|member| member.id)
            .collect();
        self.scouting_assignments.retain(|scout_id, assignment| {
            assignment.scout_id == *scout_id && valid_scouts.contains(scout_id)
        });
        let ai_managed_clubs: HashSet<ClubId> = if had_ai_managers {
            self.ai_managers
                .iter()
                .filter_map(|manager| manager.club_id)
                .collect()
        } else {
            HashSet::new()
        };
        for club in &mut self.world.clubs {
            let refresh_axes = !had_ai_managers || !ai_managed_clubs.contains(&club.id);
            if let Some(identity) = &mut club.identity {
                if refresh_axes && identity.preset != IdentityPreset::Custom {
                    identity.axes = identity.preset.axes();
                }
            }
        }
        self.ensure_ai_managers();
        if self.manager_reputation == 0 {
            self.manager_reputation = default_manager_reputation();
        }
        self.manager_reputation = self.manager_reputation.clamp(1, 20);
        let manager_ids: HashSet<AiManagerId> =
            self.ai_managers.iter().map(|manager| manager.id).collect();
        self.manager_h2h
            .retain(|manager_id, _| manager_ids.contains(manager_id));
        self.world_event_history.retain(|record| {
            if record.kind.is_economic_weather() {
                record.club_id == 0
                    && record
                        .nation_id
                        .is_none_or(|nation_id| self.world.nation(nation_id).is_some())
            } else {
                self.world.club(record.club_id).is_some()
            }
        });
        self.fire_sale_listings.retain(|player_id, discount| {
            self.world
                .player(*player_id)
                .is_some_and(|player| player.club_id.is_some())
                && (1..=100).contains(discount)
        });
        for pair in self.match_identity_pulses.values_mut() {
            for pulse in [&mut pair.home, &mut pair.away] {
                if pulse.intent_score == 0 && pulse.outcome_score == 0 {
                    pulse.verdict = crate::identity::IdentityVerdict::Legacy;
                    pulse.verdict_detail =
                        "Legacy pulse — recorded before intent/outcome tracking.".to_string();
                }
            }
        }
        let existing_players: HashSet<PlayerId> =
            self.world.players.iter().map(|player| player.id).collect();
        self.mentoring_progress
            .retain(|player_id, _| existing_players.contains(player_id));
        self.mentoring_season_gains
            .retain(|player_id, _| existing_players.contains(player_id));
        let valid_clubs: HashSet<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        self.loans.retain(|loan| {
            existing_players.contains(&loan.player_id)
                && valid_clubs.contains(&loan.parent_club_id)
                && valid_clubs.contains(&loan.borrowing_club_id)
                && loan.parent_club_id != loan.borrowing_club_id
                && self
                    .world
                    .player(loan.player_id)
                    .is_some_and(|player| player.club_id == Some(loan.borrowing_club_id))
        });
        let active_loan_ids: HashSet<PlayerId> =
            self.loans.iter().map(|loan| loan.player_id).collect();
        self.loan_list.retain(|player_id| {
            !active_loan_ids.contains(player_id)
                && self
                    .world
                    .player(*player_id)
                    .is_some_and(|player| player.club_id == Some(user_club_id))
        });
        self.loan_offers.retain(|offer| {
            existing_players.contains(&offer.player_id)
                && valid_clubs.contains(&offer.from_club_id)
                && valid_clubs.contains(&offer.to_club_id)
                && !active_loan_ids.contains(&offer.player_id)
        });
        let max_loan_offer_id = self
            .loan_offers
            .iter()
            .map(|offer| offer.id)
            .max()
            .unwrap_or(0);
        if self.next_loan_offer_id <= max_loan_offer_id {
            self.next_loan_offer_id = max_loan_offer_id.saturating_add(1);
        }
        if self.next_loan_offer_id == 0 {
            self.next_loan_offer_id = 1;
        }
        self.pending_transfers.retain(|transfer| {
            existing_players.contains(&transfer.player_id)
                && valid_clubs.contains(&transfer.from_club_id)
                && valid_clubs.contains(&transfer.to_club_id)
                && transfer.from_club_id != transfer.to_club_id
                && !active_loan_ids.contains(&transfer.player_id)
                && (1..=5).contains(&transfer.contract_years)
                && transfer.wage > 0
        });
        self.prune_mentor_assignments();
        self.ensure_storyline_data();
        self.ensure_attribute_baselines();
        backfilled_players
    }

    /// Repair hand-edited players whose visible attributes no longer describe
    /// their stored current ability.
    ///
    /// A save written before the in-game editor could carry `current_ability`
    /// and attributes from different eras of a career. Drift below the
    /// conservative [`crate::CA_ATTRIBUTE_DRIFT_THRESHOLD`] is treated as
    /// ordinary noise; anything wider is rescaled back onto the stored CA while
    /// preserving the player's positional shape. Returns the repaired count.
    pub fn backfill_player_attribute_drift(&mut self) -> u32 {
        let mut backfilled = 0u32;
        for player in &mut self.world.players {
            let drift = player
                .hidden
                .current_ability
                .abs_diff(crate::implied_ca_from_attributes(player));
            if drift >= crate::CA_ATTRIBUTE_DRIFT_THRESHOLD {
                crate::scale_attributes_to_ca(player, player.hidden.current_ability);
                backfilled = backfilled.saturating_add(1);
            }
        }
        backfilled
    }

    // ----- Attribute snapshots and development notes -----------------------

    /// Fill in missing attribute baselines without touching existing ones.
    /// Legacy saves therefore start at zero deltas until the next rollover,
    /// while retired players are pruned from the map.
    pub fn ensure_attribute_baselines(&mut self) {
        let existing: HashSet<PlayerId> =
            self.world.players.iter().map(|player| player.id).collect();
        self.season_attribute_baselines
            .retain(|player_id, _| existing.contains(player_id));
        for player in &self.world.players {
            self.season_attribute_baselines
                .entry(player.id)
                .or_insert(player.attributes);
        }
    }

    /// Snapshot current attributes before annual development so the new season
    /// shows the exact change applied at rollover (and during the season).
    fn snapshot_attribute_baselines_before_development(&mut self) {
        self.season_attribute_baselines = self
            .world
            .players
            .iter()
            .map(|player| (player.id, player.attributes))
            .collect();
    }

    /// Exact changes for every attribute against the stored season snapshot.
    pub fn attribute_deltas_for_player(&self, player_id: PlayerId) -> AttributeDeltas {
        let Some(player) = self.world.player(player_id) else {
            return AttributeDeltas::default();
        };
        let baseline = self
            .season_attribute_baselines
            .get(&player_id)
            .unwrap_or(&player.attributes);
        player.attributes.deltas_from(baseline)
    }

    /// Short, explainable development line for a managed player.
    pub fn development_note_for_player(&self, player: &Player) -> Option<String> {
        if player.club_id != Some(self.user_club_id) {
            return None;
        }
        let facilities = self.club_facilities(self.user_club_id);
        let is_academy = player.squad_tier == SquadTier::Academy;
        let goalkeeper = player.position == crate::Position::Goalkeeper;
        let (facility_label, level, coach_label, coach_rating) = if is_academy {
            (
                "Youth Academy",
                facilities.youth_level,
                "Head of Youth",
                self.staff_rating(self.user_club_id, StaffRole::HeadOfYouth),
            )
        } else {
            (
                "Training Ground",
                facilities.training_level,
                if goalkeeper {
                    "Goalkeeping Coach"
                } else {
                    "First-Team Coach"
                },
                self.staff_rating(
                    self.user_club_id,
                    if goalkeeper {
                        StaffRole::GoalkeepingCoach
                    } else {
                        StaffRole::FirstTeamCoach
                    },
                ),
            )
        };
        let coach_text = if coach_rating > 0 {
            format!("{coach_label} ({coach_rating})")
        } else {
            format!("{coach_label} vacant")
        };
        let support = format!("{facility_label} Lv. {level} + {coach_text}");
        let deltas = self.attribute_deltas_for_player(player.id);
        let total = deltas.total();
        let room = player
            .hidden
            .potential
            .saturating_sub(player.hidden.current_ability);

        let base = if player.age >= 31 || deltas.physical_total() < 0 {
            format!("Age-related physical decline — {support}")
        } else if total > 0 {
            let label = if total >= 2 {
                "Developing well"
            } else {
                "Improving"
            };
            format!("{label} — {support}")
        } else if total < 0 {
            format!("Declining — {support}")
        } else if player.age >= 28 || room == 0 {
            format!("Peaking — {support}")
        } else if player.age <= 24 {
            format!("Developing — {support}")
        } else {
            format!("Steady — {support}")
        };
        match self.mentor_for_player(player) {
            Some(mentor) => {
                let club = self.user_club();
                let badge = if club.captain_id == Some(mentor.id) {
                    " (C)"
                } else if club.vice_captain_id == Some(mentor.id) {
                    " (VC)"
                } else {
                    ""
                };
                Some(format!("{base} · Mentored by {}{badge}", mentor.name))
            }
            None => Some(base),
        }
    }

    /// The active mentor for a young player, if the weekly pass assigned one.
    pub fn mentor_for_player(&self, player: &Player) -> Option<&Player> {
        if player.age > 21 {
            return None;
        }
        let mentor_id = self.mentor_assignments.get(&player.id).copied()?;
        let mentor = self.world.player(mentor_id)?;
        if player.club_id.is_none()
            || mentor.club_id != player.club_id
            || mentor.position.group() != player.position.group()
        {
            return None;
        }
        Some(mentor)
    }

    /// Drop mentoring links that no longer match a same-club, same-group pair.
    pub(crate) fn prune_mentor_assignments(&mut self) {
        let world = &self.world;
        self.mentor_assignments.retain(|mentee_id, mentor_id| {
            world
                .player(*mentee_id)
                .zip(world.player(*mentor_id))
                .is_some_and(|(mentee, mentor)| {
                    mentee.club_id.is_some()
                        && mentee.club_id == mentor.club_id
                        && mentee.age <= 21
                        && mentee.position.group() == mentor.position.group()
                })
        });
        let active: HashSet<PlayerId> = self.mentor_assignments.keys().copied().collect();
        self.mentoring_progress
            .retain(|player_id, _| active.contains(player_id));
    }

    // ----- Monthly award accessors ----------------------------------------

    pub fn latest_monthly_awards_for_league(&self, league_id: LeagueId) -> Option<&MonthlyAwards> {
        self.monthly_awards
            .iter()
            .rev()
            .find(|awards| awards.league_id == league_id)
    }

    pub fn monthly_awards_for_player(&self, player_id: PlayerId) -> Vec<&MonthlyAwards> {
        self.monthly_awards
            .iter()
            .filter(|awards| {
                awards
                    .player_of_month
                    .as_ref()
                    .is_some_and(|winner| winner.player_id == player_id)
            })
            .collect()
    }

    pub fn monthly_award_count_for_player(&self, player_id: PlayerId) -> u32 {
        self.monthly_awards_for_player(player_id).len() as u32
    }

    pub fn latest_monthly_award_for_player(&self, player_id: PlayerId) -> Option<&MonthlyAwards> {
        self.monthly_awards.iter().rev().find(|awards| {
            awards
                .player_of_month
                .as_ref()
                .is_some_and(|winner| winner.player_id == player_id)
        })
    }

    // ----- Club records, rivalries, and memory -----------------------------

    /// Seed rivalries and rebuild record books for legacy saves on load.
    /// Idempotent: a save that already carries record data is left untouched
    /// apart from filling missing club keys.
    pub fn ensure_club_memory(&mut self) {
        ensure_world_rivalries(&mut self.world);
        let club_ids: Vec<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        if self.player_club_totals.is_empty() {
            let mut totals = BTreeMap::new();
            {
                let world = &self.world;
                crate::club_memory::backfill_player_totals(
                    &mut totals,
                    &self.player_career_history,
                    &self.player_season_stints,
                    &self.player_stats,
                    self.season_start_year,
                    |player_id| {
                        world.player(player_id).map_or_else(
                            || format!("Player {player_id}"),
                            |player| player.name.clone(),
                        )
                    },
                );
            }
            self.player_club_totals = totals;
        }
        if self.club_records.is_empty() {
            let season_label = self.season_label();
            let current_year = self.season_start_year;
            let mut records: BTreeMap<ClubId, ClubRecords> = club_ids
                .iter()
                .map(|club_id| (*club_id, ClubRecords::default()))
                .collect();

            for (club_id, players) in &self.player_club_totals {
                let Some(record) = records.get_mut(club_id) else {
                    continue;
                };
                for total in players.values() {
                    record.record_appearance(
                        *club_id,
                        total.player_id,
                        &total.player_name,
                        total.apps,
                    );
                    record.record_goal_total(
                        *club_id,
                        total.player_id,
                        &total.player_name,
                        total.goals,
                    );
                }
            }

            let mut season_rows: Vec<(ClubId, PlayerId, String, u32)> = Vec::new();
            for (player_id, rows) in &self.player_career_history {
                for row in rows {
                    if let Some(club_id) = row.club_id {
                        if row.goals > 0 {
                            season_rows.push((
                                club_id,
                                *player_id,
                                row.season.clone(),
                                u32::from(row.goals),
                            ));
                        }
                    }
                }
            }
            for (player_id, stints) in &self.player_season_stints {
                let has_current_history =
                    self.player_career_history
                        .get(player_id)
                        .is_some_and(|rows| {
                            rows.iter().any(|row| row.season_start_year == current_year)
                        });
                if has_current_history {
                    continue;
                }
                let current_stints: Vec<_> = stints
                    .iter()
                    .filter(|row| row.season_start_year == current_year)
                    .collect();
                if !current_stints.is_empty() {
                    for row in current_stints {
                        if let Some(club_id) = row.club_id {
                            if row.goals > 0 {
                                season_rows.push((
                                    club_id,
                                    *player_id,
                                    row.season.clone(),
                                    u32::from(row.goals),
                                ));
                            }
                        }
                    }
                } else if let Some(stats) = self.player_stats.get(player_id) {
                    if let Some(club_id) = stats.club_id {
                        if stats.goals > 0 {
                            season_rows.push((
                                club_id,
                                *player_id,
                                season_label.clone(),
                                u32::from(stats.goals),
                            ));
                        }
                    }
                }
            }
            for (player_id, stats) in &self.player_stats {
                let has_current_history =
                    self.player_career_history
                        .get(player_id)
                        .is_some_and(|rows| {
                            rows.iter().any(|row| row.season_start_year == current_year)
                        });
                let has_stint = self
                    .player_season_stints
                    .get(player_id)
                    .is_some_and(|rows| {
                        rows.iter().any(|row| row.season_start_year == current_year)
                    });
                if has_current_history || has_stint {
                    continue;
                }
                if let Some(club_id) = stats.club_id {
                    if stats.goals > 0 {
                        season_rows.push((
                            club_id,
                            *player_id,
                            season_label.clone(),
                            u32::from(stats.goals),
                        ));
                    }
                }
            }
            for (club_id, player_id, season, goals) in season_rows {
                let name = self.player_name(player_id);
                if let Some(record) = records.get_mut(&club_id) {
                    record.record_season_goals(club_id, player_id, &name, goals, &season);
                }
            }

            for transfer in &self.transfer_history {
                if transfer.fee <= 0 {
                    continue;
                }
                let season = Season::new(transfer.season_start_year).label();
                if let Some(record) = records.get_mut(&transfer.to_club_id) {
                    record.record_transfer_paid(
                        transfer.to_club_id,
                        transfer.player_id,
                        &transfer.player_name,
                        transfer.fee,
                        &season,
                        transfer.from_club_id,
                        &transfer.from_club_name,
                    );
                }
                if let Some(from_club_id) = transfer.from_club_id {
                    if let Some(record) = records.get_mut(&from_club_id) {
                        record.record_transfer_received(
                            from_club_id,
                            transfer.player_id,
                            &transfer.player_name,
                            transfer.fee,
                            &season,
                            Some(transfer.to_club_id),
                            &transfer.to_club_name,
                        );
                    }
                }
            }

            let fixtures: Vec<Fixture> = self
                .world
                .fixtures
                .iter()
                .filter(|fixture| fixture.result.is_some())
                .cloned()
                .collect();
            for fixture in fixtures {
                let Some(result) = fixture.result else {
                    continue;
                };
                let competition = self.fixture_competition_label(&fixture);
                let home_name = self.club_name(fixture.home_club_id);
                let away_name = self.club_name(fixture.away_club_id);
                if let Some(record) = records.get_mut(&fixture.home_club_id) {
                    record.record_match_result(
                        fixture.home_club_id,
                        fixture.away_club_id,
                        &away_name,
                        result.home_goals,
                        result.away_goals,
                        &competition,
                        fixture.date,
                        Some(fixture.id),
                    );
                }
                if let Some(record) = records.get_mut(&fixture.away_club_id) {
                    record.record_match_result(
                        fixture.away_club_id,
                        fixture.home_club_id,
                        &home_name,
                        result.away_goals,
                        result.home_goals,
                        &competition,
                        fixture.date,
                        Some(fixture.id),
                    );
                }
            }

            let current_played = self.world.fixtures.iter().any(|fixture| {
                fixture.season_start_year == current_year && fixture.result.is_some()
            });
            if current_played {
                let table_rows: Vec<(ClubId, u8, u16, String)> = self
                    .tables
                    .iter()
                    .flat_map(|(league_id, table)| {
                        let tier = self
                            .world
                            .league(*league_id)
                            .map_or(0, |league| league.tier);
                        table
                            .rows
                            .iter()
                            .map(move |row| {
                                (row.club_id, tier, row.position, table.season_label.clone())
                            })
                            .collect::<Vec<_>>()
                    })
                    .collect();
                for (club_id, tier, position, season) in table_rows {
                    if let Some(record) = records.get_mut(&club_id) {
                        record.record_league_finish(club_id, tier, position, &season);
                    }
                }
            }
            self.club_records = records;
        } else {
            for club_id in club_ids {
                self.club_records.entry(club_id).or_default();
            }
        }
    }

    /// Record book for any club, defaulting to an empty book when not seeded.
    pub fn club_records_for(&self, club_id: ClubId) -> ClubRecords {
        self.club_records.get(&club_id).cloned().unwrap_or_default()
    }

    fn fixture_competition_label(&self, fixture: &Fixture) -> String {
        match fixture.competition {
            crate::FixtureCompetition::League => self
                .world
                .league(fixture.league_id)
                .map_or_else(|| "League".to_string(), |league| league.name.clone()),
            crate::FixtureCompetition::DomesticCup => self.cup_descriptor(fixture).0,
            crate::FixtureCompetition::ContinentalCup => self.cup_descriptor(fixture).0,
        }
    }

    // ----- Club identity and style map -------------------------------------

    /// The club's identity, falling back to its deterministic seeded default
    /// for worlds loaded before identity data existed.
    pub fn club_identity(&self, club_id: ClubId) -> ClubIdentity {
        if let Some(club) = self.world.club(club_id) {
            if let Some(identity) = &club.identity {
                return identity.clone();
            }
            let nation_code = self
                .world
                .nation(club.nation_id)
                .map_or("", |nation| nation.code.as_str());
            return crate::identity::seed_ai_identity(
                club.id,
                club.reputation,
                nation_code,
                default_formation_for_club(club.id),
            );
        }
        ClubIdentity::from_preset(IdentityPreset::PragmaticGrind, SquadEthos::BalancedCore)
    }

    /// Rolling season actual style versus target for any club.
    pub fn club_style_profile(&self, club_id: ClubId) -> ActualStyleProfile {
        let identity = self.club_identity(club_id);
        season_style_profile(&identity, self.season_style.get(&club_id))
    }

    /// Archived identity snapshots for the managed club, oldest first.
    pub fn club_identity_history(&self) -> &[ClubIdentityHistoryEntry] {
        &self.identity_history
    }

    /// One club's identity pulse from a completed fixture, if it was measured.
    pub fn match_identity_pulse(
        &self,
        fixture_id: FixtureId,
        club_id: ClubId,
    ) -> Option<&MatchIdentityPulse> {
        let pair = self.match_identity_pulses.get(&fixture_id)?;
        if pair.home.club_id == club_id {
            Some(&pair.home)
        } else if pair.away.club_id == club_id {
            Some(&pair.away)
        } else {
            None
        }
    }

    /// Replace a club's identity after validating its axes.
    pub fn set_club_identity(
        &mut self,
        club_id: ClubId,
        identity: ClubIdentity,
    ) -> Result<ClubIdentity, CareerError> {
        identity.validate().map_err(CareerError::InvalidState)?;
        let club = self
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == club_id)
            .ok_or(CareerError::UnknownClub { club_id })?;
        club.identity = Some(identity.clone());
        Ok(identity)
    }

    /// Update the managed club's identity. A modelled preset refreshes the
    /// target axes; Custom keeps the supplied (clamped) axes.
    pub fn set_user_identity(
        &mut self,
        preset: IdentityPreset,
        custom_axes: Option<TacticalAxes>,
        squad_ethos: SquadEthos,
    ) -> Result<ClubIdentity, CareerError> {
        let current = self.club_identity(self.user_club_id);
        let axes = match (preset, custom_axes) {
            (IdentityPreset::Custom, Some(axes)) => axes.clamped(),
            (IdentityPreset::Custom, None) => current.axes,
            _ => preset.axes(),
        };
        let identity = ClubIdentity::new(preset, axes, squad_ethos);
        self.set_club_identity(self.user_club_id, identity)
    }

    /// League-average positional baselines for the managed club's division.
    pub fn identity_fit_baseline(&self) -> IdentityFitBaseline {
        IdentityFitBaseline::for_league(&self.world, self.user_league_id())
    }

    /// Transparent fit of a player against the managed club's identity.
    pub fn identity_fit_for_player(&self, player: &Player) -> IdentityFit {
        let identity = self.club_identity(self.user_club_id);
        let baseline = self.identity_fit_baseline();
        evaluate_identity_fit_with_baseline(player, &identity, &baseline)
    }

    /// Transparent fit using a precomputed positional baseline.
    pub fn identity_fit_with_baseline(
        &self,
        player: &Player,
        baseline: &IdentityFitBaseline,
    ) -> IdentityFit {
        let identity = self.club_identity(self.user_club_id);
        evaluate_identity_fit_with_baseline(player, &identity, baseline)
    }

    /// Transparent fit of a player id against the managed club's identity.
    pub fn identity_fit(&self, player_id: PlayerId) -> Option<IdentityFit> {
        let player = self.world.player(player_id)?;
        Some(self.identity_fit_for_player(player))
    }

    /// True once a club has at least five league matches and >=75% alignment.
    pub fn identity_perk_active(&self, club_id: ClubId) -> bool {
        self.club_style_profile(club_id).perk_active
    }

    fn team_identity_metrics(
        &self,
        team: &MatchTeam,
        ratings: &[PlayerMatchRating],
    ) -> (f32, u16, u16) {
        let mut age_sum = 0.0f32;
        let mut age_count = 0u32;
        for player_id in &team.starters {
            if let Some(player) = self.world.player(*player_id) {
                age_sum += f32::from(player.age);
                age_count += 1;
            }
        }
        let average_age = if age_count == 0 {
            0.0
        } else {
            age_sum / age_count as f32
        };
        let mut u23_minutes = 0u32;
        let mut total_minutes = 0u32;
        for rating in ratings
            .iter()
            .filter(|rating| rating.club_id == team.club_id)
        {
            total_minutes = total_minutes.saturating_add(u32::from(rating.minutes));
            if let Some(player) = self.world.player(rating.player_id) {
                if player.age <= 23 || player.squad_tier == SquadTier::Academy {
                    u23_minutes = u23_minutes.saturating_add(u32::from(rating.minutes));
                }
            }
        }
        (
            average_age,
            u23_minutes.min(u32::from(u16::MAX)) as u16,
            total_minutes.min(u32::from(u16::MAX)) as u16,
        )
    }

    fn record_match_identity(&mut self, played: &PlayedFixture, ratings: &[PlayerMatchRating]) {
        let home_possession = played.report.stats.home_possession_percent();
        let away_possession = 100.0 - home_possession;
        let home_metrics = self.team_identity_metrics(&played.home_team, ratings);
        let away_metrics = self.team_identity_metrics(&played.away_team, ratings);
        let home_identity = self.club_identity(played.home_club_id);
        let away_identity = self.club_identity(played.away_club_id);
        let home_pulse = build_match_identity_pulse(
            played.home_club_id,
            &home_identity,
            played.home_team.tactics,
            &played.report.stats.home,
            home_possession,
            home_metrics.0,
            home_metrics.1,
            home_metrics.2,
        );
        let away_pulse = build_match_identity_pulse(
            played.away_club_id,
            &away_identity,
            played.away_team.tactics,
            &played.report.stats.away,
            away_possession,
            away_metrics.0,
            away_metrics.1,
            away_metrics.2,
        );
        let home_legacy_axes = legacy_measure_match_axes(
            played.home_team.tactics,
            &played.report.stats.home,
            home_possession,
        );
        let away_legacy_axes = legacy_measure_match_axes(
            played.away_team.tactics,
            &played.report.stats.away,
            away_possession,
        );
        for (club_id, pulse, legacy_axes, metrics) in [
            (
                played.home_club_id,
                home_pulse.clone(),
                home_legacy_axes,
                home_metrics,
            ),
            (
                played.away_club_id,
                away_pulse.clone(),
                away_legacy_axes,
                away_metrics,
            ),
        ] {
            self.season_style
                .entry(club_id)
                .or_default()
                .record(pulse.axes, metrics.0, metrics.1, metrics.2);
            self.legacy_season_style.entry(club_id).or_default().record(
                legacy_axes,
                metrics.0,
                metrics.1,
                metrics.2,
            );
        }
        self.match_identity_pulses.insert(
            played.fixture_id,
            MatchIdentityPulsePair {
                home: home_pulse,
                away: away_pulse,
            },
        );
    }

    fn maybe_identity_midseason_note(&mut self, report: &mut DayReport) {
        if self.identity_midseason_checked {
            return;
        }
        let Some(row) = self.user_table().row(self.user_club_id) else {
            return;
        };
        let played = row.played;
        if played < 19 {
            return;
        }
        self.identity_midseason_checked = true;
        let profile = self.club_style_profile(self.user_club_id);
        if profile.matches < 5 || profile.alignment_score >= 65 {
            return;
        }
        let identity = self.club_identity(self.user_club_id);
        let Some((axis, actual, target)) = identity.adjacent_axis(&profile) else {
            return;
        };
        let assistant_member = self
            .world
            .staff_of_club(self.user_club_id)
            .find(|member| member.role == StaffRole::AssistantManager)
            .cloned();
        let assistant = assistant_member.as_ref().map_or_else(
            || "Assistant Manager".to_string(),
            |member| member.name.clone(),
        );
        let club_name = self.user_club().name.clone();
        let wanted = if actual < target {
            axis.right_label()
        } else {
            axis.left_label()
        };
        let first = format!(
            "{assistant}: our identity alignment is {}% — {} is {} against a target of {}.",
            profile.alignment_score,
            axis.label().to_lowercase(),
            actual,
            target
        );
        let second = format!(
            "{} asks for {}; adjust the tactics or the style map to close the gap.",
            identity.preset.label(),
            wanted.to_lowercase()
        );
        let mut entities = vec![InboxEntity::club(self.user_club_id, club_name)];
        if let Some(member) = assistant_member {
            entities.push(InboxEntity::staff(member.id, member.name));
        }
        self.push_inbox(
            report,
            InboxKind::IdentityReview,
            format!("Assistant's identity note — Matchday {played}"),
            vec![first, second],
            entities,
        );
    }

    fn archive_season_identity(&mut self, summary: &SeasonSummary, report: &mut DayReport) {
        let identity = self.club_identity(self.user_club_id);
        let profile = self.club_style_profile(self.user_club_id);
        if profile.matches == 0 {
            return;
        }
        let entry = ClubIdentityHistoryEntry {
            season_start_year: self.season_start_year,
            season_label: summary.season_label.clone(),
            club_id: Some(self.user_club_id),
            preset: identity.preset,
            target_axes: identity.axes,
            actual_axes: profile.axes,
            squad_ethos: identity.squad_ethos,
            alignment_score: profile.alignment_score,
            league_position: (summary.user_position > 0).then_some(summary.user_position),
        };
        if let Some(existing) = self
            .identity_history
            .iter_mut()
            .find(|entry| entry.season_start_year == self.season_start_year)
        {
            *existing = entry;
        } else {
            self.identity_history.push(entry);
        }
        let club_name = self.user_club().name.clone();
        let first = format!(
            "{club_name} finished {} with {}% alignment to {} · {}.",
            ordinal(summary.user_position),
            profile.alignment_score,
            identity.preset.label(),
            identity.squad_ethos.label()
        );
        let second = match identity.adjacent_axis(&profile) {
            Some((axis, actual, target)) if actual != target => format!(
                "Biggest gap: {} at {} against a target of {}.",
                axis.label().to_lowercase(),
                actual,
                target
            ),
            _ => "The style map is on target across all four axes.".to_string(),
        };
        self.push_inbox(
            report,
            InboxKind::IdentityReview,
            format!("Identity review — {}", summary.season_label),
            vec![first, second],
            vec![InboxEntity::club(self.user_club_id, club_name)],
        );
    }

    /// Youth matches played by one club's academy this season.
    ///
    /// Older saves have no club-scoped map; fall back to the current academy
    /// roster's appearance count so the header still reflects that club.
    pub fn academy_matches_for(&self, club_id: ClubId) -> u32 {
        if let Some(matches) = self.academy_matches_by_club.get(&club_id) {
            return *matches;
        }
        self.academy_fallback_totals(club_id).0
    }

    /// Youth goals scored by one club's academy this season.
    pub fn academy_goals_for(&self, club_id: ClubId) -> u32 {
        if let Some(goals) = self.academy_goals_by_club.get(&club_id) {
            return *goals;
        }
        self.academy_fallback_totals(club_id).1
    }

    fn academy_fallback_totals(&self, club_id: ClubId) -> (u32, u32) {
        let mut matches = 0u32;
        let mut goals = 0u32;
        for player in self.world.academy_players_of_club(club_id) {
            if let Some(line) = self.academy_stats.get(&player.id) {
                matches = matches.max(u32::from(line.apps));
                goals = goals.saturating_add(u32::from(line.goals));
            }
        }
        (matches, goals)
    }

    // ----- Club operations: staff, academy, facilities ---------------------

    pub fn club_facilities(&self, club_id: ClubId) -> ClubFacilities {
        self.world
            .facilities_of_club(club_id)
            .cloned()
            .unwrap_or_else(|| {
                let reputation = self.world.club(club_id).map_or(10, |club| club.reputation);
                crate::operations::default_club_facilities(club_id, reputation)
            })
    }

    pub fn staff_rating(&self, club_id: ClubId, role: StaffRole) -> u8 {
        self.world.staff_rating(club_id, role)
    }

    pub fn staff_wage_bill(&self, club_id: ClubId) -> u32 {
        self.world
            .staff_of_club(club_id)
            .map(|member| member.wage_weekly)
            .sum()
    }

    pub fn staff_wage_bill_including_players(&self, club_id: ClubId) -> u32 {
        self.staff_wage_bill(club_id).saturating_add(
            self.world
                .senior_players_of_club(club_id)
                .map(|player| player.wage)
                .sum(),
        )
    }

    pub fn facility_upkeep_weekly(&self, club_id: ClubId) -> u32 {
        let facilities = self.club_facilities(club_id);
        let capacity = self
            .world
            .club(club_id)
            .map_or(0, |club| club.stadium.capacity);
        weekly_facility_upkeep(&facilities, capacity)
    }

    /// Maximum scouts the club's Scouting Network facility can support.
    pub fn scout_cap(&self, club_id: ClubId) -> usize {
        max_scouts_for_level(self.club_facilities(club_id).scouting_level)
    }

    pub fn scout_count(&self, club_id: ClubId) -> usize {
        scout_count_for_club(&self.world.staff, club_id)
    }

    /// The best employed scout, used to scale manual scouting briefs.
    pub fn best_scout(&self, club_id: ClubId) -> Option<&Staff> {
        best_scout_for_club(&self.world.staff, club_id)
    }

    /// Hire a staff member, replacing the current holder of that role.
    ///
    /// Poaching from another club costs a small compensation fee; the old club
    /// receives it and the incoming staff member signs a fresh three-year deal.
    pub fn hire_staff(&mut self, staff_id: StaffId, club_id: ClubId) -> Result<Staff, CareerError> {
        let club = self
            .world
            .club(club_id)
            .ok_or(CareerError::UnknownClub { club_id })?;
        let staff_index = self
            .world
            .staff
            .iter()
            .position(|member| member.id == staff_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("staff member {staff_id} does not exist"))
            })?;
        let incoming = self.world.staff[staff_index].clone();
        if incoming.club_id == Some(club_id) {
            return Err(CareerError::InvalidState(
                "that staff member already works for this club".to_string(),
            ));
        }
        if incoming.role == StaffRole::Scout {
            let facilities = self.club_facilities(club_id);
            let cap = max_scouts_for_level(facilities.scouting_level);
            let employed = scout_count_for_club(&self.world.staff, club_id);
            if employed >= cap {
                return Err(CareerError::InvalidState(format!(
                    "the scouting network supports at most {cap} scouts at level {}; upgrade the Scouting Network to hire more",
                    facilities.scouting_level
                )));
            }
        }
        let compensation = incoming.compensation();
        if club.balance < compensation {
            return Err(CareerError::InvalidState(format!(
                "the club cannot afford a {} compensation fee",
                money(compensation)
            )));
        }

        // Backroom roles are single-holder; scouts form a capped pool instead.
        let previous = if incoming.role == StaffRole::Scout {
            None
        } else {
            self.world
                .staff
                .iter()
                .position(|member| member.club_id == Some(club_id) && member.role == incoming.role)
        };
        if let Some(previous_index) = previous {
            self.world.staff[previous_index].club_id = None;
        }
        let previous_club = incoming.club_id;
        if compensation > 0 {
            if let Some(previous_club_id) = previous_club {
                if let Some(old_club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|club| club.id == previous_club_id)
                {
                    old_club.balance = old_club.balance.saturating_add(compensation);
                }
                let ledger = self.ledger_entry(previous_club_id);
                ledger.commercial = ledger.commercial.saturating_add(compensation);
            }
            if let Some(new_club) = self.world.clubs.iter_mut().find(|club| club.id == club_id) {
                new_club.balance = new_club.balance.saturating_sub(compensation);
            }
            let ledger = self.ledger_entry(club_id);
            ledger.operations = ledger.operations.saturating_add(compensation);
            self.season_facility_investment =
                self.season_facility_investment.saturating_add(compensation);
        }
        let signed = &mut self.world.staff[staff_index];
        signed.club_id = Some(club_id);
        signed.contract_expiry = GameDate::new(self.season_start_year.saturating_add(3), 6, 30)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        let signed = signed.clone();
        self.world
            .validate()
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        Ok(signed)
    }

    /// Release a staff member to the open market.
    pub fn release_staff(&mut self, staff_id: StaffId) -> Result<Staff, CareerError> {
        let member = self
            .world
            .staff
            .iter_mut()
            .find(|member| member.id == staff_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("staff member {staff_id} does not exist"))
            })?;
        member.club_id = None;
        member.contract_expiry = GameDate::new(self.season_start_year.saturating_add(1), 6, 30)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        let released = member.clone();
        if released.role == StaffRole::Scout {
            self.scouting_assignments.remove(&staff_id);
        }
        Ok(released)
    }

    /// Start a facility project for the user's club, or any club when used by
    /// the AI investment pass.
    pub fn start_facility_upgrade(
        &mut self,
        club_id: ClubId,
        track: FacilityTrack,
    ) -> Result<FacilityProject, CareerError> {
        self.start_facility_upgrade_for(club_id, track, true)
    }

    pub fn start_facility_upgrade_for(
        &mut self,
        club_id: ClubId,
        track: FacilityTrack,
        notify: bool,
    ) -> Result<FacilityProject, CareerError> {
        let club = self
            .world
            .club(club_id)
            .cloned()
            .ok_or(CareerError::UnknownClub { club_id })?;
        let mut facilities = self.club_facilities(club_id);
        if facilities.has_project(track) {
            return Err(CareerError::InvalidState(format!(
                "{} already has a {} construction project",
                club.name,
                track.label()
            )));
        }
        let preview =
            facility_upgrade_preview(&facilities, club.reputation, club.stadium.capacity, track);
        let (target_level, added_seats, cost, days) =
            crate::board_chapter::discounted_stadium_preview(self, club_id, track, preview);
        if cost <= 0 {
            return Err(CareerError::InvalidState(format!(
                "{} cannot be upgraded further",
                track.label()
            )));
        }
        if club.balance < cost {
            return Err(CareerError::InvalidState(format!(
                "the club cannot afford the {} {} upgrade",
                money(cost),
                track.label()
            )));
        }
        let completion_date = self.date.add_days(days);
        let project = FacilityProject {
            track,
            target_level,
            added_seats,
            cost,
            completion_date,
        };
        if let Some(club_mut) = self.world.clubs.iter_mut().find(|club| club.id == club_id) {
            club_mut.balance = club_mut.balance.saturating_sub(cost);
        }
        let ledger = self.ledger_entry(club_id);
        ledger.facility_investment = ledger.facility_investment.saturating_add(cost);
        if track == FacilityTrack::Stadium
            && club_id == self.user_club_id
            && self.pending_stadium_discount_pct > 0
        {
            self.pending_stadium_discount_pct = 0;
        }
        facilities.projects.push(project.clone());
        if let Some(stored) = self
            .world
            .facilities
            .iter_mut()
            .find(|stored| stored.club_id == club_id)
        {
            *stored = facilities;
        } else {
            self.world.facilities.push(facilities);
        }
        self.world.facilities.sort_by_key(|entry| entry.club_id);
        self.season_facility_investment = self.season_facility_investment.saturating_add(cost);

        if notify && club_id == self.user_club_id {
            let mut report = DayReport::new(self.date, self.date);
            let detail = if track == FacilityTrack::Stadium {
                format!("{} extra seats", added_seats)
            } else {
                format!("Level {target_level}")
            };
            self.push_inbox(
                &mut report,
                InboxKind::FacilityUpdate,
                format!("Construction began: {}", track.label()),
                vec![
                    format!("{detail} · {}", money(cost)),
                    format!("Expected completion: {completion_date}."),
                ],
                vec![InboxEntity::club(club_id, club.name.clone())],
            );
        }
        Ok(project)
    }

    fn advance_facility_projects(&mut self) {
        let today = self.date;
        let completed: Vec<(ClubId, FacilityProject)> = self
            .world
            .facilities
            .iter()
            .flat_map(|facilities| {
                facilities
                    .projects
                    .iter()
                    .filter(|project| project.is_complete_on(today))
                    .map(|project| (facilities.club_id, project.clone()))
            })
            .collect();
        if completed.is_empty() {
            return;
        }
        for (club_id, project) in completed {
            let Some(facilities) = self
                .world
                .facilities
                .iter_mut()
                .find(|facilities| facilities.club_id == club_id)
            else {
                continue;
            };
            facilities
                .projects
                .retain(|entry| entry.track != project.track);
            match project.track {
                FacilityTrack::TrainingGround => {
                    facilities.training_level = project.target_level;
                }
                FacilityTrack::YouthAcademy => {
                    facilities.youth_level = project.target_level;
                }
                FacilityTrack::ScoutingNetwork => {
                    facilities.scouting_level = project.target_level;
                }
                FacilityTrack::Stadium => {
                    if let Some(club) = self.world.clubs.iter_mut().find(|club| club.id == club_id)
                    {
                        let old_capacity = club.stadium.capacity;
                        let old_reputation = club.reputation;
                        club.stadium.capacity = old_capacity
                            .saturating_add(project.added_seats)
                            .min(crate::operations::MAX_STADIUM_CAPACITY);
                        club.reputation = old_reputation.saturating_add(1).min(20);
                        // New seats and the reputation bump grow the supporter
                        // base in line with the historic capacity-based crowd.
                        if old_capacity > 0 && club.fanbase_size > 0 {
                            let old_fill = f64::from(club.fanbase_size) / f64::from(old_capacity);
                            let rep_gain =
                                f64::from(club.reputation.saturating_sub(old_reputation)) * 0.023;
                            let new_fill = (old_fill + rep_gain).clamp(0.2, 1.25);
                            club.fanbase_size = (f64::from(club.stadium.capacity) * new_fill)
                                .round()
                                .max(250.0) as u32;
                        }
                    }
                }
            }
            if club_id == self.user_club_id {
                let club_name = self
                    .world
                    .club(club_id)
                    .map_or_else(|| "The club".to_string(), |club| club.name.clone());
                let detail = match project.track {
                    FacilityTrack::TrainingGround => {
                        format!("Training Ground is now level {}.", project.target_level)
                    }
                    FacilityTrack::YouthAcademy => {
                        format!("Youth Academy is now level {}.", project.target_level)
                    }
                    FacilityTrack::ScoutingNetwork => format!(
                        "Scouting Network is now level {} — {} scout slots available.",
                        project.target_level,
                        max_scouts_for_level(project.target_level)
                    ),
                    FacilityTrack::Stadium => format!(
                        "Capacity increased by {} seats and the club's reputation grew.",
                        project.added_seats
                    ),
                };
                let mut report = DayReport::new(self.date, self.date);
                self.push_inbox(
                    &mut report,
                    InboxKind::FacilityUpdate,
                    format!("Completed: {}", project.track.label()),
                    vec![
                        detail,
                        "The board expects the investment to pay off.".to_string(),
                    ],
                    vec![InboxEntity::club(club_id, club_name)],
                );
            }
        }
    }

    /// Promote an academy player into the senior squad and hand him a shirt.
    pub fn promote_academy_player(&mut self, player_id: PlayerId) -> Result<(), CareerError> {
        self.move_academy_player_for(self.user_club_id, player_id, true)
    }

    /// Release an academy player to free agency.
    pub fn release_academy_player(&mut self, player_id: PlayerId) -> Result<(), CareerError> {
        self.move_academy_player_for(self.user_club_id, player_id, false)
    }

    fn move_academy_player_for(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        promote: bool,
    ) -> Result<(), CareerError> {
        let player = self
            .world
            .player(player_id)
            .ok_or_else(|| CareerError::InvalidState(format!("player {player_id} does not exist")))?
            .clone();
        if player.club_id != Some(club_id) || player.squad_tier != SquadTier::Academy {
            return Err(CareerError::InvalidState(
                "that player is not in the academy".to_string(),
            ));
        }
        if promote {
            let used: HashSet<u8> = self
                .world
                .players_of_club(club_id)
                .filter_map(|player| player.squad_number)
                .collect();
            let squad_number = (1..=99u8)
                .find(|number| !used.contains(number))
                .ok_or_else(|| {
                    CareerError::InvalidState(
                        "the senior squad has no free shirt number".to_string(),
                    )
                })?;
            let player = self
                .world
                .players
                .iter_mut()
                .find(|entry| entry.id == player_id)
                .expect("player was just checked");
            player.squad_tier = SquadTier::Senior;
            player.squad_number = Some(squad_number);
            player.fitness = player.fitness.max(90);
            player.form = 10;
            if player.contract_expires.year() <= self.season_start_year {
                player.contract_expires =
                    GameDate::new(self.season_start_year.saturating_add(2), 6, 30)
                        .map_err(|error| CareerError::InvalidState(error.to_string()))?;
            }
            self.academy_stats.remove(&player_id);
        } else {
            let player = self
                .world
                .players
                .iter_mut()
                .find(|entry| entry.id == player_id)
                .expect("player was just checked");
            player.club_id = None;
            player.squad_number = None;
            player.squad_tier = SquadTier::Senior;
            player.morale = player.morale.min(10);
            self.academy_stats.remove(&player_id);
            self.transfer_list.remove(&player_id);
        }
        self.prune_mentor_assignments();
        self.reconcile_iconic_numbers();
        let managed = self.user_managed_clubs.clone();
        self.sync_former_club_players(&managed);
        Ok(())
    }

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

    /// A player's current market value, using the same formula as AI fees.
    pub fn transfer_value(&self, player_id: PlayerId) -> Option<i64> {
        self.world.player(player_id).map(player_value)
    }

    /// Whether the user can bid on attached players.
    pub fn transfer_window_open(&self) -> bool {
        if !in_transfer_window(self.date) {
            return false;
        }
        !self
            .deadline_day
            .as_ref()
            .is_some_and(|state| state.date == self.date && state.is_closed())
    }

    fn deadline_is_active(&self) -> bool {
        self.deadline_day
            .as_ref()
            .is_some_and(|state| state.date == self.date && !state.is_closed())
    }

    fn deadline_bargain_discount(&self, player_id: PlayerId) -> Option<u8> {
        self.deadline_day
            .as_ref()
            .filter(|state| state.date == self.date && !state.is_closed())
            .and_then(|state| state.bargains.get(&player_id).copied())
    }

    /// Players in the user's division are fully known. Everyone else starts as
    /// a range until a three-to-seven-day scouting brief is completed.
    pub fn is_player_fully_scouted(&self, player_id: PlayerId) -> bool {
        if self.scouted_players.contains(&player_id) {
            return true;
        }
        self.world
            .player(player_id)
            .is_some_and(|player| self.is_player_fully_scouted_for(player))
    }

    /// Reference-based form of [`Self::is_player_fully_scouted`] for batch views.
    pub fn is_player_fully_scouted_for(&self, player: &Player) -> bool {
        if self.scouted_players.contains(&player.id) {
            return true;
        }
        player
            .club_id
            .and_then(|club_id| self.world.club(club_id))
            .is_some_and(|club| club.league_id == self.user_league_id())
    }

    /// The visible knowledge band for a player. Exact for local players and
    /// completed scouts; assignment reports narrow the range based on the
    /// scout's judging ability.
    pub fn player_knowledge(&self, player_id: PlayerId) -> Option<PlayerKnowledge> {
        let player = self.world.player(player_id)?;
        Some(self.player_knowledge_for(player))
    }

    /// Reference-based knowledge lookup that avoids rescanning the world.
    pub fn player_knowledge_for(&self, player: &Player) -> PlayerKnowledge {
        let player_id = player.id;
        let fully_scouted = self.is_player_fully_scouted_for(player);
        let assignment = self.scout_assignments.get(&player_id);
        let best_report = self.best_scouting_report_for_player(player_id);
        let (spread, attribute_spread) = if fully_scouted {
            (0, 0)
        } else if let Some(report) = best_report {
            (report.ability_spread, report.attribute_spread)
        } else {
            (15 + (player_id % 5) as u8, 5 + (player_id % 2) as u8)
        };
        let (attributes_low, attributes_high) = if fully_scouted {
            (player.attributes, player.attributes)
        } else {
            player.attributes.narrowed(attribute_spread)
        };
        let ability = player.hidden.current_ability;
        PlayerKnowledge {
            fully_scouted,
            days_remaining: assignment.map(|assignment| assignment.days_remaining),
            ability_low: if fully_scouted {
                ability
            } else {
                ability.saturating_sub(spread).max(1)
            },
            ability_high: if fully_scouted {
                ability
            } else {
                ability.saturating_add(spread).min(200)
            },
            attributes_low,
            attributes_high,
        }
    }

    /// The narrowest scouting report filed for a player (latest on ties).
    pub fn best_scouting_report_for_player(&self, player_id: PlayerId) -> Option<&ScoutingReport> {
        self.scouting_reports
            .iter()
            .filter(|report| report.player_id == player_id)
            .min_by(|first, second| {
                first
                    .ability_spread
                    .cmp(&second.ability_spread)
                    .then_with(|| first.attribute_spread.cmp(&second.attribute_spread))
                    .then_with(|| second.id.cmp(&first.id))
            })
    }

    /// Attach, edit, or pause one hired scout's focus. Re-focusing resets the
    /// countdown so a new target starts producing reports quickly.
    pub fn set_scouting_assignment(
        &mut self,
        scout_id: StaffId,
        mut focus: ScoutingAssignment,
    ) -> Result<ScoutingAssignment, CareerError> {
        let scout = self
            .world
            .staff
            .iter()
            .find(|member| member.id == scout_id)
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState(format!("staff member {scout_id} does not exist"))
            })?;
        if scout.role != StaffRole::Scout {
            return Err(CareerError::InvalidState(
                "only scouts can take scouting assignments".to_string(),
            ));
        }
        if scout.club_id != Some(self.user_club_id) {
            return Err(CareerError::InvalidState(
                "that scout does not work for your club".to_string(),
            ));
        }
        if let Some(nation_id) = focus.target_nation {
            if self.world.nation(nation_id).is_none() {
                return Err(CareerError::InvalidState(format!(
                    "nation {nation_id} does not exist"
                )));
            }
        }
        if let Some(league_id) = focus.target_league {
            let league = self.world.league(league_id).ok_or_else(|| {
                CareerError::InvalidState(format!("league {league_id} does not exist"))
            })?;
            if let Some(nation_id) = focus.target_nation {
                if league.nation_id != nation_id {
                    return Err(CareerError::InvalidState(
                        "the target league is not in the target nation".to_string(),
                    ));
                }
            }
        }
        focus.scout_id = scout_id;
        if let Some(existing) = self.scouting_assignments.get(&scout_id).cloned() {
            if existing.same_focus(&focus) {
                let mut updated = existing;
                updated.paused = focus.paused;
                self.scouting_assignments.insert(scout_id, updated.clone());
                return Ok(updated);
            }
        }
        focus.days_until_evaluation = assignment_first_delay_days(&scout, &focus, &self.world);
        focus.last_evaluated_on = None;
        focus.reports_filed = 0;
        self.scouting_assignments.insert(scout_id, focus.clone());
        Ok(focus)
    }

    /// Pause or resume an existing assignment without losing its filters.
    pub fn pause_scouting_assignment(
        &mut self,
        scout_id: StaffId,
        paused: bool,
    ) -> Result<ScoutingAssignment, CareerError> {
        let assignment = self
            .scouting_assignments
            .get_mut(&scout_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("scout {scout_id} has no active assignment"))
            })?;
        assignment.paused = paused;
        Ok(assignment.clone())
    }

    pub fn clear_scouting_assignment(&mut self, scout_id: StaffId) -> Result<(), CareerError> {
        if self.scouting_assignments.remove(&scout_id).is_none() {
            return Err(CareerError::InvalidState(format!(
                "scout {scout_id} has no active assignment"
            )));
        }
        Ok(())
    }

    /// Mark one structured report read/dismissed. Dismissed reports stay in the
    /// save so player knowledge is never forgotten.
    pub fn set_scouting_report_dismissed(
        &mut self,
        report_id: u64,
        dismissed: bool,
    ) -> Result<(), CareerError> {
        let report = self
            .scouting_reports
            .iter_mut()
            .find(|report| report.id == report_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("scouting report {report_id} does not exist"))
            })?;
        report.dismissed = dismissed;
        Ok(())
    }

    /// Send a scout to watch a player outside the user's division.
    /// Returns the number of days the brief will take.
    pub fn start_scouting(&mut self, player_id: PlayerId) -> Result<u16, CareerError> {
        let player = self.world.player(player_id).ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id == Some(self.user_club_id) {
            return Err(CareerError::InvalidState(
                "you already know your own players in full".to_string(),
            ));
        }
        if self.is_player_fully_scouted(player_id) {
            return Err(CareerError::InvalidState(
                "this player is already fully scouted".to_string(),
            ));
        }
        if self.scout_assignments.contains_key(&player_id) {
            return Err(CareerError::InvalidState(
                "a scouting brief is already active for this player".to_string(),
            ));
        }
        let cost = 25_000 + player_value(player) / 50_000;
        if self.user_club().balance < cost {
            return Err(CareerError::InvalidState(format!(
                "scouting {} costs {}, more than the club can spend",
                player.name,
                money(cost)
            )));
        }
        let best_scout_ability = self
            .best_scout(self.user_club_id)
            .map(|scout| scout.judging_ability)
            .unwrap_or(0);
        let speed_bonus = match best_scout_ability {
            16..=20 => 2,
            10..=15 => 1,
            _ => 0,
        };
        let duration = self.rng.range_u16(5, 7).saturating_sub(speed_bonus).max(3);
        let name = player.name.clone();
        if let Some(club) = self
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == self.user_club_id)
        {
            club.balance = club.balance.saturating_sub(cost);
        }
        let ledger = self.ledger_entry(self.user_club_id);
        ledger.operations = ledger.operations.saturating_add(cost);
        self.scout_assignments.insert(
            player_id,
            ScoutAssignment {
                player_id,
                started_on: self.date,
                days_remaining: duration,
                cost,
            },
        );
        let mut report = DayReport::new(self.date, self.date);
        self.push_inbox(
            &mut report,
            InboxKind::ScoutingReport,
            format!("Scout sent: {name}"),
            vec![
                format!("The brief costs {} and takes {duration} days.", money(cost)),
                "Attributes stay as a range until the report lands.".to_string(),
            ],
            vec![InboxEntity::player(player_id, name)],
        );
        Ok(duration)
    }

    // ----- Transfer mechanics helpers: loans, clauses, pre-contracts ----

    pub fn active_loan(&self, player_id: PlayerId) -> Option<&LoanAgreement> {
        self.loans.iter().find(|loan| loan.player_id == player_id)
    }

    pub fn incoming_loan_count(&self, club_id: ClubId) -> u32 {
        self.loans
            .iter()
            .filter(|loan| loan.borrowing_club_id == club_id)
            .count() as u32
    }

    pub fn outgoing_loan_count(&self, club_id: ClubId) -> u32 {
        self.loans
            .iter()
            .filter(|loan| loan.parent_club_id == club_id)
            .count() as u32
    }

    /// The club that owns a player's registration. A loaned player belongs to
    /// the parent club even though his active club is the borrower.
    pub fn player_owner_club_id(&self, player_id: PlayerId) -> Option<ClubId> {
        if let Some(loan) = self.active_loan(player_id) {
            return Some(loan.parent_club_id);
        }
        self.world
            .player(player_id)
            .and_then(|player| player.club_id)
    }

    pub fn pending_transfer_for(&self, player_id: PlayerId) -> Option<&PendingTransfer> {
        self.pending_transfers
            .iter()
            .find(|transfer| transfer.player_id == player_id)
    }

    pub fn is_pre_contract_eligible(&self, player_id: PlayerId) -> bool {
        let Some(player) = self.world.player(player_id) else {
            return false;
        };
        player.club_id.is_some()
            && player.squad_tier == SquadTier::Senior
            && within_six_months(player.contract_expires, self.date)
            && self.pending_transfer_for(player_id).is_none()
    }

    /// Actual committed weekly player wage bill for a club, including both
    /// sides of active loan wage shares.
    pub fn senior_player_wage_bill(&self, club_id: ClubId) -> u32 {
        let mut bill = 0u32;
        for player in self.world.senior_players_of_club(club_id) {
            let wage = if let Some(loan) = self
                .active_loan(player.id)
                .filter(|loan| loan.borrowing_club_id == club_id)
            {
                crate::finance::loan_wage_shares(player.wage, loan.wage_share_pct).0
            } else {
                player.wage
            };
            bill = bill.saturating_add(wage);
        }
        for loan in &self.loans {
            if loan.parent_club_id != club_id || loan.borrowing_club_id == club_id {
                continue;
            }
            if let Some(player) = self.world.player(loan.player_id) {
                if player.club_id == Some(loan.borrowing_club_id) {
                    bill = bill.saturating_add(
                        crate::finance::loan_wage_shares(player.wage, loan.wage_share_pct).1,
                    );
                }
            }
        }
        bill
    }

    /// A loan with a buy option is actionable for the borrowing user in May
    /// and June, unless he already declined it or the loan is gone.
    pub fn loan_option_pending(&self, loan: &LoanAgreement) -> bool {
        loan.borrowing_club_id == self.user_club_id
            && loan.optional_buy_fee.is_some()
            && matches!(self.date.month(), 5 | 6)
            && !self.loan_option_declined.contains(&loan.player_id)
    }

    fn next_squad_number(&self, club_id: ClubId) -> Option<u8> {
        (1..=99u8).find(|number| {
            !self.world.players.iter().any(|candidate| {
                candidate.club_id == Some(club_id) && candidate.squad_number == Some(*number)
            })
        })
    }

    /// Transfer-list or unlist one of the user's players.
    pub fn set_transfer_listed(
        &mut self,
        player_id: PlayerId,
        listed: bool,
    ) -> Result<(), CareerError> {
        let player = self.world.player(player_id).ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id != Some(self.user_club_id) {
            return Err(CareerError::InvalidState(
                "only your own players can be transfer-listed".to_string(),
            ));
        }
        if self
            .active_loan(player_id)
            .is_some_and(|loan| loan.borrowing_club_id == self.user_club_id)
        {
            return Err(CareerError::InvalidState(
                "loaned-in players cannot be transfer-listed by the borrowing club".to_string(),
            ));
        }
        if self.active_loan(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a player who is out on loan cannot be transfer-listed".to_string(),
            ));
        }
        if listed {
            if let Some(player) = self
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
            {
                player.reject_all_offers = false;
            }
            self.transfer_list.insert(player_id);
            self.season_transfer_listed.insert(player_id);
        } else {
            self.transfer_list.remove(&player_id);
        }
        Ok(())
    }

    /// Set or clear the per-player "reject all offers" policy. Enabling it
    /// clears any transfer listing and pending incoming offers so the two
    /// transfer statuses stay mutually exclusive.
    pub fn set_reject_all_offers(
        &mut self,
        player_id: PlayerId,
        reject_all_offers: bool,
    ) -> Result<(), CareerError> {
        let player = self.world.player(player_id).ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id != Some(self.user_club_id) {
            return Err(CareerError::InvalidState(
                "only your own players can reject all offers".to_string(),
            ));
        }
        if self
            .active_loan(player_id)
            .is_some_and(|loan| loan.borrowing_club_id == self.user_club_id)
        {
            return Err(CareerError::InvalidState(
                "loaned-in players cannot be set to reject offers by the borrowing club"
                    .to_string(),
            ));
        }
        if self.active_loan(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a player who is out on loan cannot be set to reject offers".to_string(),
            ));
        }
        if let Some(player) = self
            .world
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
        {
            player.reject_all_offers = reject_all_offers;
        }
        if reject_all_offers {
            self.transfer_list.remove(&player_id);
            self.transfer_offers
                .retain(|offer| offer.player_id != player_id);
            self.loan_offers
                .retain(|offer| offer.player_id != player_id);
        }
        Ok(())
    }

    /// List or unlist one of the user's players for loan. First-team and
    /// academy players are both eligible.
    pub fn set_loan_listed(
        &mut self,
        player_id: PlayerId,
        listed: bool,
    ) -> Result<(), CareerError> {
        let player = self.world.player(player_id).ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id != Some(self.user_club_id) {
            return Err(CareerError::InvalidState(
                "only your own players can be listed for loan".to_string(),
            ));
        }
        if self.active_loan(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a player who is already on loan cannot be listed again".to_string(),
            ));
        }
        if listed && self.pending_transfer_for(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a player who agreed a pre-contract move cannot be listed for loan".to_string(),
            ));
        }
        if listed {
            self.loan_list.insert(player_id);
        } else {
            self.loan_list.remove(&player_id);
        }
        Ok(())
    }

    pub fn list_for_loan(&mut self, player_id: PlayerId, listed: bool) -> Result<(), CareerError> {
        self.set_loan_listed(player_id, listed)
    }

    /// Move a player onto the borrowing club's active squad and record the
    /// loan. Callers have already validated eligibility, budgets, and caps.
    fn create_loan_agreement(
        &mut self,
        player_id: PlayerId,
        parent_club_id: ClubId,
        borrowing_club_id: ClubId,
        wage_share_pct: u8,
        optional_buy_fee: Option<i64>,
        can_recall: bool,
    ) -> Result<LoanAgreement, CareerError> {
        if parent_club_id == borrowing_club_id {
            return Err(CareerError::InvalidState(
                "a club cannot loan a player to itself".to_string(),
            ));
        }
        if !LOAN_WAGE_SHARE_OPTIONS.contains(&wage_share_pct) {
            return Err(CareerError::InvalidState(
                "wage share must be 50%, 75%, or 100%".to_string(),
            ));
        }
        if optional_buy_fee.is_some_and(|fee| fee <= 0) {
            return Err(CareerError::InvalidState(
                "an optional buy fee must be positive".to_string(),
            ));
        }
        if self.incoming_loan_count(borrowing_club_id) >= MAX_INCOMING_LOANS_PER_CLUB {
            return Err(CareerError::InvalidState(format!(
                "the {} incoming-loan cap has been reached",
                MAX_INCOMING_LOANS_PER_CLUB
            )));
        }
        let index = self
            .world
            .players
            .iter()
            .position(|player| player.id == player_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("player {player_id} does not exist"))
            })?;
        if self.world.player(player_id).is_some_and(|player| {
            self.active_loan(player.id).is_some()
                || player.club_id != Some(parent_club_id)
                || self.pending_transfer_for(player.id).is_some()
        }) {
            return Err(CareerError::InvalidState(
                "that player is not available to loan".to_string(),
            ));
        }

        if self
            .world
            .senior_players_of_club(borrowing_club_id)
            .filter(|player| player.id != player_id)
            .count()
            >= 30
        {
            return Err(CareerError::InvalidState(
                "the borrowing club already has a full squad".to_string(),
            ));
        }
        if let (Some(borrower), Some(player)) = (
            self.world.club(borrowing_club_id),
            self.world.player(player_id),
        ) {
            if !crate::charter::signing_nationality_allowed(borrower, player.nation_id) {
                return Err(CareerError::InvalidState(format!(
                    "{}'s Domestic Only charter blocks that loan",
                    borrower.name
                )));
            }
            if borrower.balance < 0 {
                return Err(CareerError::InvalidState(
                    "the borrowing club cannot afford to take on wages".to_string(),
                ));
            }
            let share = crate::finance::loan_wage_shares(player.wage, wage_share_pct).0;
            if self
                .senior_player_wage_bill(borrowing_club_id)
                .saturating_add(share)
                > borrower.wage_budget
            {
                return Err(CareerError::InvalidState(
                    "the borrowing club cannot fit that wage share into its budget".to_string(),
                ));
            }
        }
        let squad_number = self.next_squad_number(borrowing_club_id);
        let season_start_year = self.season_start_year;
        let end_date = GameDate::new(season_start_year.saturating_add(1), 6, 30)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        {
            let player = &mut self.world.players[index];
            player.club_id = Some(borrowing_club_id);
            player.squad_tier = SquadTier::Senior;
            player.squad_number = squad_number;
            player.morale = player.morale.max(10);
        }
        self.transfer_list.remove(&player_id);
        self.fire_sale_listings.remove(&player_id);
        self.loan_list.remove(&player_id);
        self.loan_offers
            .retain(|offer| offer.player_id != player_id);
        let agreement = LoanAgreement {
            player_id,
            parent_club_id,
            borrowing_club_id,
            wage_share_pct,
            optional_buy_fee,
            end_date,
            can_recall,
        };
        self.loans.push(agreement.clone());
        self.record_player_transfer_stint(player_id, borrowing_club_id, 0);
        ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
        Ok(agreement)
    }

    /// Offer to take an AI player on loan. Young fringe and loan-listed
    /// players accept readily when promised regular first-team football.
    pub fn submit_loan_offer(
        &mut self,
        player_id: PlayerId,
        wage_share_pct: u8,
        optional_buy_fee: Option<i64>,
        can_recall: bool,
        playing_time: SquadRole,
    ) -> Result<LoanAgreement, CareerError> {
        if !self.transfer_window_open() {
            return Err(CareerError::InvalidState(
                "the transfer window is closed".to_string(),
            ));
        }
        let player = self.world.player(player_id).cloned().ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        let parent_club_id = player.club_id.ok_or_else(|| {
            CareerError::InvalidState("a free agent cannot be loaned".to_string())
        })?;
        if parent_club_id == self.user_club_id {
            return Err(CareerError::InvalidState(
                "this player already plays for your club".to_string(),
            ));
        }
        if self.active_loan(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "this player is already out on loan".to_string(),
            ));
        }
        if self.pending_transfer_for(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "this player has already agreed a pre-contract move".to_string(),
            ));
        }
        if !LOAN_WAGE_SHARE_OPTIONS.contains(&wage_share_pct) {
            return Err(CareerError::InvalidState(
                "wage share must be 50%, 75%, or 100%".to_string(),
            ));
        }
        if optional_buy_fee.is_some_and(|fee| fee <= 0) {
            return Err(CareerError::InvalidState(
                "an optional buy fee must be positive".to_string(),
            ));
        }
        if self.incoming_loan_count(self.user_club_id) >= MAX_INCOMING_LOANS_PER_CLUB {
            return Err(CareerError::InvalidState(format!(
                "the {} incoming-loan cap has been reached",
                MAX_INCOMING_LOANS_PER_CLUB
            )));
        }
        let share = crate::finance::loan_wage_shares(player.wage, wage_share_pct).0;
        if self
            .senior_player_wage_bill(self.user_club_id)
            .saturating_add(share)
            > self.user_club().wage_budget
        {
            return Err(CareerError::InvalidState(format!(
                "the wage budget cannot absorb {} per week",
                money(i64::from(share))
            )));
        }
        let parent_shape = SquadShape::from_world(&self.world, parent_club_id);
        let listed = self.loan_list.contains(&player_id);
        let better = self
            .world
            .senior_players_of_club(parent_club_id)
            .filter(|candidate| candidate.hidden.current_ability > player.hidden.current_ability)
            .count();
        let fringe = better >= 3;
        let promising = player.hidden.potential >= player.hidden.current_ability.saturating_add(10);
        let young = player.age <= 22;
        let parent_willing = listed
            || (young && (promising || parent_shape.size >= 19))
            || (player.age <= 24 && fringe && parent_shape.size >= 21);
        if !parent_willing {
            return Err(CareerError::InvalidState(format!(
                "{} are not willing to loan {} out.",
                self.club_name(parent_club_id),
                player.name
            )));
        }
        let regular_time = matches!(playing_time, SquadRole::KeyPlayer | SquadRole::FirstTeam);
        let interest = self.transfer_interest(self.user_club_id, player_id);
        if !regular_time && !listed && matches!(interest.tier, TransferInterest::Uninterested) {
            return Err(CareerError::InvalidState(format!(
                "{} would only consider a loan with regular first-team football.",
                player.name
            )));
        }
        if player.age > 30 && !listed {
            return Err(CareerError::InvalidState(format!(
                "{} are not willing to loan out a senior player.",
                self.club_name(parent_club_id)
            )));
        }
        let parent_name = self.club_name(parent_club_id);
        let player_name = player.name.clone();
        let agreement = self.create_loan_agreement(
            player_id,
            parent_club_id,
            self.user_club_id,
            wage_share_pct,
            optional_buy_fee,
            can_recall,
        )?;
        self.push_inbox_direct(
            InboxKind::TransferNews,
            format!("Loan agreed: {player_name}"),
            vec![
                format!(
                    "{player_name} joins on loan from {parent_name} for the season.",
                    player_name = player_name,
                    parent_name = parent_name
                ),
                format!(
                    "Wage split: {}% paid by your club, {}% by {}.",
                    wage_share_pct,
                    100 - wage_share_pct,
                    parent_name
                ),
            ],
            vec![
                InboxEntity::player(player_id, player_name),
                InboxEntity::club(parent_club_id, parent_name),
                InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
            ],
        );
        Ok(agreement)
    }

    /// Convenience wrapper for a loan offer with a first-team promise.
    pub fn offer_loan(
        &mut self,
        player_id: PlayerId,
        wage_share_pct: u8,
        optional_buy_fee: Option<i64>,
        can_recall: bool,
    ) -> Result<LoanAgreement, CareerError> {
        self.submit_loan_offer(
            player_id,
            wage_share_pct,
            optional_buy_fee,
            can_recall,
            SquadRole::FirstTeam,
        )
    }

    /// Accept or reject an AI loan offer for a managed player.
    pub fn respond_to_loan_offer(
        &mut self,
        offer_id: u64,
        accept: bool,
    ) -> Result<bool, CareerError> {
        let offer = self
            .loan_offers
            .iter()
            .find(|offer| offer.id == offer_id && offer.is_active_on(self.date))
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState(format!("loan offer {offer_id} is no longer active"))
            })?;
        self.loan_offers.retain(|item| item.id != offer_id);
        let player_name = self.player_name(offer.player_id);
        if !accept {
            self.push_inbox_direct(
                InboxKind::TransferNews,
                format!("Loan offer rejected: {player_name}"),
                vec![format!(
                    "{} will not take {player_name} on loan.",
                    self.club_name(offer.to_club_id)
                )],
                vec![
                    InboxEntity::player(offer.player_id, player_name),
                    InboxEntity::club(offer.to_club_id, self.club_name(offer.to_club_id)),
                ],
            );
            return Ok(false);
        }
        let parent_club_id = offer.from_club_id;
        if self.world.player(offer.player_id).and_then(|p| p.club_id) != Some(parent_club_id) {
            return Err(CareerError::InvalidState(
                "the player is no longer at your club".to_string(),
            ));
        }
        let borrowing_name = self.club_name(offer.to_club_id);
        self.create_loan_agreement(
            offer.player_id,
            parent_club_id,
            offer.to_club_id,
            offer.wage_share_pct,
            offer.optional_buy_fee,
            offer.can_recall,
        )?;
        self.push_inbox_direct(
            InboxKind::TransferNews,
            format!("Player loaned out: {player_name}"),
            vec![
                format!(
                    "{player_name} joins {borrowing_name} on loan for the season.",
                    player_name = player_name,
                    borrowing_name = borrowing_name
                ),
                format!(
                    "{} will pay {}% of his wages.",
                    borrowing_name, offer.wage_share_pct
                ),
            ],
            vec![
                InboxEntity::player(offer.player_id, player_name),
                InboxEntity::club(offer.to_club_id, borrowing_name),
                InboxEntity::club(parent_club_id, self.club_name(parent_club_id)),
            ],
        );
        Ok(true)
    }

    /// Trigger or decline an optional permanent buy on a managed incoming loan.
    pub fn resolve_loan_option(
        &mut self,
        player_id: PlayerId,
        trigger: bool,
    ) -> Result<(), CareerError> {
        let loan = self
            .loans
            .iter()
            .find(|loan| {
                loan.player_id == player_id
                    && loan.borrowing_club_id == self.user_club_id
                    && loan.optional_buy_fee.is_some()
            })
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState(
                    "this loan has no optional buy clause to decide".to_string(),
                )
            })?;
        let fee = loan.optional_buy_fee.unwrap_or(0);
        let player = self.world.player(player_id).cloned().ok_or_else(|| {
            CareerError::InvalidState("the loaned player no longer exists".to_string())
        })?;
        let player_name = player.name.clone();
        let parent_name = self.club_name(loan.parent_club_id);
        if !trigger {
            self.loan_option_declined.insert(player_id);
            self.loan_option_prompted.insert(player_id);
            self.push_inbox_direct(
                InboxKind::TransferNews,
                format!("Loan option declined: {player_name}"),
                vec![format!(
                    "{player_name} will return to {parent_name} at the end of the season."
                )],
                vec![
                    InboxEntity::player(player_id, player_name),
                    InboxEntity::club(loan.parent_club_id, parent_name),
                ],
            );
            return Ok(());
        }
        if fee > self.user_club().balance {
            return Err(CareerError::InvalidState(format!(
                "the club cannot afford the {} option fee",
                money(fee)
            )));
        }
        self.loans.retain(|item| item.player_id != player_id);
        // A permanent move is recorded from the parent club to the borrowing
        // club. Temporarily restore registration so complete_transfer records
        // the right seller and contract.
        if let Some(entry) = self
            .world
            .players
            .iter_mut()
            .find(|entry| entry.id == player_id)
        {
            entry.club_id = Some(loan.parent_club_id);
        }
        let role = if player.hidden.current_ability >= 120 {
            SquadRole::FirstTeam
        } else {
            SquadRole::Rotation
        };
        let wage = player.wage.max(500);
        if let Err(error) = self.complete_transfer_with_terms(
            player_id,
            self.user_club_id,
            fee,
            wage,
            3,
            role,
            None,
            0,
        ) {
            if let Some(entry) = self
                .world
                .players
                .iter_mut()
                .find(|entry| entry.id == player_id)
            {
                entry.club_id = Some(loan.borrowing_club_id);
            }
            self.loans.push(loan);
            return Err(error);
        }
        self.loan_option_prompted.remove(&player_id);
        self.push_inbox_direct(
            InboxKind::TransferNews,
            format!("Loan option triggered: {player_name}"),
            vec![format!(
                "{player_name} signs permanently from {parent_name} for {}.",
                money(fee)
            )],
            vec![
                InboxEntity::player(player_id, player_name),
                InboxEntity::club(loan.parent_club_id, parent_name),
                InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
            ],
        );
        Ok(())
    }

    /// Recall a loaned-out player when the agreement includes a recall clause.
    pub fn recall_loan(&mut self, player_id: PlayerId) -> Result<(), CareerError> {
        let loan = self
            .loans
            .iter()
            .find(|loan| loan.player_id == player_id && loan.parent_club_id == self.user_club_id)
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState("that player is not on loan from your club".to_string())
            })?;
        if !loan.can_recall {
            return Err(CareerError::InvalidState(
                "this loan agreement does not include a recall clause".to_string(),
            ));
        }
        self.loans.retain(|item| item.player_id != player_id);
        self.return_loan_to_parent(&loan);
        let player_name = self.player_name(player_id);
        let borrower_name = self.club_name(loan.borrowing_club_id);
        self.push_inbox_direct(
            InboxKind::TransferNews,
            format!("Loan recalled: {player_name}"),
            vec![format!(
                "{player_name} returns to your squad from {borrower_name}."
            )],
            vec![
                InboxEntity::player(player_id, player_name),
                InboxEntity::club(loan.borrowing_club_id, borrower_name),
            ],
        );
        Ok(())
    }

    fn return_loan_to_parent(&mut self, loan: &LoanAgreement) {
        let player = self.world.player(loan.player_id).cloned();
        let Some(player) = player else {
            return;
        };
        if player.club_id != Some(loan.borrowing_club_id) {
            return;
        }
        let squad_number = self.next_squad_number(loan.parent_club_id);
        if let Some(entry) = self
            .world
            .players
            .iter_mut()
            .find(|entry| entry.id == loan.player_id)
        {
            entry.club_id = Some(loan.parent_club_id);
            entry.squad_number = squad_number;
        }
        ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
    }

    /// Bosman approach for any senior player inside the final six months of
    /// his contract. Uses the same one-screen contract terms and interest
    /// model as a normal transfer, with no transfer fee.
    pub fn submit_pre_contract_offer(
        &mut self,
        player_id: PlayerId,
        wage: u32,
        contract_years: u8,
        role: SquadRole,
        release_clause: Option<i64>,
    ) -> Result<u64, CareerError> {
        let player = self.world.player(player_id).cloned().ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id == Some(self.user_club_id) {
            return Err(CareerError::InvalidState(
                "this player already plays for your club".to_string(),
            ));
        }
        let Some(from_club_id) = player.club_id else {
            return Err(CareerError::InvalidState(
                "free agents sign immediately; no pre-contract is needed".to_string(),
            ));
        };
        if player.squad_tier != SquadTier::Senior {
            return Err(CareerError::InvalidState(
                "academy players are not eligible for pre-contracts".to_string(),
            ));
        }
        if !within_six_months(player.contract_expires, self.date) {
            return Err(CareerError::InvalidState(
                "a pre-contract can only be offered inside the final six months of a contract"
                    .to_string(),
            ));
        }
        if self.pending_transfer_for(player_id).is_some()
            || self.transfer_negotiations.iter().any(|negotiation| {
                negotiation.pre_contract
                    && negotiation.player_id == player_id
                    && negotiation.is_open()
            })
        {
            return Err(CareerError::InvalidState(
                "this player has already been approached on a pre-contract".to_string(),
            ));
        }
        if wage == 0 || !(1..=5).contains(&contract_years) {
            return Err(CareerError::InvalidState(
                "contract terms must include a wage and 1–5 contract years".to_string(),
            ));
        }
        if release_clause.is_some_and(|clause| clause <= 0) {
            return Err(CareerError::InvalidState(
                "a release clause must be positive".to_string(),
            ));
        }
        let terms = TransferTerms {
            fee: 0,
            wage,
            contract_years,
            role,
            sell_on_pct: 0,
            release_clause,
        };
        self.check_user_signing_affordable(terms)?;
        let from_club_name = self.club_name(from_club_id);
        let player_name = player.name.clone();
        let decision_on = self.date.add_days(self.rng.range_u32(1, 2));
        let id = self.next_transfer_negotiation_id.max(1);
        self.next_transfer_negotiation_id = id.saturating_add(1);
        self.transfer_negotiations.push(TransferNegotiation {
            id,
            player_id,
            player_name: player_name.clone(),
            from_club_id: Some(from_club_id),
            from_club_name,
            to_club_id: self.user_club_id,
            submitted_on: self.date,
            decision_on,
            status: TransferNegotiationStatus::Pending,
            terms,
            counter_terms: None,
            message: format!("Pre-contract approach sent. A decision is due by {decision_on}."),
            pre_contract: true,
        });
        self.push_inbox_direct(
            InboxKind::TransferNews,
            format!("Pre-contract approach: {player_name}"),
            vec![
                format!(
                    "You have offered a pre-contract at {} per week for {} year(s).",
                    money(i64::from(wage)),
                    contract_years
                ),
                "No transfer fee is due if he agrees to join at the end of the season.".to_string(),
            ],
            vec![
                InboxEntity::player(player_id, player_name),
                InboxEntity::club(from_club_id, self.club_name(from_club_id)),
                InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
            ],
        );
        Ok(id)
    }

    pub fn submit_bosman_approach(
        &mut self,
        player_id: PlayerId,
        wage: u32,
        contract_years: u8,
        role: SquadRole,
        release_clause: Option<i64>,
    ) -> Result<u64, CareerError> {
        self.submit_pre_contract_offer(player_id, wage, contract_years, role, release_clause)
    }

    pub fn approach_to_sign_pre_contract(
        &mut self,
        player_id: PlayerId,
        wage: u32,
        contract_years: u8,
        role: SquadRole,
        release_clause: Option<i64>,
    ) -> Result<u64, CareerError> {
        self.submit_pre_contract_offer(player_id, wage, contract_years, role, release_clause)
    }

    fn agree_pre_contract(
        &mut self,
        negotiation: &TransferNegotiation,
        report: &mut DayReport,
    ) -> Result<(), CareerError> {
        let player = self
            .world
            .player(negotiation.player_id)
            .cloned()
            .ok_or_else(|| CareerError::InvalidState("the player no longer exists".to_string()))?;
        let from_club_id = negotiation
            .from_club_id
            .ok_or_else(|| CareerError::InvalidState("the selling club is missing".to_string()))?;
        if player.club_id != Some(from_club_id) {
            return Err(CareerError::InvalidState(
                "the player has moved since the approach".to_string(),
            ));
        }
        if self.pending_transfer_for(negotiation.player_id).is_some() {
            return Err(CareerError::InvalidState(
                "the player has already agreed a pre-contract move".to_string(),
            ));
        }
        let effective_date = GameDate::new(self.season_start_year.saturating_add(1), 7, 1)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;
        let transfer = PendingTransfer {
            player_id: negotiation.player_id,
            from_club_id,
            to_club_id: negotiation.to_club_id,
            wage: negotiation.terms.wage,
            contract_years: negotiation.terms.contract_years,
            squad_role: negotiation.terms.role,
            release_clause: negotiation.terms.release_clause,
            effective_date,
        };
        self.pending_transfers.push(transfer);
        let from_name = self.club_name(from_club_id);
        self.push_inbox(
            report,
            InboxKind::TransferNews,
            format!("Pre-contract agreed: {}", negotiation.player_name),
            vec![
                format!(
                    "{} will join on {} when his {} contract expires.",
                    negotiation.player_name, effective_date, from_name
                ),
                format!(
                    "{} per week · {} years · {}.",
                    money(i64::from(negotiation.terms.wage)),
                    negotiation.terms.contract_years,
                    negotiation.terms.role.label()
                ),
            ],
            vec![
                InboxEntity::player(negotiation.player_id, negotiation.player_name.clone()),
                InboxEntity::club(from_club_id, from_name),
                InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
            ],
        );
        Ok(())
    }

    /// Submit a bid and contract terms in one request. The selling club and
    /// player answer on the next day or the day after with one clear verdict.
    pub fn submit_transfer_bid(
        &mut self,
        player_id: PlayerId,
        fee: i64,
        wage: u32,
        contract_years: u8,
        role: SquadRole,
    ) -> Result<u64, CareerError> {
        self.submit_transfer_bid_with_options(player_id, fee, wage, contract_years, role, 0, None)
    }

    /// Extended one-screen bid with compact sell-on and release-clause fields.
    #[allow(clippy::too_many_arguments)]
    pub fn submit_transfer_bid_with_options(
        &mut self,
        player_id: PlayerId,
        fee: i64,
        wage: u32,
        contract_years: u8,
        role: SquadRole,
        sell_on_pct: u8,
        release_clause: Option<i64>,
    ) -> Result<u64, CareerError> {
        let player = self.world.player(player_id).ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id == Some(self.user_club_id) {
            return Err(CareerError::InvalidState(
                "this player already plays for your club".to_string(),
            ));
        }
        if self.active_loan(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a player who is on loan cannot be signed until he returns".to_string(),
            ));
        }
        if self.pending_transfer_for(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "this player has already agreed a pre-contract move".to_string(),
            ));
        }
        let free_agent = player.club_id.is_none();
        if !free_agent && !self.transfer_window_open() {
            return Err(CareerError::InvalidState(
                "the transfer window is closed".to_string(),
            ));
        }
        if free_agent && fee != 0 {
            return Err(CareerError::InvalidState(
                "a free agent cannot command a transfer fee".to_string(),
            ));
        }
        if fee < 0 || wage == 0 || !(1..=5).contains(&contract_years) {
            return Err(CareerError::InvalidState(
                "bid terms must include a non-negative fee, a wage, and 1–5 contract years"
                    .to_string(),
            ));
        }
        if !SELL_ON_OPTIONS.contains(&sell_on_pct) {
            return Err(CareerError::InvalidState(
                "sell-on percentage must be 0, 10, 15, 20, or 25".to_string(),
            ));
        }
        if release_clause.is_some_and(|clause| clause <= 0) {
            return Err(CareerError::InvalidState(
                "a release clause must be positive".to_string(),
            ));
        }
        if fee > self.user_club().balance {
            return Err(CareerError::InvalidState(format!(
                "the club cannot afford a {} fee",
                money(fee)
            )));
        }
        if self
            .senior_player_wage_bill(self.user_club_id)
            .saturating_add(wage)
            > self.user_club().wage_budget
        {
            return Err(CareerError::InvalidState(format!(
                "the wage budget cannot absorb {} per week",
                money(i64::from(wage))
            )));
        }

        let from_club_id = player.club_id;
        let from_club_name = from_club_id
            .and_then(|club_id| self.world.club(club_id))
            .map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
        let player_name = player.name.clone();
        let on_deadline = self.deadline_is_active();
        let decision_on = if on_deadline {
            self.date
        } else {
            self.date.add_days(self.rng.range_u32(1, 2))
        };
        let id = self.next_transfer_negotiation_id.max(1);
        self.next_transfer_negotiation_id = id.saturating_add(1);
        self.transfer_negotiations.push(TransferNegotiation {
            id,
            player_id,
            player_name: player_name.clone(),
            from_club_id,
            from_club_name: from_club_name.clone(),
            to_club_id: self.user_club_id,
            submitted_on: self.date,
            decision_on,
            status: TransferNegotiationStatus::Pending,
            terms: TransferTerms {
                fee,
                wage,
                contract_years,
                role,
                sell_on_pct,
                release_clause,
            },
            counter_terms: None,
            message: if on_deadline {
                format!(
                    "Bid sent to {from_club_name}. A decision is due at the next deadline beat."
                )
            } else {
                format!("Bid sent to {from_club_name}. A decision is due by {decision_on}.")
            },
            pre_contract: false,
        });
        let mut report = DayReport::new(self.date, self.date);
        let mut body = vec![format!(
            "{} fee · {} per week · {} year contract · {}.",
            money(fee),
            money(i64::from(wage)),
            contract_years,
            role.label()
        )];
        if sell_on_pct > 0 {
            body.push(format!("{sell_on_pct}% sell-on clause included."));
        }
        if let Some(clause) = release_clause {
            body.push(format!("Release clause set at {}.", money(clause)));
        }
        body.push(if on_deadline {
            "A response is expected at the next deadline beat.".to_string()
        } else {
            "A response is expected within 1–2 days.".to_string()
        });
        self.push_inbox(
            &mut report,
            InboxKind::TransferNews,
            format!("Bid submitted: {player_name}"),
            body,
            {
                let mut entities = vec![
                    InboxEntity::player(player_id, player_name),
                    InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
                ];
                if let Some(club_id) = from_club_id {
                    entities.push(InboxEntity::club(club_id, from_club_name.clone()));
                }
                entities
            },
        );
        Ok(id)
    }

    /// Accept the single counter-offer attached to a negotiation.
    pub fn accept_transfer_counter(&mut self, negotiation_id: u64) -> Result<(), CareerError> {
        let negotiation = self
            .transfer_negotiations
            .iter()
            .find(|negotiation| negotiation.id == negotiation_id)
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState(format!(
                    "transfer negotiation {negotiation_id} does not exist"
                ))
            })?;
        if negotiation.status != TransferNegotiationStatus::Countered {
            return Err(CareerError::InvalidState(
                "this negotiation has no counter-offer to accept".to_string(),
            ));
        }
        let terms = negotiation.counter_terms.ok_or_else(|| {
            CareerError::InvalidState("the counter-offer has no terms".to_string())
        })?;
        let current_club = self
            .world
            .player(negotiation.player_id)
            .ok_or_else(|| CareerError::InvalidState("the player no longer exists".to_string()))?
            .club_id;
        if current_club != negotiation.from_club_id {
            return Err(CareerError::InvalidState(
                "the player has moved since the counter-offer".to_string(),
            ));
        }
        self.check_user_signing_affordable(terms)?;
        if let Some(player) = self.world.player(negotiation.player_id) {
            if player.club_id.is_some() && !self.transfer_window_open() {
                return Err(CareerError::InvalidState(
                    "the transfer window has closed since the counter-offer".to_string(),
                ));
            }
        }
        let (_, record_changes) = self.complete_transfer_with_terms(
            negotiation.player_id,
            self.user_club_id,
            terms.fee,
            terms.wage,
            terms.contract_years,
            terms.role,
            terms.release_clause,
            terms.sell_on_pct,
        )?;
        if let Some(item) = self
            .transfer_negotiations
            .iter_mut()
            .find(|item| item.id == negotiation_id)
        {
            item.status = TransferNegotiationStatus::Accepted;
            item.message = "Counter-offer accepted. The player has signed.".to_string();
        }
        let mut report = DayReport::new(self.date, self.date);
        let mut body = vec![
            format!("The counter-offer was accepted at {}.", money(terms.fee)),
            format!(
                "{} per week · {} years · {}.",
                money(i64::from(terms.wage)),
                terms.contract_years,
                terms.role.label()
            ),
        ];
        if terms.sell_on_pct > 0 {
            body.push(format!(
                "{}-percent sell-on clause included.",
                terms.sell_on_pct
            ));
        }
        if let Some(clause) = terms.release_clause {
            body.push(format!("Release clause set at {}.", money(clause)));
        }
        self.push_inbox(
            &mut report,
            InboxKind::TransferNews,
            format!("Deal agreed: {}", negotiation.player_name),
            body,
            vec![InboxEntity::player(
                negotiation.player_id,
                negotiation.player_name,
            )],
        );
        self.add_record_changes(&record_changes, &mut report);
        Ok(())
    }

    /// Accept or reject an incoming AI bid for one of the user's players.
    pub fn respond_to_transfer_offer(
        &mut self,
        offer_id: u64,
        accept: bool,
    ) -> Result<bool, CareerError> {
        let offer = self
            .transfer_offers
            .iter()
            .find(|offer| offer.id == offer_id && offer.is_active_on(self.date))
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState(format!("transfer offer {offer_id} is no longer active"))
            })?;
        if offer.to_club_id != self.user_club_id {
            return Err(CareerError::InvalidState(
                "this offer is not addressed to your club".to_string(),
            ));
        }
        self.transfer_offers.retain(|item| item.id != offer_id);
        if !accept {
            let mut report = DayReport::new(self.date, self.date);
            self.push_inbox(
                &mut report,
                InboxKind::TransferNews,
                format!("Bid rejected: {}", self.player_name(offer.player_id)),
                vec![format!(
                    "{} had offered {}.",
                    self.club_name(offer.from_club_id),
                    money(offer.fee)
                )],
                vec![
                    InboxEntity::player(offer.player_id, self.player_name(offer.player_id)),
                    InboxEntity::club(offer.from_club_id, self.club_name(offer.from_club_id)),
                ],
            );
            return Ok(false);
        }
        let shape = SquadShape::from_world(&self.world, self.user_club_id);
        if shape.size <= 16 {
            return Err(CareerError::InvalidState(
                "the squad cannot afford to lose another player".to_string(),
            ));
        }
        let player = self.world.player(offer.player_id).ok_or_else(|| {
            CareerError::InvalidState("the offered player no longer exists".to_string())
        })?;
        let group = player.position.group();
        if shape.count_for_group(group) <= SquadShape::minimum_for_group(group) {
            return Err(CareerError::InvalidState(format!(
                "selling this player would leave the squad short at {}",
                group_label(group)
            )));
        }
        if let Some(club_id) = player.club_id {
            if club_id != self.user_club_id {
                return Err(CareerError::InvalidState(
                    "the offered player is no longer at your club".to_string(),
                ));
            }
        }
        if self.active_loan(offer.player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a loaned player cannot be sold permanently".to_string(),
            ));
        }
        if self.pending_transfer_for(offer.player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a player who agreed a pre-contract move cannot be sold".to_string(),
            ));
        }
        let role = SquadRole::Rotation;
        let buyer = self.world.club(offer.from_club_id).ok_or_else(|| {
            CareerError::InvalidState("the bidding club has disappeared".to_string())
        })?;
        let wage = contract_demand(player, buyer, role);
        let (_, record_changes) = self.complete_transfer(
            offer.player_id,
            offer.from_club_id,
            offer.fee,
            wage,
            3,
            role,
        )?;
        let mut report = DayReport::new(self.date, self.date);
        self.push_inbox(
            &mut report,
            InboxKind::TransferNews,
            format!("Player sold: {}", self.player_name(offer.player_id)),
            vec![
                format!(
                    "{} joins {} for {}.",
                    self.player_name(offer.player_id),
                    self.club_name(offer.from_club_id),
                    money(offer.fee)
                ),
                "The fee has been added to the club balance.".to_string(),
            ],
            vec![
                InboxEntity::player(offer.player_id, self.player_name(offer.player_id)),
                InboxEntity::club(offer.from_club_id, self.club_name(offer.from_club_id)),
            ],
        );
        self.add_record_changes(&record_changes, &mut report);
        Ok(true)
    }

    /// Reject every active incoming transfer and loan offer. Returns the number
    /// of bids dismissed.
    pub fn reject_all_incoming_offers(&mut self) -> u32 {
        let transfer_ids: Vec<u64> = self
            .transfer_offers
            .iter()
            .filter(|offer| offer.is_active_on(self.date) && offer.to_club_id == self.user_club_id)
            .map(|offer| offer.id)
            .collect();
        let loan_ids: Vec<u64> = self
            .loan_offers
            .iter()
            .filter(|offer| offer.is_active_on(self.date))
            .map(|offer| offer.id)
            .collect();
        let mut rejected = 0u32;
        for offer_id in transfer_ids {
            if self.respond_to_transfer_offer(offer_id, false).is_ok() {
                rejected = rejected.saturating_add(1);
            }
        }
        for offer_id in loan_ids {
            if self.respond_to_loan_offer(offer_id, false).is_ok() {
                rejected = rejected.saturating_add(1);
            }
        }
        rejected
    }

    fn check_user_signing_affordable(&self, terms: TransferTerms) -> Result<(), CareerError> {
        if terms.fee > self.user_club().balance {
            return Err(CareerError::InvalidState(format!(
                "the club cannot afford the {} fee",
                money(terms.fee)
            )));
        }
        let wage_bill = self.senior_player_wage_bill(self.user_club_id);
        if wage_bill.saturating_add(terms.wage) > self.user_club().wage_budget {
            return Err(CareerError::InvalidState(format!(
                "the wage budget cannot absorb {} per week",
                money(i64::from(terms.wage))
            )));
        }
        Ok(())
    }

    pub fn top_scorers(&self, limit: usize) -> Vec<TopScorer> {
        top_scorers(&self.player_stats, &self.world, limit)
    }

    /// True when a player is listed for transfer, including AI fire-sale
    /// listings created by rare world events.
    pub fn is_transfer_listed(&self, player_id: PlayerId) -> bool {
        self.transfer_list.contains(&player_id) || self.fire_sale_listings.contains_key(&player_id)
    }

    /// Asking discount (percentage of market value) for an AI fire-sale player.
    pub fn transfer_listing_discount(&self, player_id: PlayerId) -> Option<u8> {
        self.fire_sale_listings.get(&player_id).copied()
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

    /// The user's earliest unplayed fixture across League, Domestic Cup, and
    /// Continental Cup competition, by date.
    pub fn next_user_fixture(&self) -> Option<NextUserFixture> {
        let fixture = self
            .world
            .fixtures
            .iter()
            .filter(|fixture| {
                fixture.result.is_none()
                    && fixture.season_start_year == self.season_start_year
                    && fixture.date >= self.date
                    && (fixture.home_club_id == self.user_club_id
                        || fixture.away_club_id == self.user_club_id)
            })
            .min_by_key(|fixture| (fixture.date, fixture.id))?;
        let is_home = fixture.home_club_id == self.user_club_id;
        let opponent_club_id = if is_home {
            fixture.away_club_id
        } else {
            fixture.home_club_id
        };
        let stage_label = if fixture.is_cup() {
            Some(self.cup_descriptor(fixture).1)
        } else {
            None
        };
        let round_label = stage_label
            .clone()
            .unwrap_or_else(|| format!("Matchday {}", fixture.matchday));
        Some(NextUserFixture {
            fixture_id: fixture.id,
            date: fixture.date,
            competition: fixture.competition,
            competition_label: self.fixture_competition_label(fixture),
            is_cup: fixture.is_cup(),
            stage_label,
            round_label,
            matchday: fixture.matchday,
            home_club_id: fixture.home_club_id,
            away_club_id: fixture.away_club_id,
            home_name: self.club_name(fixture.home_club_id),
            home_short: self
                .world
                .club(fixture.home_club_id)
                .map_or_else(|| "HOM".to_string(), |club| club.short_name.clone()),
            away_name: self.club_name(fixture.away_club_id),
            away_short: self
                .world
                .club(fixture.away_club_id)
                .map_or_else(|| "AWY".to_string(), |club| club.short_name.clone()),
            opponent_club_id,
            opponent_name: self.club_name(opponent_club_id),
            opponent_short: self
                .world
                .club(opponent_club_id)
                .map_or_else(|| "OPP".to_string(), |club| club.short_name.clone()),
            is_home,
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

        let home_team =
            self.build_team_against(fixture.home_club_id, Some(fixture.away_club_id))?;
        let away_team =
            self.build_team_against(fixture.away_club_id, Some(fixture.home_club_id))?;
        let home_club = self.world.club(fixture.home_club_id);
        let away_club = self.world.club(fixture.away_club_id);
        let league_name = if fixture.is_cup() {
            self.cup_descriptor(fixture).0
        } else {
            self.world
                .league(fixture.league_id)
                .map_or_else(|| "League".to_string(), |league| league.name.clone())
        };
        let seed = match_seed(self.seed, fixture.id, fixture.season_start_year);
        let colours = |club: Option<&Club>| -> (String, String) {
            club.map_or_else(
                || ("#78F2AD".to_string(), "#0C120E".to_string()),
                |club| (club.colors.primary.to_hex(), club.colors.secondary.to_hex()),
            )
        };
        let (home_primary, home_secondary) = colours(home_club);
        let (away_primary, away_secondary) = colours(away_club);
        let fallback_colors = crate::ClubColors {
            primary: crate::Color::rgb(120, 242, 173),
            secondary: crate::Color::rgb(12, 18, 14),
        };
        let visual = |club: Option<&Club>| match club {
            Some(club) => club.visual_identity(),
            None => derive_club_visual_identity(0, fallback_colors),
        };
        let home_visual = visual(home_club);
        let away_visual = visual(away_club);

        let rivalry_kind = self
            .world
            .rivalry_between(fixture.home_club_id, fixture.away_club_id)
            .map(|rivalry| rivalry.kind);
        let user_goal_totals = self
            .player_club_totals
            .get(&self.user_club_id)
            .map(|players| {
                players
                    .iter()
                    .map(|(player_id, total)| (*player_id, total.goals))
                    .collect()
            })
            .unwrap_or_default();
        Ok(LiveMatchSetup {
            fixture_id: fixture.id,
            league_id: fixture.league_id,
            league_name: league_name.clone(),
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
            home_visual,
            away_visual,
            user_side,
            config: MatchConfig::new(seed, home_team, away_team)
                .with_knockout(fixture.is_cup())
                .with_high_stakes(self.high_stakes_fixture(fixture))
                .with_directive(self.current_directive_kind()),
            rivalry_kind,
            user_goal_totals,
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

    /// Advance one day while leaving the user's fixture unplayed.
    ///
    /// The background worker uses this to drive Continue day by day so it can
    /// publish progress and honour cancellation between days. The semantics match
    /// [`Game::advance_to_matchday`]: every other fixture is committed, but the
    /// user's kick-off stays open for the live session.
    pub fn step_day_deferring_user_match(&mut self) -> Result<DayReport, CareerError> {
        self.step_day_with_mode(true)
    }

    /// Step a day, optionally leaving the user's fixture unplayed.
    ///
    /// The live-match flow needs the matchday's background results committed so
    /// tables and player fitness are ready before kick-off, but the user's own
    /// fixture must stay open for the interactive session.
    fn step_day_with_mode(&mut self, defer_user_match: bool) -> Result<DayReport, CareerError> {
        let from = self.date;
        let to = from.add_days(1);
        let mut report = DayReport::new(from, to);

        // Moving past deadline day resolves any remaining beats so headless
        // soaks and players who ignored the stop both finish the window cleanly.
        if self
            .deadline_day
            .as_ref()
            .is_some_and(|state| state.date == from)
        {
            self.resolve_deadline_remaining(&mut report);
            self.deadline_day = None;
        }

        self.date = to;
        self.days_simulated = self.days_simulated.saturating_add(1);

        if from.month() != to.month() {
            self.maybe_award_month_end(from, &mut report);
        }

        if self.should_rollover_season() {
            self.rollover_season(&mut report)?;
        }

        self.recover_players();
        self.advance_scouting(&mut report);
        if self.process_pending_transfer_negotiations(&mut report) {
            report.transfer_offer_received = true;
        }
        self.process_loan_option_prompts(&mut report);
        self.pay_weekly_wages(&mut report);
        if self.finance.sponsor_offers.is_some() && !self.finance.sponsor_offer_prompted {
            self.finance.sponsor_offer_prompted = true;
            self.push_sponsor_offer_inbox(&mut report);
        }
        self.advance_facility_projects();
        self.run_ai_transfer_market(&mut report);
        self.run_ai_pre_contract_market(&mut report);
        self.maybe_evaluate_wishlist_briefs();
        // Safety net: no AI sale may leave a club unable to field a keeper.
        self.ensure_roster_minimums();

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
        // Any user fixture today is a matchday stop, whether it is a league,
        // domestic cup, or continental cup tie.
        let played_user_matchday = user_fixture_index.is_some();

        if !fixtures_today.is_empty() {
            self.simulate_day(&fixtures_today, user_fixture_index, &mut report)?;
        } else if !deferred_user_match {
            self.maybe_training_injury(&mut report);
        }
        crate::cup::progress_after_day(self, &mut report);
        if deferred_user_match {
            self.maybe_push_matchday_preview(&mut report);
        }

        self.maybe_identity_midseason_note(&mut report);
        self.maybe_generate_job_offers(&mut report);
        let season = self.season_start_year;
        if self.manager_midseason_reviewed_season != Some(season)
            && self.date.month() == 1
            && self.date.day() >= 15
        {
            self.manager_midseason_reviewed_season = Some(season);
            let _ = self.run_midseason_manager_sackings(&mut report);
            let _ = crate::world_events::run_midseason_world_events(self, &mut report);
        }

        if self.maybe_transfer_offer(&mut report) {
            report.transfer_offer_received = true;
        }
        let deadline_started = self.maybe_begin_transfer_deadline(&mut report);

        report.month_changed = from.month() != to.month();
        if report.month_changed && !report.season_changed {
            self.add_board_update(&mut report);
        }

        report.stop = if report.user_match.is_some() || played_user_matchday {
            Some(StopReason::UserMatch)
        } else if deadline_started {
            Some(StopReason::TransferDeadline)
        } else if deferred_user_match {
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
        let mut user_milestones: Vec<PlayerMilestone> = Vec::new();
        let mut user_record_changes: Vec<ClubRecordChange> = Vec::new();
        for played in background {
            let _ = self.commit_match(played, &player_index, report)?;
        }
        if let Some(played) = user_played {
            let outcome = self.commit_match(played, &player_index, report)?;
            user_ratings = Some(outcome.ratings);
            user_milestones = outcome.milestones;
            user_record_changes = outcome.record_changes;
        }

        if let Some((fixture_id, match_report)) = user_news {
            if let (Some(ratings), Some(summary)) = (user_ratings, self.match_summary(fixture_id)) {
                report.user_match = Some(summary.clone());
                self.add_user_match_report(fixture_id, &match_report, &ratings, &summary, report);
                self.add_match_milestones(&user_milestones, &summary, report);
                self.add_record_changes(&user_record_changes, report);
                if self
                    .world
                    .fixtures
                    .iter()
                    .find(|fixture| fixture.id == fixture_id)
                    .is_some_and(Fixture::is_cup)
                {
                    self.add_cup_roundup(&summary, report);
                } else {
                    self.add_league_roundup(&summary, report);
                }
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

        let home_team =
            self.build_team_against(fixture.home_club_id, Some(fixture.away_club_id))?;
        let away_team =
            self.build_team_against(fixture.away_club_id, Some(fixture.home_club_id))?;
        let seed = match_seed(self.seed, fixture.id, fixture.season_start_year);
        let assistant_ratings = [
            self.staff_rating(fixture.home_club_id, StaffRole::AssistantManager),
            self.staff_rating(fixture.away_club_id, StaffRole::AssistantManager),
        ];
        let report = simulate_match_with_auto_subs(
            MatchConfig::new(seed, home_team.clone(), away_team.clone())
                .with_knockout(fixture.is_cup())
                .with_high_stakes(self.high_stakes_fixture(&fixture))
                .with_directive(self.current_directive_kind()),
            assistant_ratings,
        )?;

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
        let outcome = self.commit_match(played, &player_index, &mut day)?;
        let summary = self.match_summary(fixture_id).ok_or_else(|| {
            CareerError::InvalidState(format!("fixture {fixture_id} did not commit a result"))
        })?;
        day.user_match = Some(summary.clone());
        self.maybe_identity_midseason_note(&mut day);
        self.add_user_match_report(
            fixture_id,
            &match_news.1,
            &outcome.ratings,
            &summary,
            &mut day,
        );
        self.add_match_milestones(&outcome.milestones, &summary, &mut day);
        self.add_record_changes(&outcome.record_changes, &mut day);
        if self
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.id == fixture_id)
            .is_some_and(Fixture::is_cup)
        {
            self.add_cup_roundup(&summary, &mut day);
        } else {
            self.add_league_roundup(&summary, &mut day);
        }
        crate::cup::progress_after_day(self, &mut day);
        day.stop = Some(StopReason::UserMatch);
        Ok(day)
    }

    fn build_team(&self, club_id: ClubId) -> Result<MatchTeam, CareerError> {
        self.build_team_against(club_id, None)
    }

    fn build_team_against(
        &self,
        club_id: ClubId,
        opponent_id: Option<ClubId>,
    ) -> Result<MatchTeam, CareerError> {
        let formation = self.tactics_for_club(club_id, opponent_id);
        let mut unavailable: HashSet<PlayerId> = self
            .injuries
            .values()
            .filter(|injury| injury.club_id == club_id && injury.days_remaining > 0)
            .map(|injury| injury.player_id)
            .collect();
        if let Some(opponent_id) = opponent_id {
            for loan in &self.loans {
                if loan.borrowing_club_id == club_id && loan.parent_club_id == opponent_id {
                    unavailable.insert(loan.player_id);
                }
            }
        }

        let mut team = match MatchTeam::from_world_with_unavailable(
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
        team = team.with_pair_starts(&self.pair_starts);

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
        let club = self.world.club(club_id);
        MatchTeam::new(
            team.club_id,
            team.name.clone(),
            team.tactics,
            team.players.clone(),
            self.user_lineup.clone(),
        )
        .map(|team| {
            team.with_captains(
                club.and_then(|club| club.captain_id),
                club.and_then(|club| club.vice_captain_id),
            )
            .with_pair_starts(&self.pair_starts)
        })
        .map_err(CareerError::from)
    }

    /// Whether a fixture is a derby, six-pointer, or cup knockout.
    fn high_stakes_fixture(&self, fixture: &Fixture) -> bool {
        if fixture.is_cup() && fixture.stage != Some(crate::CupStage::Group) {
            return true;
        }
        if self
            .world
            .rivalry_between(fixture.home_club_id, fixture.away_club_id)
            .is_some_and(|rivalry| rivalry.kind == RivalryKind::Derby)
        {
            return true;
        }
        if fixture.competition == crate::FixtureCompetition::League {
            if let Some(table) = self.tables.get(&fixture.league_id) {
                if let (Some(home), Some(away)) = (
                    table.row(fixture.home_club_id),
                    table.row(fixture.away_club_id),
                ) {
                    let played = home.played.min(away.played);
                    let position_gap = home.position.abs_diff(away.position);
                    let points_gap = home.points.abs_diff(away.points);
                    let club_count = table.rows.len() as u16;
                    let battle_at_top = home.position <= 6 && away.position <= 6;
                    let battle_at_bottom =
                        home.position + 5 >= club_count && away.position + 5 >= club_count;
                    if played >= 10
                        && position_gap <= 4
                        && points_gap <= 6
                        && (battle_at_top || battle_at_bottom)
                    {
                        return true;
                    }
                }
            }
        }
        false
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
            .senior_players_of_club(self.user_club_id)
            .filter(|candidate| !self.injuries.contains_key(&candidate.id))
            .collect();
        let slots = self.user_tactics.formation.slots();
        let score = |candidate: &crate::Player, slot: crate::FormationSlot| {
            let familiarity = crate::positional_familiarity(candidate, slot.position).multiplier;
            let form = 0.90
                + f32::from(candidate.form) / 100.0
                + (f32::from(candidate.morale) - 10.0) / 200.0;
            let fitness = 0.85 + f32::from(candidate.fitness) / 100.0 * 0.15;
            familiarity * f32::from(candidate.hidden.current_ability) * form * fitness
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

    /// Balanced bench order for the current starting XI and tactics. Used by the
    /// tactics DTO so substitutes show useful positional cover first.
    pub fn user_bench_order(&self) -> Vec<PlayerId> {
        let Ok(team) = self.build_team(self.user_club_id) else {
            return Vec::new();
        };
        crate::match_engine::balanced_bench_order(&team.players, &team.starters, &team.tactics)
    }

    /// Set or clear the one active positional retraining target for a managed
    /// senior or academy player.
    pub fn set_player_retraining(
        &mut self,
        player_id: PlayerId,
        target: Option<crate::Position>,
    ) -> Result<(), CareerError> {
        let user_club_id = self.user_club_id;
        let player = self
            .world
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("player {player_id} does not exist"))
            })?;
        if player.club_id != Some(user_club_id) {
            return Err(CareerError::InvalidState(
                "only managed-club players can be retrained".to_string(),
            ));
        }
        let Some(target) = target else {
            player.retraining_position = None;
            player.retraining_progress = 0;
            return Ok(());
        };
        if player.position == target {
            return Err(CareerError::InvalidState(
                "that player is already natural in that position".to_string(),
            ));
        }
        if player.secondary_positions.contains(&target) {
            return Err(CareerError::InvalidState(
                "that player is already accomplished in that position".to_string(),
            ));
        }
        if (player.position == crate::Position::Goalkeeper)
            != (target == crate::Position::Goalkeeper)
        {
            return Err(CareerError::InvalidState(
                "goalkeepers cannot retrain as outfielders or vice versa".to_string(),
            ));
        }
        if player.retraining_position != Some(target) {
            player.retraining_position = Some(target);
            player.retraining_progress = 0;
        }
        Ok(())
    }

    /// Advance every active retraining plan one week. Match minutes played in
    /// the target slot add a bonus, and completion permanently adds the
    /// position to the player's secondary roles.
    fn advance_player_retraining(&mut self, report: &mut DayReport) {
        let support: HashMap<ClubId, (u8, u8)> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                let training_level = self.club_facilities(club.id).training_level;
                let coach = self.world.staff_rating(club.id, StaffRole::FirstTeamCoach);
                (club.id, (training_level, coach))
            })
            .collect();
        let week_minutes = std::mem::take(&mut self.retraining_week_minutes);
        let mut completions: Vec<(PlayerId, String, crate::Position, ClubId)> = Vec::new();
        for player in &mut self.world.players {
            let Some(target) = player.retraining_position else {
                continue;
            };
            if player.position == target || player.secondary_positions.contains(&target) {
                player.retraining_position = None;
                player.retraining_progress = 0;
                continue;
            }
            let Some(club_id) = player.club_id else {
                continue;
            };
            let (training_level, coach) = support.get(&club_id).copied().unwrap_or((1, 0));
            let minutes = week_minutes.get(&player.id).copied().unwrap_or(0);
            let gain =
                crate::retraining_weekly_gain(player, target, training_level, coach, minutes);
            if gain <= 0.0 {
                continue;
            }
            let next = f32::from(player.retraining_progress) + gain;
            if next >= 100.0 {
                if !player.secondary_positions.contains(&target) {
                    player.secondary_positions.push(target);
                }
                player.retraining_position = None;
                player.retraining_progress = 0;
                completions.push((player.id, player.name.clone(), target, club_id));
            } else {
                player.retraining_progress = next.round().clamp(0.0, 99.0) as u8;
            }
        }
        let user_club_id = self.user_club_id;
        for (player_id, name, target, club_id) in completions {
            if club_id != user_club_id {
                continue;
            }
            let club_name = self.user_club().name.clone();
            self.push_inbox(
                report,
                InboxKind::PlayerDevelopment,
                format!("Retraining complete — {name}"),
                vec![format!(
                    "{name} has completed positional retraining and is now accomplished at {}.",
                    target.code()
                )],
                vec![
                    InboxEntity::player(player_id, name),
                    InboxEntity::club(club_id, club_name),
                ],
            );
        }
    }

    fn tactics_for_club(&self, club_id: ClubId, opponent_id: Option<ClubId>) -> Tactics {
        if club_id == self.user_club_id {
            return self.user_tactics;
        }
        let formation = default_formation_for_club(club_id);
        let identity = self.club_identity(club_id);
        let reputation_edge = opponent_id.map_or(0, |opponent_id| {
            let own = self.world.club(club_id).map_or(0, |club| club.reputation);
            let opponent = self
                .world
                .club(opponent_id)
                .map_or(0, |club| club.reputation);
            i16::from(own).saturating_sub(i16::from(opponent)) as i8
        });
        ai_tactics_for_identity(&identity, formation, reputation_edge)
    }

    fn match_detail_from_report(&self, report: &MatchReport) -> MatchDetail {
        let mut events = Vec::new();
        for event in &report.events {
            let ctx = event.ctx();
            match event {
                MatchEvent::Goal {
                    scorer,
                    assist,
                    score,
                    ..
                } => events.push(MatchKeyEventRecord {
                    minute: ctx.minute,
                    side: ctx.side,
                    kind: "goal".to_string(),
                    player_id: Some(*scorer),
                    player_name: self.player_name(*scorer),
                    partner_id: *assist,
                    partner_name: assist.map(|player_id| self.player_name(player_id)),
                    reason: None,
                    score_home: Some(score.0),
                    score_away: Some(score.1),
                }),
                MatchEvent::YellowCard { player, reason, .. } => {
                    events.push(MatchKeyEventRecord {
                        minute: ctx.minute,
                        side: ctx.side,
                        kind: "yellow_card".to_string(),
                        player_id: Some(*player),
                        player_name: self.player_name(*player),
                        partner_id: None,
                        partner_name: None,
                        reason: Some(reason.label().to_string()),
                        score_home: None,
                        score_away: None,
                    });
                }
                MatchEvent::RedCard { player, reason, .. } => {
                    events.push(MatchKeyEventRecord {
                        minute: ctx.minute,
                        side: ctx.side,
                        kind: "red_card".to_string(),
                        player_id: Some(*player),
                        player_name: self.player_name(*player),
                        partner_id: None,
                        partner_name: None,
                        reason: Some(reason.label().to_string()),
                        score_home: None,
                        score_away: None,
                    });
                }
                MatchEvent::Substitution {
                    player_off,
                    player_on,
                    ..
                } => events.push(MatchKeyEventRecord {
                    minute: ctx.minute,
                    side: ctx.side,
                    kind: "substitution".to_string(),
                    player_id: Some(*player_off),
                    player_name: self.player_name(*player_off),
                    partner_id: Some(*player_on),
                    partner_name: Some(self.player_name(*player_on)),
                    reason: None,
                    score_home: None,
                    score_away: None,
                }),
                MatchEvent::Injury {
                    player, severity, ..
                } => events.push(MatchKeyEventRecord {
                    minute: ctx.minute,
                    side: ctx.side,
                    kind: "injury".to_string(),
                    player_id: Some(*player),
                    player_name: self.player_name(*player),
                    partner_id: None,
                    partner_name: None,
                    reason: Some(severity.label().to_string()),
                    score_home: None,
                    score_away: None,
                }),
                _ => {}
            }
        }
        let home = &report.stats.home;
        let away = &report.stats.away;
        let home_possession_tenths = (report.stats.home_possession_percent() * 10.0)
            .round()
            .clamp(0.0, 1000.0) as u16;
        MatchDetail {
            possession_home_tenths: home_possession_tenths,
            home: MatchTeamDetail {
                shots: home.shots,
                shots_on_target: home.shots_on_target,
                fouls: home.fouls,
                yellow_cards: home.yellow_cards,
                red_cards: home.red_cards,
            },
            away: MatchTeamDetail {
                shots: away.shots,
                shots_on_target: away.shots_on_target,
                fouls: away.fouls,
                yellow_cards: away.yellow_cards,
                red_cards: away.red_cards,
            },
            events,
            extra_time: report.extra_time,
            shootout: report.shootout.clone(),
        }
    }

    fn commit_match(
        &mut self,
        played: PlayedFixture,
        player_index: &HashMap<PlayerId, usize>,
        report: &mut DayReport,
    ) -> Result<CommitOutcome, CareerError> {
        let fixture_snapshot = self
            .world
            .fixtures
            .get(played.fixture_index)
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState(format!("missing fixture {}", played.fixture_id))
            })?;
        let (home_attendance, home_gate) = self.match_gate_for_fixture(&fixture_snapshot);
        self.settle_matchday_finance(&played, home_gate);
        let match_detail = self.match_detail_from_report(&played.report);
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
        self.match_details.insert(played.fixture_id, match_detail);
        self.record_ai_manager_match_result(
            played.home_club_id,
            played.away_club_id,
            result.home_goals,
            result.away_goals,
        );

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
        self.track_retraining_minutes(&played, &ratings);
        self.record_match_identity(&played, &ratings);
        let chapter_league_match = crate::board_chapter::is_league_match_for_chapter(
            fixture_snapshot.competition,
            fixture_snapshot.home_club_id,
            fixture_snapshot.away_club_id,
            self.user_club_id,
        );
        let chapter_youth_starters = if chapter_league_match {
            let user_team = if fixture_snapshot.home_club_id == self.user_club_id {
                &played.home_team
            } else {
                &played.away_team
            };
            user_team
                .starters
                .iter()
                .filter(|player_id| {
                    self.world.player(**player_id).is_some_and(|player| {
                        player.age <= 21 || player.squad_tier == SquadTier::Academy
                    })
                })
                .count()
        } else {
            0
        };
        self.record_chapter_youth_match(chapter_league_match, chapter_youth_starters);
        let (home_alignment, away_alignment) = self
            .match_identity_pulses
            .get(&played.fixture_id)
            .map_or((0, 0), |pair| {
                (pair.home.alignment_score, pair.away.alignment_score)
            });
        self.record_club_match_stats(&played, home_alignment, away_alignment, home_attendance);
        // Seed active stints before folding the new match into player_stats so
        // legacy saves mid-season keep the games already played this season.
        self.ensure_player_season_stints();
        let debuts = self.detect_debuts(&played, &ratings);
        record_match_stats(&mut self.player_stats, &ratings);
        let user_league_id = self.user_league_id();
        if fixture_snapshot.competition == crate::FixtureCompetition::League
            && fixture_snapshot.league_id == user_league_id
        {
            let key = format!("{:04}-{:02}", self.date.year(), self.date.month());
            let monthly = self.monthly_player_stats.entry(key).or_default();
            record_match_stats(monthly, &ratings);
        }
        for rating in &ratings {
            if rating.minutes > 0 {
                self.record_player_stint_match(rating);
            }
        }
        let (milestones, record_changes) =
            self.record_club_memory_match(&played, &ratings, &fixture_snapshot);
        record_pair_starts(&mut self.pair_starts, &played.home_team.starters);
        record_pair_starts(&mut self.pair_starts, &played.away_team.starters);
        self.apply_match_morale(&played, &ratings);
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

        Ok(CommitOutcome {
            ratings,
            milestones,
            record_changes,
        })
    }

    fn track_retraining_minutes(&mut self, played: &PlayedFixture, ratings: &[PlayerMatchRating]) {
        let mut slot_positions: HashMap<PlayerId, crate::Position> = HashMap::new();
        for (team, side) in [
            (&played.home_team, TeamSide::Home),
            (&played.away_team, TeamSide::Away),
        ] {
            let slots = team.tactics.formation.slots();
            for (index, player_id) in team.starters.iter().enumerate() {
                if let Some(slot) = slots.get(index) {
                    slot_positions.insert(*player_id, slot.position);
                }
            }
            for event in &played.report.events {
                if let MatchEvent::Substitution {
                    ctx,
                    player_off,
                    player_on,
                    ..
                } = event
                {
                    if ctx.side == Some(side) {
                        let position = slot_positions
                            .remove(player_off)
                            .or_else(|| team.player(*player_off).map(|player| player.position));
                        if let Some(position) = position {
                            slot_positions.insert(*player_on, position);
                        }
                    }
                }
            }
        }
        let contributions: Vec<(PlayerId, u16)> = ratings
            .iter()
            .filter(|rating| rating.minutes > 0)
            .filter_map(|rating| {
                let player = self.world.player(rating.player_id)?;
                let target = player.retraining_position?;
                if slot_positions.get(&rating.player_id).copied() == Some(target) {
                    Some((rating.player_id, rating.minutes))
                } else {
                    None
                }
            })
            .collect();
        for (player_id, minutes) in contributions {
            *self.retraining_week_minutes.entry(player_id).or_insert(0) += minutes;
        }
    }

    /// Losing streaks dent squad morale. A playing captain (or vice-captain)
    /// cushions the dip through Leadership, and a Cult Hero slows it further.
    fn apply_match_morale(&mut self, played: &PlayedFixture, ratings: &[PlayerMatchRating]) {
        let home_goals = played.report.home_goals;
        let away_goals = played.report.away_goals;
        let fixture_date = self
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.id == played.fixture_id)
            .map(|fixture| fixture.date)
            .unwrap_or(self.date);
        for (club_id, scored, conceded, is_home) in [
            (played.home_club_id, home_goals, away_goals, true),
            (played.away_club_id, away_goals, home_goals, false),
        ] {
            if scored >= conceded {
                continue;
            }
            let morale_charter_multiplier = self.world.club(club_id).map_or(1.0, |club| {
                crate::charter::home_morale_dip_multiplier(club, is_home)
            });
            let previous_streak =
                self.previous_loss_streak(club_id, played.fixture_id, fixture_date);
            if previous_streak < 2 {
                continue;
            }
            let streak = previous_streak.saturating_add(1);
            let base_chance = (0.20 + 0.05 * f32::from(streak.saturating_sub(3))).min(0.45);
            let appeared: HashSet<PlayerId> = ratings
                .iter()
                .filter(|rating| rating.club_id == club_id && rating.minutes > 0)
                .map(|rating| rating.player_id)
                .collect();
            let leader_leadership = self
                .world
                .club(club_id)
                .and_then(|club| active_match_leader(club, &appeared))
                .and_then(|(leader_id, _)| self.world.player(leader_id))
                .map_or(0, |player| player.attributes.leadership);
            let cult_hero_active = appeared.iter().any(|player_id| {
                self.world
                    .player(*player_id)
                    .is_some_and(|player| player.has_trait(PlayerTrait::CultHero))
            });
            let seed = self.seed;
            let fixture_id = played.fixture_id;
            for player in self.world.players.iter_mut().filter(|player| {
                player.club_id == Some(club_id) && player.squad_tier == SquadTier::Senior
            }) {
                if player.morale <= 5 {
                    continue;
                }
                let mut multiplier = defeat_morale_dip_multiplier(player, leader_leadership)
                    * morale_charter_multiplier;
                if cult_hero_active {
                    multiplier *= 0.85;
                }
                let roll = deterministic_roll(
                    seed ^ u64::from(fixture_id),
                    u64::from(player.id),
                    u64::from(club_id),
                ) as f32
                    / 10_000.0;
                if roll < base_chance * multiplier {
                    player.morale = player.morale.saturating_sub(1).max(1);
                }
            }
        }
    }

    fn previous_loss_streak(
        &self,
        club_id: ClubId,
        current_fixture_id: FixtureId,
        current_date: crate::GameDate,
    ) -> u16 {
        let mut played: Vec<&Fixture> = self
            .world
            .fixtures
            .iter()
            .filter(|fixture| {
                fixture.id != current_fixture_id
                    && fixture.result.is_some()
                    && fixture.date <= current_date
                    && (fixture.home_club_id == club_id || fixture.away_club_id == club_id)
            })
            .collect();
        played.sort_by(|first, second| {
            second
                .date
                .cmp(&first.date)
                .then_with(|| second.matchday.cmp(&first.matchday))
                .then_with(|| second.id.cmp(&first.id))
        });
        let mut streak = 0u16;
        for fixture in played {
            let result = fixture.result.expect("filtered to played fixtures");
            let (scored, conceded) = if fixture.home_club_id == club_id {
                (result.home_goals, result.away_goals)
            } else {
                (result.away_goals, result.home_goals)
            };
            if scored < conceded {
                streak = streak.saturating_add(1);
            } else {
                break;
            }
        }
        streak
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
        let support: HashMap<ClubId, (u8, u8)> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                (
                    club.id,
                    (
                        self.world
                            .facilities_of_club(club.id)
                            .map_or(0, |facilities| facilities.training_level),
                        self.world
                            .staff_rating(club.id, StaffRole::AssistantManager),
                    ),
                )
            })
            .collect();
        for player in &mut self.world.players {
            let (training_level, assistant) = player
                .club_id
                .and_then(|club_id| support.get(&club_id).copied())
                .unwrap_or((0, 0));
            let recovery = 3
                + player.attributes.stamina / 3
                + training_level / 3
                + assistant_recovery_bonus(assistant) / 2;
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

    fn advance_scouting(&mut self, report: &mut DayReport) {
        let completed: Vec<PlayerId> = {
            let mut completed = Vec::new();
            for (player_id, assignment) in &mut self.scout_assignments {
                assignment.days_remaining = assignment.days_remaining.saturating_sub(1);
                if assignment.days_remaining == 0 {
                    completed.push(*player_id);
                }
            }
            completed
        };
        for player_id in completed {
            self.scout_assignments.remove(&player_id);
            self.scouted_players.insert(player_id);
            let Some(player) = self.world.player(player_id).cloned() else {
                continue;
            };
            let name = player.name.clone();
            let ability = player.hidden.current_ability;
            let potential = player.hidden.potential;
            let club_name = player
                .club_id
                .and_then(|club_id| self.world.club(club_id))
                .map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
            let best_scout = self.best_scout(self.user_club_id).cloned();
            let region_bonus = best_scout
                .as_ref()
                .and_then(|scout| scout.region_specialty)
                .is_some_and(|region| region == player.nation_id);
            let report_data =
                self.file_structured_report(&player, best_scout.as_ref(), region_bonus);
            let band = report_data.potential_band.label();
            let mut entities = vec![InboxEntity::player(player_id, name.clone())];
            if let Some(club_id) = player.club_id {
                entities.push(InboxEntity::club(club_id, club_name.clone()));
            }
            self.push_inbox(
                report,
                InboxKind::ScoutingReport,
                format!("Scout report: {name}"),
                vec![
                    format!("{club_name} · CA {ability} · potential {potential} · {band}."),
                    "Exact attributes are now available on the player screen.".to_string(),
                ],
                entities,
            );
        }

        self.advance_scout_assignments();
        self.maybe_push_scouting_digest(report);
    }

    fn advance_scout_assignments(&mut self) {
        let today = self.date;
        let scout_ids: Vec<StaffId> = self.scouting_assignments.keys().copied().collect();
        let mut due: Vec<(StaffId, Staff, ScoutingAssignment)> = Vec::new();
        for scout_id in scout_ids {
            let Some(scout) = self
                .world
                .staff
                .iter()
                .find(|member| member.id == scout_id)
                .cloned()
            else {
                self.scouting_assignments.remove(&scout_id);
                continue;
            };
            if scout.role != StaffRole::Scout || scout.club_id != Some(self.user_club_id) {
                continue;
            }
            let Some(assignment) = self.scouting_assignments.get_mut(&scout_id) else {
                continue;
            };
            if assignment.paused {
                continue;
            }
            assignment.days_until_evaluation = assignment.days_until_evaluation.max(1) - 1;
            if assignment.days_until_evaluation == 0 {
                due.push((scout_id, scout, assignment.clone()));
            }
        }
        for (scout_id, scout, assignment) in due {
            let produced = self
                .evaluate_scout_assignment(&scout, &assignment)
                .is_some();
            let interval = assignment_interval_days(&scout, &assignment, &self.world);
            if let Some(stored) = self.scouting_assignments.get_mut(&scout_id) {
                if stored.same_focus(&assignment) {
                    stored.days_until_evaluation = interval;
                    stored.last_evaluated_on = Some(today);
                    if produced {
                        stored.reports_filed = stored.reports_filed.saturating_add(1);
                    }
                }
            }
        }
    }

    fn evaluate_scout_assignment(
        &mut self,
        scout: &Staff,
        assignment: &ScoutingAssignment,
    ) -> Option<ScoutingReport> {
        let identity = self.club_identity(self.user_club_id);
        let date = self.date;
        let mut fresh: Vec<PlayerId> = Vec::new();
        let mut seen: Vec<PlayerId> = Vec::new();
        for player in &self.world.players {
            if player.club_id == Some(self.user_club_id)
                || self.is_player_fully_scouted(player.id)
                || !assignment.matches_player(player, &self.world, date, &identity)
            {
                continue;
            }
            if self
                .scouting_reports
                .iter()
                .any(|report| report.player_id == player.id)
            {
                seen.push(player.id);
            } else {
                fresh.push(player.id);
            }
        }
        let mut pool = if fresh.is_empty() { seen } else { fresh };
        pool.sort_unstable();
        if pool.is_empty() {
            return None;
        }
        let pick = scouting_pick_index(self.seed, scout.id, date, pool.len());
        let player_id = pool[pick];
        let player = self.world.player(player_id)?.clone();
        let region_bonus = scout.region_specialty == Some(player.nation_id)
            || assignment.targets_scout_region(scout, &self.world);
        Some(self.file_structured_report(&player, Some(scout), region_bonus))
    }

    fn file_structured_report(
        &mut self,
        player: &Player,
        scout: Option<&Staff>,
        region_bonus: bool,
    ) -> ScoutingReport {
        let club = self.user_club().clone();
        let identity = self.club_identity(self.user_club_id);
        let fallback = Staff {
            id: 0,
            name: "Club Scout".to_string(),
            nationality_id: player.nation_id,
            age: 45,
            role: StaffRole::Scout,
            rating: 8,
            wage_weekly: 1,
            contract_expiry: self.date,
            club_id: Some(self.user_club_id),
            judging_ability: 8,
            judging_potential: 8,
            region_specialty: None,
            former_player_id: None,
            mentor_club_id: None,
            former_player_of_user: false,
            career_apps_for_user: 0,
        };
        let scout = scout.unwrap_or(&fallback);
        let id = self.next_scouting_report_id.max(1);
        self.next_scouting_report_id = id.saturating_add(1);
        let report = build_scouting_report(ReportInput {
            id,
            player,
            scout,
            club: &club,
            identity: &identity,
            date: self.date,
            season_start_year: self.season_start_year,
            region_bonus,
            seed_salt: self.seed,
        });
        self.scouting_reports.push(report.clone());
        if self.scouting_reports.len() > 400 {
            let overflow = self.scouting_reports.len() - 400;
            self.scouting_reports.drain(0..overflow);
        }
        report
    }

    fn maybe_push_scouting_digest(&mut self, day_report: &mut DayReport) {
        if !self.days_simulated.is_multiple_of(7) {
            return;
        }
        let since = self.last_scouting_digest_on;
        let mut new_reports: Vec<ScoutingReport> = self
            .scouting_reports
            .iter()
            .filter(|report| {
                !report.dismissed
                    && matches!(report.grade, ScoutGrade::A | ScoutGrade::B)
                    && since.is_none_or(|date| report.created_on > date)
            })
            .cloned()
            .collect();
        if new_reports.is_empty() {
            return;
        }
        new_reports.sort_by(|first, second| {
            first
                .grade
                .cmp(&second.grade)
                .then_with(|| second.ability_high.cmp(&first.ability_high))
                .then_with(|| first.id.cmp(&second.id))
        });
        let a_count = new_reports
            .iter()
            .filter(|report| report.grade == ScoutGrade::A)
            .count();
        let b_count = new_reports.len().saturating_sub(a_count);
        let top: Vec<ScoutingReport> = new_reports.iter().take(3).cloned().collect();
        let summaries: Vec<String> = top
            .iter()
            .map(|report| {
                format!(
                    "{} ({}, {})",
                    self.player_name(report.player_id),
                    report.grade.label(),
                    report.potential_band.label()
                )
            })
            .collect();
        let entities: Vec<InboxEntity> = top
            .iter()
            .map(|report| InboxEntity::player(report.player_id, self.player_name(report.player_id)))
            .collect();
        let headline = format!(
            "Scouting digest: {} new A/B target{}",
            new_reports.len(),
            if new_reports.len() == 1 { "" } else { "s" }
        );
        let body = vec![
            format!("{a_count} A-grade and {b_count} B-grade reports since the last update."),
            format!("Top targets: {}.", summaries.join(" · ")),
        ];
        self.last_scouting_digest_on = Some(self.date);
        self.push_inbox(
            day_report,
            InboxKind::ScoutingReport,
            headline,
            body,
            entities,
        );
    }

    fn process_pending_transfer_negotiations(&mut self, report: &mut DayReport) -> bool {
        let due: Vec<TransferNegotiation> = self
            .transfer_negotiations
            .iter()
            .filter(|negotiation| {
                negotiation.status == TransferNegotiationStatus::Pending
                    && negotiation.decision_on <= self.date
            })
            .cloned()
            .collect();
        if due.is_empty() {
            return false;
        }
        let mut resolved = false;
        for negotiation in due {
            resolved = true;
            let Some(player) = self.world.player(negotiation.player_id).cloned() else {
                self.reject_negotiation(&negotiation, "The player no longer exists.", report);
                continue;
            };
            if negotiation.from_club_id.is_some() && player.club_id != negotiation.from_club_id {
                self.reject_negotiation(
                    &negotiation,
                    "The selling club no longer owns the player.",
                    report,
                );
                continue;
            }
            if negotiation.from_club_id.is_none() && player.club_id.is_some() {
                self.reject_negotiation(
                    &negotiation,
                    "The free agent has signed elsewhere.",
                    report,
                );
                continue;
            }

            match self.evaluate_transfer_request(&negotiation, &player) {
                TransferVerdict::Accept => {
                    if let Err(error) = self.check_user_signing_affordable(negotiation.terms) {
                        self.reject_negotiation(&negotiation, &error.to_string(), report);
                        continue;
                    }
                    if negotiation.pre_contract {
                        if let Err(error) = self.agree_pre_contract(&negotiation, report) {
                            self.reject_negotiation(&negotiation, &error.to_string(), report);
                            continue;
                        }
                        self.set_negotiation_status(
                            negotiation.id,
                            TransferNegotiationStatus::Accepted,
                            None,
                            "Pre-contract agreed. The player joins at season end.".to_string(),
                        );
                        continue;
                    }
                    let record_changes = match self.complete_transfer_with_terms(
                        negotiation.player_id,
                        self.user_club_id,
                        negotiation.terms.fee,
                        negotiation.terms.wage,
                        negotiation.terms.contract_years,
                        negotiation.terms.role,
                        negotiation.terms.release_clause,
                        negotiation.terms.sell_on_pct,
                    ) {
                        Ok((_, changes)) => changes,
                        Err(error) => {
                            self.reject_negotiation(&negotiation, &error.to_string(), report);
                            continue;
                        }
                    };
                    self.set_negotiation_status(
                        negotiation.id,
                        TransferNegotiationStatus::Accepted,
                        None,
                        "Bid accepted. The player has signed.".to_string(),
                    );
                    let mut body = vec![
                        format!(
                            "{} · {} per week · {} years · {}.",
                            money(negotiation.terms.fee),
                            money(i64::from(negotiation.terms.wage)),
                            negotiation.terms.contract_years,
                            negotiation.terms.role.label()
                        ),
                        "The player is available for the next match.".to_string(),
                    ];
                    if negotiation.terms.sell_on_pct > 0 {
                        body.push(format!(
                            "{}-percent sell-on clause included.",
                            negotiation.terms.sell_on_pct
                        ));
                    }
                    if let Some(clause) = negotiation.terms.release_clause {
                        body.push(format!("Release clause set at {}.", money(clause)));
                    }
                    self.push_inbox(
                        report,
                        InboxKind::TransferNews,
                        format!("Transfer agreed: {}", negotiation.player_name),
                        body,
                        vec![
                            InboxEntity::player(
                                negotiation.player_id,
                                negotiation.player_name.clone(),
                            ),
                            InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
                        ],
                    );
                    self.add_record_changes(&record_changes, report);
                }
                TransferVerdict::Counter(terms, message) => {
                    self.set_negotiation_status(
                        negotiation.id,
                        TransferNegotiationStatus::Countered,
                        Some(terms),
                        message.clone(),
                    );
                    let mut body = vec![
                        message,
                        format!(
                            "{} fee · {} per week · {} years.",
                            money(terms.fee),
                            money(i64::from(terms.wage)),
                            terms.contract_years
                        ),
                    ];
                    if terms.sell_on_pct > 0 {
                        body.push(format!(
                            "{}-percent sell-on clause requested.",
                            terms.sell_on_pct
                        ));
                    }
                    if let Some(clause) = terms.release_clause {
                        body.push(format!("Release clause requested: {}.", money(clause)));
                    }
                    self.push_inbox(
                        report,
                        InboxKind::TransferNews,
                        format!("Counter-offer: {}", negotiation.player_name),
                        body,
                        {
                            let mut entities = vec![
                                InboxEntity::player(
                                    negotiation.player_id,
                                    negotiation.player_name.clone(),
                                ),
                                InboxEntity::club(self.user_club_id, self.user_club().name.clone()),
                            ];
                            if let Some(club_id) = negotiation.from_club_id {
                                entities.push(InboxEntity::club(
                                    club_id,
                                    negotiation.from_club_name.clone(),
                                ));
                            }
                            entities
                        },
                    );
                }
                TransferVerdict::Reject(message) => {
                    self.reject_negotiation(&negotiation, &message, report);
                }
            }
        }
        resolved
    }

    fn reject_negotiation(
        &mut self,
        negotiation: &TransferNegotiation,
        message: &str,
        report: &mut DayReport,
    ) {
        self.set_negotiation_status(
            negotiation.id,
            TransferNegotiationStatus::Rejected,
            None,
            message.to_string(),
        );
        let mut entities = vec![InboxEntity::player(
            negotiation.player_id,
            negotiation.player_name.clone(),
        )];
        if let Some(club_id) = negotiation.from_club_id {
            entities.push(InboxEntity::club(
                club_id,
                negotiation.from_club_name.clone(),
            ));
        }
        self.push_inbox(
            report,
            InboxKind::TransferNews,
            format!("Bid rejected: {}", negotiation.player_name),
            vec![message.to_string()],
            entities,
        );
    }

    fn set_negotiation_status(
        &mut self,
        id: u64,
        status: TransferNegotiationStatus,
        counter_terms: Option<TransferTerms>,
        message: String,
    ) {
        if let Some(negotiation) = self
            .transfer_negotiations
            .iter_mut()
            .find(|negotiation| negotiation.id == id)
        {
            negotiation.status = status;
            negotiation.counter_terms = counter_terms;
            negotiation.message = message;
        }
    }

    fn should_demand_release_clause(&self, player: &Player) -> bool {
        let buyer = self.user_club();
        let buyer_tier = self
            .world
            .league(buyer.league_id)
            .map_or(2, |league| league.tier);
        let buyer_midtable_or_tier2 = buyer_tier >= 2 || buyer.reputation <= 12;
        if !buyer_midtable_or_tier2 {
            return false;
        }
        let high_potential = player.age <= 24
            && player.hidden.potential >= 135
            && player.hidden.potential > player.hidden.current_ability.saturating_add(10);
        let buyer_prestige = i32::from(buyer.reputation)
            + i32::from(
                self.world
                    .league(buyer.league_id)
                    .map_or(8, |league| league.reputation),
            );
        let seller_prestige = player
            .club_id
            .and_then(|club_id| self.world.club(club_id))
            .map_or(0, |seller| {
                i32::from(seller.reputation)
                    + i32::from(
                        self.world
                            .league(seller.league_id)
                            .map_or(8, |league| league.reputation),
                    )
            });
        high_potential || seller_prestige > buyer_prestige + 2
    }

    pub(crate) fn evaluate_transfer_request(
        &self,
        negotiation: &TransferNegotiation,
        player: &Player,
    ) -> TransferVerdict {
        let mut terms = negotiation.terms;
        let mut needs_counter = false;
        let mut reason = String::new();

        if !crate::charter::signing_nationality_allowed(self.user_club(), player.nation_id) {
            return TransferVerdict::Reject(format!(
                "{}'s Domestic Only charter restricts signings to {} players.",
                self.user_club().name,
                self.world
                    .nation(player.nation_id)
                    .map_or_else(|| "domestic".to_string(), |nation| nation.name.clone())
            ));
        }
        if negotiation.pre_contract {
            let Some(from_club_id) = negotiation.from_club_id else {
                return TransferVerdict::Reject("A pre-contract needs a current club.".to_string());
            };
            if player.club_id != Some(from_club_id) {
                return TransferVerdict::Reject(
                    "The player has already left his club.".to_string(),
                );
            }
            if player.squad_tier != SquadTier::Senior
                || !within_six_months(player.contract_expires, self.date)
            {
                return TransferVerdict::Reject(
                    "The player is not eligible for a pre-contract.".to_string(),
                );
            }
            if self.pending_transfer_for(player.id).is_some() {
                return TransferVerdict::Reject(
                    "The player has already agreed a pre-contract move.".to_string(),
                );
            }
        } else if let Some(from_club_id) = negotiation.from_club_id {
            let Some(seller) = self.world.club(from_club_id) else {
                return TransferVerdict::Reject("The selling club no longer exists.".to_string());
            };
            let release_triggered = player
                .release_clause
                .is_some_and(|clause| clause > 0 && terms.fee >= clause);
            if !release_triggered {
                let shape = SquadShape::from_world(&self.world, from_club_id);
                let group = player.position.group();
                let group_count = shape.count_for_group(group);
                let minimum = SquadShape::minimum_for_group(group);
                let listed = self.is_transfer_listed(player.id);
                let fire_sale_discount = self.transfer_listing_discount(player.id);
                let deadline_discount = self.deadline_bargain_discount(player.id);
                let top_three = self
                    .world
                    .senior_players_of_club(from_club_id)
                    .map(|candidate| candidate.hidden.current_ability)
                    .filter(|ability| *ability >= player.hidden.current_ability)
                    .count()
                    <= 3;
                let academy_u23_sale = seller.charter
                    == Some(crate::charter::ClubCharter::AcademyFactory)
                    && player.age <= 23;
                let willing = listed
                    || (shape.size >= 19
                        && group_count > minimum
                        && (!top_three
                            || player.hidden.current_ability < shape.average_ability as u8))
                    || (academy_u23_sale && shape.size >= 17 && group_count > minimum);
                if !willing || group_count <= minimum && shape.size <= 17 {
                    return TransferVerdict::Reject(format!(
                        "{} have no interest in selling {}.",
                        seller.name, player.name
                    ));
                }
                let value = player_value(player).max(1) as f64;
                let sell_on_pct = if SELL_ON_OPTIONS.contains(&terms.sell_on_pct) {
                    terms.sell_on_pct
                } else {
                    0
                };
                let credit = sell_on_fee_credit(terms.fee, sell_on_pct);
                let ratio = (terms.fee.saturating_add(credit)) as f64 / value;
                let mut threshold = if let Some(discount) = fire_sale_discount {
                    f64::from(discount) / 100.0
                } else if listed {
                    0.82
                } else if top_three {
                    1.18
                } else {
                    0.96
                };
                if academy_u23_sale && fire_sale_discount.is_none() {
                    threshold = threshold.max(crate::charter::ACADEMY_FACTORY_SALE_THRESHOLD);
                }
                if let Some(discount) = deadline_discount {
                    threshold *= 1.0 - f64::from(discount) / 100.0;
                }
                let wanted_sell_on = if player.age <= 21
                    && player.hidden.potential > player.hidden.current_ability.saturating_add(8)
                {
                    15
                } else if player.age <= 23
                    && player.hidden.potential >= player.hidden.current_ability.saturating_add(12)
                {
                    10
                } else {
                    0
                };
                if ratio < threshold * 0.70 {
                    return TransferVerdict::Reject(format!(
                        "{} dismissed the bid as far below their valuation.",
                        seller.name
                    ));
                }
                if ratio < threshold {
                    let target_total = value * (threshold + 0.05);
                    let credit_on_target = target_total * f64::from(sell_on_pct) / 100.0 * 0.35;
                    let fee = round_fee((target_total - credit_on_target).max(target_total * 0.70));
                    terms.fee = fee.max(terms.fee.saturating_add(100_000));
                    needs_counter = true;
                    reason = format!(
                        "{} want {} for {}.",
                        seller.name,
                        money(terms.fee),
                        player.name
                    );
                }
                if wanted_sell_on > terms.sell_on_pct {
                    terms.sell_on_pct = wanted_sell_on;
                    needs_counter = true;
                    if reason.is_empty() {
                        reason = format!(
                            "{} want a {}% sell-on clause for {}.",
                            seller.name, wanted_sell_on, player.name
                        );
                    } else {
                        reason =
                            format!("{reason} They also want a {wanted_sell_on}% sell-on clause.");
                    }
                }
            }
        }

        // Shared transfer-interest model: Keen/Open targets from Player Search
        // always reach personal terms. Only a non-financial hard block (for
        // example a prime starter unwilling to drop a tier) rejects outright;
        // financial feasibility is still enforced against the actual bid/wage.
        let interest = self.transfer_interest(self.user_club_id, player.id);
        if interest.tier == TransferInterest::Uninterested
            && !interest.reason.contains("Wage")
            && !interest.reason.contains("Fee")
            && !interest.reason.contains("budget")
        {
            return TransferVerdict::Reject(format!(
                "{} is not interested in joining {}: {}",
                player.name,
                self.user_club().name,
                interest.reason
            ));
        }

        let base_demand = contract_demand(player, self.user_club(), terms.role);
        let identity = self.club_identity(self.user_club_id);
        let baseline = self.identity_fit_baseline();
        let strong_fit = evaluate_identity_fit_with_baseline(player, &identity, &baseline).tier
            == IdentityFitTier::StrongFit;
        let demand = if strong_fit && self.identity_perk_active(self.user_club_id) {
            base_demand.saturating_mul(94) / 100
        } else {
            base_demand
        };
        if terms.role == SquadRole::Prospect
            && player.age > 22
            && player.hidden.current_ability > 110
        {
            terms.role = SquadRole::FirstTeam;
            needs_counter = true;
            reason = "The player wants a first-team role, not a prospect slot.".to_string();
        }
        if terms.wage < demand.saturating_mul(68) / 100 {
            return TransferVerdict::Reject(format!(
                "{} rejected the personal terms; he expects around {} per week.",
                player.name,
                money(i64::from(demand))
            ));
        }
        if terms.wage < demand {
            terms.wage = demand;
            needs_counter = true;
            reason = format!(
                "{} wants {} per week for the {} role.",
                player.name,
                money(i64::from(demand)),
                terms.role.label().to_lowercase()
            );
        }

        if self.should_demand_release_clause(player) {
            let required = required_release_clause(player);
            let offered_ok = terms
                .release_clause
                .is_some_and(|clause| clause >= required);
            if !offered_ok {
                terms.release_clause = Some(required);
                needs_counter = true;
                reason = format!(
                    "{} insists on a {} release clause.",
                    player.name,
                    money(required)
                );
            }
        }

        if needs_counter {
            TransferVerdict::Counter(terms, reason)
        } else {
            TransferVerdict::Accept
        }
    }

    pub(crate) fn record_transfer_club_records(
        &mut self,
        record: &TransferRecord,
    ) -> Vec<ClubRecordChange> {
        if record.fee <= 0 {
            return Vec::new();
        }
        let season = Season::new(record.season_start_year).label();
        let mut changes = Vec::new();
        if let Some(change) = self
            .club_records
            .entry(record.to_club_id)
            .or_default()
            .record_transfer_paid(
                record.to_club_id,
                record.player_id,
                &record.player_name,
                record.fee,
                &season,
                record.from_club_id,
                &record.from_club_name,
            )
        {
            changes.push(change);
        }
        if let Some(from_club_id) = record.from_club_id {
            if let Some(change) = self
                .club_records
                .entry(from_club_id)
                .or_default()
                .record_transfer_received(
                    from_club_id,
                    record.player_id,
                    &record.player_name,
                    record.fee,
                    &season,
                    Some(record.to_club_id),
                    &record.to_club_name,
                )
            {
                changes.push(change);
            }
        }
        changes
    }

    fn complete_transfer(
        &mut self,
        player_id: PlayerId,
        to_club_id: ClubId,
        fee: i64,
        wage: u32,
        contract_years: u8,
        role: SquadRole,
    ) -> Result<(TransferRecord, Vec<ClubRecordChange>), CareerError> {
        self.complete_transfer_with_terms(
            player_id,
            to_club_id,
            fee,
            wage,
            contract_years,
            role,
            None,
            0,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn complete_transfer_with_terms(
        &mut self,
        player_id: PlayerId,
        to_club_id: ClubId,
        fee: i64,
        wage: u32,
        contract_years: u8,
        role: SquadRole,
        release_clause: Option<i64>,
        sell_on_pct: u8,
    ) -> Result<(TransferRecord, Vec<ClubRecordChange>), CareerError> {
        if !(1..=5).contains(&contract_years) {
            return Err(CareerError::InvalidState(
                "a contract must be between one and five years".to_string(),
            ));
        }
        if self.active_loan(player_id).is_some() {
            return Err(CareerError::InvalidState(
                "a player who is on loan cannot be transferred permanently".to_string(),
            ));
        }
        let index = self
            .world
            .players
            .iter()
            .position(|player| player.id == player_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("player {player_id} does not exist"))
            })?;
        let player = &self.world.players[index];
        let from_club_id = player.club_id;
        if from_club_id == Some(to_club_id) {
            return Err(CareerError::InvalidState(
                "a player cannot transfer to his own club".to_string(),
            ));
        }
        let to_club = self
            .world
            .club(to_club_id)
            .ok_or(CareerError::UnknownClub {
                club_id: to_club_id,
            })?;
        if self.world.senior_players_of_club(to_club_id).count() >= 30 {
            return Err(CareerError::InvalidState(format!(
                "{} already has a full squad",
                to_club.name
            )));
        }
        let from_club = from_club_id.and_then(|club_id| self.world.club(club_id));
        let from_club_name =
            from_club.map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
        let from_tier = from_club
            .and_then(|club| self.world.league(club.league_id))
            .map(|league| league.tier);
        let to_tier = self
            .world
            .league(to_club.league_id)
            .map_or(0, |league| league.tier);
        let was_listed = self.is_transfer_listed(player_id);
        let value = player_value(player);
        let old_sell_on = player.sell_on_clause.clone();
        let kind = if from_club_id.is_none() || fee <= 0 {
            TransferKind::Free
        } else {
            TransferKind::Paid
        };
        let record = TransferRecord {
            player_id,
            player_name: player.name.clone(),
            age: player.age,
            position: player.position,
            current_ability: player.hidden.current_ability,
            season_start_year: self.season_start_year,
            date: self.date,
            from_club_id,
            from_club_name: from_club_name.clone(),
            from_tier,
            to_club_id,
            to_club_name: to_club.name.clone(),
            to_tier,
            fee,
            value,
            kind,
            was_listed,
        };

        let squad_number = (1..=99u8).find(|number| {
            !self.world.players.iter().any(|candidate| {
                candidate.club_id == Some(to_club_id) && candidate.squad_number == Some(*number)
            })
        });
        let expiry_year = self
            .season_start_year
            .saturating_add(u16::from(contract_years));
        let contract_expires = GameDate::new(expiry_year.max(1), 6, 30)
            .map_err(|error| CareerError::InvalidState(error.to_string()))?;

        let new_sell_on = from_club_id.and_then(|seller_id| {
            (sell_on_pct > 0 && SELL_ON_OPTIONS.contains(&sell_on_pct)).then_some(
                crate::SellOnClause {
                    beneficiary_club_id: seller_id,
                    percentage: sell_on_pct,
                },
            )
        });
        {
            let player = &mut self.world.players[index];
            player.club_id = Some(to_club_id);
            player.squad_number = squad_number;
            player.wage = wage.max(1);
            player.contract_expires = contract_expires;
            player.release_clause = release_clause.filter(|clause| *clause > 0);
            player.sell_on_clause = new_sell_on;
            player.reject_all_offers = false;
            let morale_floor = match role {
                SquadRole::KeyPlayer => 15,
                SquadRole::FirstTeam => 13,
                SquadRole::Rotation => 11,
                SquadRole::Backup => 10,
                SquadRole::Prospect => 9,
            };
            player.morale = player.morale.max(morale_floor);
            player.form = player.form.max(9);
        }

        let mut seller_net = fee;
        let mut sell_on_payout = 0i64;
        if fee > 0 {
            if let Some(from_club_id) = from_club_id {
                if let Some(clause) = &old_sell_on {
                    if clause.beneficiary_club_id != from_club_id && clause.percentage > 0 {
                        let payout = ((fee as i128) * i128::from(clause.percentage) / 100)
                            .clamp(0, i128::from(fee)) as i64;
                        sell_on_payout = payout;
                        seller_net = fee.saturating_sub(payout);
                        if self.world.club(clause.beneficiary_club_id).is_some() && payout > 0 {
                            if let Some(club) = self
                                .world
                                .clubs
                                .iter_mut()
                                .find(|club| club.id == clause.beneficiary_club_id)
                            {
                                club.balance = club.balance.saturating_add(payout);
                            }
                            let ledger = self.ledger_entry(clause.beneficiary_club_id);
                            ledger.transfer_income = ledger.transfer_income.saturating_add(payout);
                            if clause.beneficiary_club_id == self.user_club_id {
                                let beneficiary_name = self.club_name(clause.beneficiary_club_id);
                                let to_name = self.club_name(to_club_id);
                                self.push_inbox_direct(
                                    InboxKind::TransferNews,
                                    format!("Sell-on windfall: {}", record.player_name),
                                    vec![
                                        format!(
                                            "{} have sold {} to {} for {}.",
                                            from_club_name,
                                            record.player_name,
                                            to_name,
                                            money(fee)
                                        ),
                                        format!(
                                            "Your {}% sell-on clause adds {} to the balance.",
                                            clause.percentage,
                                            money(payout)
                                        ),
                                    ],
                                    vec![
                                        InboxEntity::player(player_id, record.player_name.clone()),
                                        InboxEntity::club(
                                            clause.beneficiary_club_id,
                                            beneficiary_name,
                                        ),
                                        InboxEntity::club(to_club_id, to_name),
                                    ],
                                );
                            }
                        }
                    }
                }
            }
        }
        if fee > 0 {
            if let Some(club) = self
                .world
                .clubs
                .iter_mut()
                .find(|club| club.id == to_club_id)
            {
                club.balance = club.balance.saturating_sub(fee);
            }
            let ledger = self.ledger_entry(to_club_id);
            ledger.transfer_spend = ledger.transfer_spend.saturating_add(fee);
            if let Some(from_club_id) = from_club_id {
                if let Some(club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|club| club.id == from_club_id)
                {
                    club.balance = club.balance.saturating_add(seller_net);
                }
                let ledger = self.ledger_entry(from_club_id);
                ledger.transfer_income = ledger.transfer_income.saturating_add(seller_net);
            }
        } else {
            if let Some(club) = self
                .world
                .clubs
                .iter_mut()
                .find(|club| club.id == to_club_id)
            {
                club.balance = club.balance.saturating_sub(fee);
            }
            if let Some(from_club_id) = from_club_id {
                if let Some(club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|club| club.id == from_club_id)
                {
                    club.balance = club.balance.saturating_add(fee);
                }
            }
        }
        let _ = sell_on_payout;
        self.transfer_list.remove(&player_id);
        self.loan_list.remove(&player_id);
        self.transfer_offers
            .retain(|offer| offer.player_id != player_id);
        self.loan_offers
            .retain(|offer| offer.player_id != player_id);
        self.pending_transfers
            .retain(|pending| pending.player_id != player_id);
        if was_listed {
            self.season_listed_moved.insert(player_id);
        }
        if from_club_id == Some(self.user_club_id) && self.user_lineup.contains(&player_id) {
            self.user_lineup.clear();
        }
        self.transfer_history.push(record.clone());
        self.refresh_chapter_transfer_profit();
        self.record_player_transfer_stint(player_id, to_club_id, fee);
        if let Some(from_club_id) = from_club_id {
            self.record_former_player_departure(
                from_club_id,
                player_id,
                &record.player_name,
                record.position,
                fee,
            );
        }
        self.reconcile_iconic_numbers();
        ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
        let changes = self.record_transfer_club_records(&record);
        Ok((record, changes))
    }

    // ----- Transfer deadline day ------------------------------------------

    fn maybe_begin_transfer_deadline(&mut self, report: &mut DayReport) -> bool {
        if !transfer_deadline_day(self.date) {
            return false;
        }
        if self
            .deadline_day
            .as_ref()
            .is_some_and(|state| state.date == self.date)
        {
            return false;
        }
        self.deadline_day = Some(DeadlineDayState::new(self.date));
        self.run_deadline_beat_activity(0, report);
        if let Some(state) = self.deadline_day.as_mut() {
            state.feed.push(DeadlineFeedEntry {
                beat: 0,
                kind: DeadlineFeedKind::Transfer,
                headline: "Transfer deadline day is open".to_string(),
                detail: format!(
                    "The window shuts at 23:00. {} is on the clock.",
                    deadline_time_label(0)
                ),
                player_id: None,
                player_name: None,
                from_club_id: None,
                from_club_name: None,
                to_club_id: None,
                to_club_name: None,
                fee: 0,
                value: None,
                discount_percent: None,
            });
        }
        true
    }

    fn run_deadline_beat_activity(&mut self, beat: u8, report: &mut DayReport) {
        if beat >= DEADLINE_BEATS {
            return;
        }
        self.deadline_reveal_headline_deals(beat);
        self.deadline_surface_bargains(beat);
        self.deadline_panic_bids(beat, report);
    }

    fn deadline_reveal_headline_deals(&mut self, beat: u8) {
        let date = self.date;
        let user_league = self.user_league_id();
        let revealed: BTreeSet<PlayerId> = self
            .deadline_day
            .as_ref()
            .map(|state| state.revealed_transfers.clone())
            .unwrap_or_default();
        let in_division = |record: &&TransferRecord| {
            let to_league = self
                .world
                .club(record.to_club_id)
                .map(|club| club.league_id);
            let from_league = record
                .from_club_id
                .and_then(|club_id| self.world.club(club_id))
                .map(|club| club.league_id);
            to_league == Some(user_league) || from_league == Some(user_league)
        };
        let mut today: Vec<TransferRecord> = self
            .transfer_history
            .iter()
            .filter(|record| record.date == date && !revealed.contains(&record.player_id))
            .filter(in_division)
            .cloned()
            .collect();
        today.sort_by(|first, second| {
            second
                .fee
                .cmp(&first.fee)
                .then_with(|| first.player_id.cmp(&second.player_id))
        });
        let mut selected: Vec<TransferRecord> = today.into_iter().take(2).collect();
        if selected.is_empty() {
            let mut recent: Vec<TransferRecord> = self
                .transfer_history
                .iter()
                .filter(|record| {
                    record.date <= date
                        && record.date.add_days(3) >= date
                        && !revealed.contains(&record.player_id)
                })
                .filter(in_division)
                .cloned()
                .collect();
            recent.sort_by(|first, second| {
                second
                    .date
                    .cmp(&first.date)
                    .then_with(|| second.fee.cmp(&first.fee))
                    .then_with(|| first.player_id.cmp(&second.player_id))
            });
            if let Some(record) = recent.into_iter().next() {
                selected.push(record);
            }
        }
        let mut entries = Vec::new();
        let mut ids = Vec::new();
        for record in selected {
            let detail = if record.fee > 0 {
                format!(
                    "{} · {}y · {} fee · {} value",
                    record.position.code(),
                    record.age,
                    money(record.fee),
                    money(record.value)
                )
            } else {
                format!(
                    "{} · {}y · free transfer · {} value",
                    record.position.code(),
                    record.age,
                    money(record.value)
                )
            };
            entries.push(DeadlineFeedEntry {
                beat,
                kind: DeadlineFeedKind::Transfer,
                headline: format!(
                    "Done deal: {} joins {} from {}",
                    record.player_name, record.to_club_name, record.from_club_name
                ),
                detail,
                player_id: Some(record.player_id),
                player_name: Some(record.player_name.clone()),
                from_club_id: record.from_club_id,
                from_club_name: Some(record.from_club_name.clone()),
                to_club_id: Some(record.to_club_id),
                to_club_name: Some(record.to_club_name.clone()),
                fee: record.fee,
                value: Some(record.value),
                discount_percent: None,
            });
            ids.push(record.player_id);
        }
        if let Some(state) = self.deadline_day.as_mut() {
            state.feed.extend(entries);
            for id in ids {
                state.revealed_transfers.insert(id);
            }
        }
    }

    fn deadline_surface_bargains(&mut self, beat: u8) {
        let date = self.date;
        let user_league = self.user_league_id();
        let revealed: BTreeSet<PlayerId> = self
            .deadline_day
            .as_ref()
            .map(|state| state.bargains.keys().copied().collect())
            .unwrap_or_default();
        let seed = self.seed
            ^ u64::from(date.year()).rotate_left(17)
            ^ (u64::from(date.month()) << 40)
            ^ (u64::from(date.day()) << 48);
        let mut candidates: Vec<(u8, PlayerId, ClubId, String, String, u8)> = Vec::new();
        for player_id in &self.transfer_list {
            if revealed.contains(player_id) {
                continue;
            }
            let Some(player) = self.world.player(*player_id) else {
                continue;
            };
            let Some(club_id) = player.club_id else {
                continue;
            };
            if club_id == self.user_club_id {
                continue;
            }
            let Some(club) = self.world.club(club_id) else {
                continue;
            };
            let division_rank = if club.league_id == user_league { 0 } else { 1 };
            candidates.push((
                division_rank,
                player.id,
                club_id,
                player.name.clone(),
                club.name.clone(),
                player.age,
            ));
        }
        candidates
            .sort_by(|first, second| first.0.cmp(&second.0).then_with(|| first.1.cmp(&second.1)));
        let mut entries = Vec::new();
        let mut new_bargains = Vec::new();
        for (_, player_id, _, _, _, _) in candidates.into_iter().take(2) {
            let Some(player) = self.world.player(player_id).cloned() else {
                continue;
            };
            let value = player_value(&player);
            let hash = deadline_mix(seed, beat, u64::from(player_id));
            let discount = 15 + (hash % 16) as u8;
            let asking = round_fee((value as f64) * (1.0 - f64::from(discount) / 100.0)).max(5_000);
            let club_id = player.club_id;
            let club_name = club_id
                .and_then(|club_id| self.world.club(club_id))
                .map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
            entries.push(DeadlineFeedEntry {
                beat,
                kind: DeadlineFeedKind::Bargain,
                headline: format!(
                    "Late bargain: {} available at {}% off",
                    player.name, discount
                ),
                detail: format!(
                    "{} · {}y · {} asking price vs {} value",
                    player.position.code(),
                    player.age,
                    money(asking),
                    money(value)
                ),
                player_id: Some(player_id),
                player_name: Some(player.name.clone()),
                from_club_id: club_id,
                from_club_name: Some(club_name),
                to_club_id: None,
                to_club_name: None,
                fee: asking,
                value: Some(value),
                discount_percent: Some(discount),
            });
            new_bargains.push((player_id, discount));
        }
        if let Some(state) = self.deadline_day.as_mut() {
            state.feed.extend(entries);
            for (player_id, discount) in new_bargains {
                state.bargains.insert(player_id, discount);
            }
        }
    }

    fn deadline_panic_bids(&mut self, beat: u8, report: &mut DayReport) {
        let date = self.date;
        let mut gaps: Vec<(ClubId, PositionGroup)> = Vec::new();
        for club in &self.world.clubs {
            if club.id == self.user_club_id {
                continue;
            }
            let shape = SquadShape::from_world(&self.world, club.id);
            for group in [
                PositionGroup::Goalkeeper,
                PositionGroup::Defence,
                PositionGroup::Midfield,
                PositionGroup::Attack,
            ] {
                if shape.count_for_group(group) < SquadShape::minimum_for_group(group) {
                    gaps.push((club.id, group));
                }
            }
        }
        if gaps.is_empty() {
            return;
        }
        let seed = self.seed
            ^ u64::from(date.year()).rotate_left(17)
            ^ (u64::from(date.month()) << 40)
            ^ (u64::from(date.day()) << 48);
        let start = (deadline_mix(seed, beat, 1) as usize) % gaps.len();
        for offset in 0..gaps.len().min(8) {
            let (club_id, group) = gaps[(start + offset) % gaps.len()];
            let Some(club) = self.world.club(club_id).cloned() else {
                continue;
            };
            let shape = SquadShape::from_world(&self.world, club_id);
            if shape.size >= 28 || club.balance <= 0 {
                continue;
            }
            let mut players: Vec<PlayerId> =
                self.world
                    .senior_players_of_club(self.user_club_id)
                    .filter(|player| player.position.group() == group)
                    .filter(|player| !player.reject_all_offers)
                    .filter(|player| !self.injuries.contains_key(&player.id))
                    .filter(|player| {
                        !self.transfer_offers.iter().any(|offer| {
                            offer.player_id == player.id && offer.is_active_on(self.date)
                        })
                    })
                    .map(|player| player.id)
                    .collect();
            if players.is_empty() {
                continue;
            }
            players.sort_unstable();
            let hash = deadline_mix(seed, beat, u64::from(club_id) << 16 | offset as u64);
            let player_id = players[(hash as usize) % players.len()];
            let Some(player) = self.world.player(player_id).cloned() else {
                continue;
            };
            let value = player_value(&player);
            let factor = 1.05 + f64::from((hash % 12) as u32) / 100.0;
            let fee = round_fee(value as f64 * factor).max(5_000);
            if club.balance <= fee {
                continue;
            }
            if !self.create_incoming_offer(club_id, player_id, fee, report) {
                continue;
            }
            let user_club_name = self.user_club().name.clone();
            if let Some(state) = self.deadline_day.as_mut() {
                state.feed.push(DeadlineFeedEntry {
                    beat,
                    kind: DeadlineFeedKind::PanicBid,
                    headline: format!("Late bid: {} move for {}", club.name, player.name),
                    detail: format!(
                        "{} bid {} ({:.2}x value) to fill their {} gap.",
                        club.name,
                        money(fee),
                        factor,
                        group_label(group)
                    ),
                    player_id: Some(player_id),
                    player_name: Some(player.name.clone()),
                    from_club_id: Some(club_id),
                    from_club_name: Some(club.name.clone()),
                    to_club_id: Some(self.user_club_id),
                    to_club_name: Some(user_club_name),
                    fee,
                    value: Some(value),
                    discount_percent: None,
                });
            }
            break;
        }
    }

    fn push_deadline_closed_feed(&mut self) {
        if let Some(state) = self.deadline_day.as_mut() {
            state.feed.push(DeadlineFeedEntry {
                beat: DEADLINE_CLOSED_BEAT,
                kind: DeadlineFeedKind::WindowClosed,
                headline: "23:00 — Transfer window closed".to_string(),
                detail: "The window has shut until the next transfer period.".to_string(),
                player_id: None,
                player_name: None,
                from_club_id: None,
                from_club_name: None,
                to_club_id: None,
                to_club_name: None,
                fee: 0,
                value: None,
                discount_percent: None,
            });
        }
    }

    fn advance_deadline_beat_internal(
        &mut self,
        report: &mut DayReport,
    ) -> Result<bool, CareerError> {
        let Some(state) = self.deadline_day.as_ref() else {
            return Err(CareerError::InvalidState(
                "no transfer deadline day is active".to_string(),
            ));
        };
        if state.date != self.date {
            return Err(CareerError::InvalidState(
                "the active deadline day is not today".to_string(),
            ));
        }
        if state.is_closed() {
            return Ok(true);
        }
        let next = state.beat.saturating_add(1).min(DEADLINE_CLOSED_BEAT);
        if let Some(state) = self.deadline_day.as_mut() {
            state.beat = next;
        }
        if next < DEADLINE_CLOSED_BEAT {
            self.run_deadline_beat_activity(next, report);
        }
        self.process_pending_transfer_negotiations(report);
        self.evaluate_wishlist_briefs();
        if next == DEADLINE_CLOSED_BEAT {
            self.push_deadline_closed_feed();
        }
        Ok(next >= DEADLINE_CLOSED_BEAT)
    }

    /// Move deadline day to the next countdown beat. Returns the updated state.
    pub fn advance_deadline_beat(&mut self) -> Result<DeadlineDayState, CareerError> {
        let mut report = DayReport::new(self.date, self.date);
        self.advance_deadline_beat_internal(&mut report)?;
        Ok(self
            .deadline_day
            .clone()
            .unwrap_or_else(|| DeadlineDayState::new(self.date)))
    }

    /// Skip the remaining deadline beats and close the window immediately.
    pub fn skip_transfer_deadline(&mut self) -> Result<DeadlineDayState, CareerError> {
        let mut report = DayReport::new(self.date, self.date);
        while self
            .deadline_day
            .as_ref()
            .is_some_and(|state| !state.is_closed())
        {
            if self.advance_deadline_beat_internal(&mut report)? {
                break;
            }
        }
        if self.deadline_day.is_none() {
            return Err(CareerError::InvalidState(
                "no transfer deadline day is active".to_string(),
            ));
        }
        Ok(self.deadline_day.clone().expect("deadline state exists"))
    }

    fn resolve_deadline_remaining(&mut self, report: &mut DayReport) {
        while self
            .deadline_day
            .as_ref()
            .is_some_and(|state| !state.is_closed())
        {
            let Ok(closed) = self.advance_deadline_beat_internal(report) else {
                break;
            };
            if closed {
                break;
            }
        }
    }

    /// Daily AI activity: list surplus, identify gaps, and sign targets within
    /// budget and reputation. Transfers are instant between AI clubs; a user
    /// player generates a formal bid the manager must answer.
    fn run_ai_transfer_market(&mut self, report: &mut DayReport) {
        if !in_transfer_window(self.date) {
            return;
        }
        let mut clubs: Vec<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        let mut recently_moved: HashSet<PlayerId> = self
            .transfer_history
            .iter()
            .filter(|record| record.date.add_days(366) >= self.date)
            .map(|record| record.player_id)
            .collect();
        let count = self.rng.range_usize(58, 78);
        for _ in 0..count {
            if clubs.is_empty() {
                break;
            }
            let index = self.rng.range_usize(0, clubs.len() - 1);
            let club_id = clubs.swap_remove(index);
            if club_id == self.user_club_id {
                continue;
            }
            if self.rng.chance(24) {
                self.ai_list_surplus(club_id);
            }
            if self.rng.chance(64) {
                if let Some(player_id) = self.ai_try_signing(club_id, report, &recently_moved) {
                    recently_moved.insert(player_id);
                }
            }
        }
        self.run_ai_loan_market(report);
    }

    fn ai_list_surplus(&mut self, club_id: ClubId) {
        let shape = SquadShape::from_world(&self.world, club_id);
        if shape.size <= 18 {
            return;
        }
        // Two open listings keep the market liquid without turning the list
        // into a club-wide fire sale.
        let already_listed = self
            .world
            .senior_players_of_club(club_id)
            .filter(|player| self.transfer_list.contains(&player.id))
            .count();
        if already_listed >= 3 {
            return;
        }
        let mut candidates: Vec<&Player> = self.world.senior_players_of_club(club_id).collect();
        candidates.sort_by_key(|player| {
            (
                release_bucket(player),
                player.hidden.current_ability,
                player.hidden.potential,
                std::cmp::Reverse(player.age),
            )
        });
        let counts = [
            shape.goalkeepers,
            shape.defenders,
            shape.midfielders,
            shape.forwards,
        ];
        for player in candidates {
            if self.transfer_list.contains(&player.id)
                || self.active_loan(player.id).is_some()
                || self.pending_transfer_for(player.id).is_some()
            {
                continue;
            }
            let group_index = match player.position.group() {
                crate::PositionGroup::Goalkeeper => 0,
                crate::PositionGroup::Defence => 1,
                crate::PositionGroup::Midfield => 2,
                crate::PositionGroup::Attack => 3,
            };
            let minimum = match group_index {
                0 => 2,
                1 => 6,
                2 => 6,
                _ => 3,
            };
            let group_count = counts[group_index];
            let group_surplus = group_count > minimum;
            let squad_surplus = shape.size > 22;
            let veteran = player.age >= 32;
            let potential_project =
                player.age <= 22 && player.hidden.potential > player.hidden.current_ability + 18;
            if group_count <= minimum
                || potential_project
                || (!group_surplus && !squad_surplus && !veteran)
            {
                continue;
            }
            // Never list a player who is one of the club's three best.
            let better = self
                .world
                .senior_players_of_club(club_id)
                .filter(|candidate| {
                    candidate.hidden.current_ability > player.hidden.current_ability
                })
                .count();
            if better < 3 && !squad_surplus {
                continue;
            }
            self.transfer_list.insert(player.id);
            self.season_transfer_listed.insert(player.id);
            break;
        }
    }

    fn ai_try_signing(
        &mut self,
        club_id: ClubId,
        report: &mut DayReport,
        recently_moved: &HashSet<PlayerId>,
    ) -> Option<PlayerId> {
        let club = self.world.club(club_id).cloned()?;
        let shape = SquadShape::from_world(&self.world, club_id);
        // At the 24-man working size a club may still upgrade by selling a
        // surplus body, but it must not inhale the free-agent pool indefinitely.
        if shape.size >= 28 {
            return None;
        }
        let at_capacity = shape.size >= 24;
        let buyer_tier = self
            .world
            .league(club.league_id)
            .map_or(2, |league| league.tier);
        let mut needs: Vec<(crate::PositionGroup, u32)> = Vec::new();
        for group in [
            crate::PositionGroup::Goalkeeper,
            crate::PositionGroup::Defence,
            crate::PositionGroup::Midfield,
            crate::PositionGroup::Attack,
        ] {
            let need =
                SquadShape::minimum_for_group(group).saturating_sub(shape.count_for_group(group));
            if need > 0 {
                needs.push((group, need + 2));
            }
        }
        let groups = [
            crate::PositionGroup::Goalkeeper,
            crate::PositionGroup::Defence,
            crate::PositionGroup::Midfield,
            crate::PositionGroup::Attack,
        ];
        if needs.is_empty() {
            // No emergency gap: still look for an upgrade now and then. Rich
            // Tier 1 clubs cast a wider net so elite talent keeps moving.
            if !self.rng.chance(80) {
                return None;
            }
            for group in groups {
                needs.push((group, 1));
            }
        }
        let wanted: Vec<crate::PositionGroup> = needs.into_iter().map(|(group, _)| group).collect();
        // Keep a wage cushion and stop poor clubs from spending money they need
        // for payroll. Free agents (fee 0) remain available when budget is zero.
        let wage_reserve = i64::from(shape.wage_bill) * 13;
        let available_cash = club.balance.saturating_sub(wage_reserve).max(0);
        let budget = (((club.balance.max(0) as f64 * 0.45)
            * self.ai_transfer_budget_multiplier(&club)) as i64)
            .min(available_cash);
        // Clubs in debt stop signing. Allowing free-agent churn while negative
        // turns a short cash dip into a wage spiral.
        if club.balance <= 0 {
            return None;
        }
        // AI clubs allow a small wage-budget overrun (board-backed flexibility)
        // so a full budget does not freeze the market for a whole season.
        let wage_room = (club.wage_budget * 115 / 100).saturating_sub(shape.wage_bill);
        if wage_room == 0 {
            return None;
        }
        let shapes: HashMap<ClubId, SquadShape> = self
            .world
            .clubs
            .iter()
            .map(|candidate| {
                (
                    candidate.id,
                    SquadShape::from_world(&self.world, candidate.id),
                )
            })
            .collect();
        let tiers: HashMap<ClubId, u8> = self
            .world
            .clubs
            .iter()
            .map(|candidate| {
                (
                    candidate.id,
                    self.world
                        .league(candidate.league_id)
                        .map_or(2, |league| league.tier),
                )
            })
            .collect();
        let ceiling = crate::market::ability_ceiling(&club);
        let floor = crate::market::ability_floor(&club);
        let identity = club.identity.clone();
        let mut best: Option<AiTarget> = None;
        let mut best_score = i32::MIN;
        let mut best_fit_rank = 0u8;
        for player in &self.world.players {
            if player.club_id == Some(club_id)
                || recently_moved.contains(&player.id)
                || self.loans.iter().any(|loan| loan.player_id == player.id)
                || self
                    .pending_transfers
                    .iter()
                    .any(|pending| pending.player_id == player.id)
            {
                continue;
            }
            let group = player.position.group();
            if !wanted.contains(&group) {
                continue;
            }
            if !crate::charter::signing_nationality_allowed(&club, player.nation_id) {
                continue;
            }
            if shape.count_for_group(group) >= SquadShape::maximum_for_group(group) {
                continue;
            }
            if at_capacity
                && player.club_id.is_none()
                && u16::from(player.hidden.current_ability)
                    < shape.average_ability.saturating_add(18)
            {
                continue;
            }
            if player.hidden.current_ability > ceiling && player.hidden.potential <= ceiling {
                continue;
            }
            let value = player_value(player);
            let listed = self.is_transfer_listed(player.id);
            let fire_sale_discount = self.transfer_listing_discount(player.id);
            let target_club_id = player.club_id;
            let seller_tier = target_club_id.and_then(|seller_id| tiers.get(&seller_id).copied());
            // A cash-strapped lower-tier club should not buy a declining star
            // from the division above. Upward moves for prime talent are the
            // interesting ones.
            if buyer_tier > 1
                && seller_tier.is_some_and(|seller_tier| seller_tier < buyer_tier)
                && player.age >= 29
            {
                continue;
            }
            let mut trigger_release_clause = false;
            let fee = match target_club_id {
                None => 0,
                Some(seller_id) => {
                    if seller_id == self.user_club_id {
                        let clause = player.release_clause.filter(|clause| *clause > 0);
                        let clause_affordable = clause.is_some_and(|clause| {
                            clause <= available_cash.max(budget) && clause <= club.balance
                        });
                        let wants_clause = clause_affordable
                            && ((player.id.wrapping_mul(17)
                                + u32::from(self.date.day())
                                + u32::from(self.date.month()) * 7)
                                % 100)
                                < 35;
                        if wants_clause {
                            trigger_release_clause = true;
                            clause.unwrap_or(0)
                        } else {
                            // The user decides on incoming bids, never the AI.
                            if value > budget.saturating_mul(2) {
                                continue;
                            }
                            let factor = 0.90
                                + f64::from(
                                    (player.id.wrapping_mul(37) + u32::from(self.date.day())) % 29,
                                ) / 100.0;
                            let fee = round_fee(value as f64 * factor);
                            if fee > budget {
                                continue;
                            }
                            if clause.is_some_and(|clause| clause > 0 && fee >= clause) {
                                trigger_release_clause = true;
                                fee.max(clause.unwrap_or(fee))
                            } else {
                                fee
                            }
                        }
                    } else {
                        let shape = shapes.get(&seller_id).copied();
                        let sale_floor = match group {
                            crate::PositionGroup::Goalkeeper => 2,
                            crate::PositionGroup::Defence => 1,
                            crate::PositionGroup::Midfield => 1,
                            crate::PositionGroup::Attack => 1,
                        };
                        let release_clause = player.release_clause.filter(|clause| *clause > 0);
                        let seller_charter = target_club_id
                            .and_then(|seller_id| self.world.club(seller_id))
                            .and_then(|seller| seller.charter);
                        let academy_u23_sale = seller_charter
                            == Some(crate::charter::ClubCharter::AcademyFactory)
                            && player.age <= 23;
                        let willing = shape.is_some_and(|shape| {
                            (shape.size >= 19 && shape.count_for_group(group) > sale_floor)
                                || (academy_u23_sale
                                    && shape.size >= 17
                                    && shape.count_for_group(group) > sale_floor)
                        }) || release_clause.is_some_and(|clause| clause <= budget);
                        if !willing {
                            continue;
                        }
                        let upward_elite = seller_tier.is_some_and(|seller_tier| {
                            buyer_tier < seller_tier
                                && player.age <= 27
                                && player.hidden.current_ability >= 125
                        });
                        let mut factor = if let Some(discount) = fire_sale_discount {
                            f64::from(discount) / 100.0
                        } else if upward_elite {
                            1.10 + f64::from(
                                (player.id.wrapping_mul(37) + u32::from(self.date.day())) % 13,
                            ) / 100.0
                        } else {
                            0.90 + f64::from(
                                (player.id.wrapping_mul(37) + u32::from(self.date.day())) % 29,
                            ) / 100.0
                        };
                        if academy_u23_sale && fire_sale_discount.is_none() {
                            factor = factor.max(crate::charter::ACADEMY_FACTORY_SALE_THRESHOLD);
                        }
                        let fee = round_fee(value as f64 * factor);
                        if fee > budget {
                            continue;
                        }
                        if release_clause.is_some_and(|clause| clause <= fee) {
                            trigger_release_clause = true;
                        }
                        fee
                    }
                }
            };
            let role = role_for_ai_target(&shape, player);
            let demand = contract_demand(player, &club, role);
            if demand > wage_room {
                let fallback = contract_demand(player, &club, SquadRole::Backup);
                if fallback > wage_room {
                    continue;
                }
            }
            if player.hidden.current_ability < floor.saturating_sub(20)
                && player.hidden.potential < floor
            {
                continue;
            }
            let mut score = i32::from(player.hidden.current_ability);
            if listed {
                score += 18;
            }
            if target_club_id.is_none() {
                score += 12;
            }
            if player.age <= 23 && player.hidden.potential > player.hidden.current_ability + 20 {
                score += 14;
            }
            if let Some(seller_tier) = seller_tier {
                if buyer_tier < seller_tier {
                    // Promote upward movement of prime Tier 2 standouts.
                    if player.age <= 27 {
                        score += 22;
                    }
                    if player.hidden.current_ability >= 125 {
                        score += 10;
                    }
                } else if buyer_tier > seller_tier && player.age >= 29 {
                    score -= 35;
                }
            }
            if player.age >= 30 {
                score -= (i32::from(player.age) - 29) * 8;
            }
            if buyer_tier == 1 && (24..=29).contains(&player.age) {
                score += 12;
            }
            if player.has_trait(PlayerTrait::Mercenary) {
                if seller_tier.is_some_and(|seller_tier| buyer_tier < seller_tier) {
                    score += 6;
                }
                if buyer_tier == 1 && seller_tier.is_some_and(|seller_tier| seller_tier > 1) {
                    score += 3;
                }
            }
            score -= (demand / 5_000) as i32;
            if score < best_score {
                continue;
            }
            let mut fit_rank = 0u8;
            if score == best_score {
                // Tie-break only: identity is a subtle preference when every
                // other squad-building factor is already level.
                if let Some(identity) = &identity {
                    fit_rank = match legacy_ai_identity_fit_tier(player, identity) {
                        IdentityFitTier::StrongFit => 2,
                        IdentityFitTier::GoodFit => 1,
                        IdentityFitTier::Neutral => 0,
                    };
                }
                if fit_rank <= best_fit_rank {
                    continue;
                }
            }
            best_score = score;
            best_fit_rank = fit_rank;
            best = Some(AiTarget {
                player_id: player.id,
                seller_id: target_club_id,
                fee,
                wage: demand.min(wage_room),
                years: 3,
                role,
                trigger_release_clause,
            });
        }
        let target = best?;
        if target.seller_id == Some(self.user_club_id) {
            if target.trigger_release_clause {
                let player_name = self.player_name(target.player_id);
                let buyer_name = self.club_name(club_id);
                let user_name = self.user_club().name.clone();
                return match self.complete_transfer_with_terms(
                    target.player_id,
                    club_id,
                    target.fee,
                    target.wage,
                    target.years,
                    target.role,
                    None,
                    0,
                ) {
                    Ok((_record, changes)) => {
                        self.push_inbox(
                            report,
                            InboxKind::TransferBid,
                            format!("Release clause triggered: {player_name}"),
                            vec![
                                format!(
                                    "{buyer_name} have activated {player_name}'s {} release clause.",
                                    money(target.fee)
                                ),
                                "The transfer is automatic under the contract.".to_string(),
                            ],
                            vec![
                                InboxEntity::player(target.player_id, player_name),
                                InboxEntity::club(club_id, buyer_name),
                                InboxEntity::club(self.user_club_id, user_name),
                            ],
                        );
                        self.add_record_changes(&changes, report);
                        Some(target.player_id)
                    }
                    Err(_) => None,
                };
            }
            self.create_incoming_offer(club_id, target.player_id, target.fee, report);
            return None;
        }
        if at_capacity && !self.release_surplus_for_signing(club_id) {
            return None;
        }
        self.complete_transfer_with_terms(
            target.player_id,
            club_id,
            target.fee,
            target.wage,
            target.years,
            target.role,
            None,
            0,
        )
        .ok()
        .map(|_| target.player_id)
    }

    fn release_surplus_for_signing(&mut self, club_id: ClubId) -> bool {
        let shape = SquadShape::from_world(&self.world, club_id);
        if shape.size <= 16 {
            return false;
        }
        let mut squad: Vec<Player> = self
            .world
            .senior_players_of_club(club_id)
            .cloned()
            .collect();
        squad.sort_by_key(|player| {
            (
                release_bucket(player),
                player.hidden.current_ability,
                std::cmp::Reverse(player.age),
            )
        });
        let mut counts = [
            shape.goalkeepers,
            shape.defenders,
            shape.midfielders,
            shape.forwards,
        ];
        let candidate = squad.into_iter().find(|player| {
            if self.loans.iter().any(|loan| loan.player_id == player.id) {
                return false;
            }
            let index = group_index(player.position.group());
            if counts[index] <= minimum_for_group_index(index) {
                return false;
            }
            counts[index] = counts[index].saturating_sub(1);
            true
        });
        let Some(player) = candidate else {
            return false;
        };
        if let Some(entry) = self
            .world
            .players
            .iter_mut()
            .find(|entry| entry.id == player.id)
        {
            entry.club_id = None;
            entry.squad_number = None;
            entry.morale = entry.morale.min(10);
        }
        self.transfer_list.remove(&player.id);
        ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
        self.reconcile_iconic_numbers();
        let managed = self.user_managed_clubs.clone();
        self.sync_former_club_players(&managed);
        true
    }

    fn create_incoming_offer(
        &mut self,
        bidder_id: ClubId,
        player_id: PlayerId,
        fee: i64,
        report: &mut DayReport,
    ) -> bool {
        if self
            .transfer_offers
            .iter()
            .any(|offer| offer.player_id == player_id && offer.is_active_on(self.date))
        {
            return false;
        }
        let Some(player) = self.world.player(player_id) else {
            return false;
        };
        if player.reject_all_offers {
            return false;
        }
        let player_name = player.name.clone();
        let bidder_name = self.club_name(bidder_id);
        let offer_id = self.next_transfer_offer_id.max(1);
        self.next_transfer_offer_id = offer_id.saturating_add(1);
        let expires_on = self.date.add_days(4);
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

    fn maybe_transfer_offer(&mut self, report: &mut DayReport) -> bool {
        if !self.transfer_window_open() || !self.rng.chance(3) {
            return false;
        }

        let squad: Vec<PlayerId> = self
            .world
            .players
            .iter()
            .filter(|player| player.club_id == Some(self.user_club_id))
            .filter(|player| !player.reject_all_offers)
            .filter(|player| !self.injuries.contains_key(&player.id))
            .filter(|player| {
                !self.loans.iter().any(|loan| loan.player_id == player.id)
                    && !self
                        .pending_transfers
                        .iter()
                        .any(|pending| pending.player_id == player.id)
            })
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
        let value = player_value(player);
        let factor = 1.0 + f64::from(self.rng.range_u32(0, 25)) / 100.0;
        let fee = round_fee(value as f64 * factor);
        let bidders: Vec<ClubId> = self
            .world
            .clubs
            .iter()
            .filter(|club| club.id != self.user_club_id && club.balance.saturating_sub(fee) > 0)
            .map(|club| club.id)
            .collect();
        if bidders.is_empty() {
            return false;
        }
        let bidder_id = bidders[self.rng.range_usize(0, bidders.len() - 1)];
        self.create_incoming_offer(bidder_id, player_id, fee, report)
    }

    // ----- AI loans and Bosman pre-contract market ------------------------

    fn run_ai_loan_market(&mut self, report: &mut DayReport) {
        if !in_transfer_window(self.date) {
            return;
        }
        if side_activity_chance(self.seed, self.date, 1, 35) {
            self.try_ai_loan_out();
        }
        if side_activity_chance(self.seed, self.date, 2, 30)
            && self.try_ai_loan_offer_for_user(report)
        {
            report.transfer_offer_received = true;
        }
    }

    fn try_ai_loan_out(&mut self) {
        let candidates: Vec<(PlayerId, ClubId)> = self
            .world
            .players
            .iter()
            .filter(|player| {
                player.squad_tier == SquadTier::Senior
                    && player
                        .club_id
                        .is_some_and(|club_id| club_id != self.user_club_id)
                    && (18..=21).contains(&player.age)
                    && player.hidden.potential >= player.hidden.current_ability.saturating_add(8)
                    && self.loans.iter().all(|loan| loan.player_id != player.id)
                    && self
                        .pending_transfers
                        .iter()
                        .all(|pending| pending.player_id != player.id)
            })
            .filter_map(|player| player.club_id.map(|club_id| (player.id, club_id)))
            .collect();
        if candidates.is_empty() {
            return;
        }
        let start = side_activity_index(self.seed, self.date, 3, candidates.len());
        let attempts = candidates.len().min(8);
        for offset in 0..attempts {
            let (player_id, parent_id) = candidates[(start + offset) % candidates.len()];
            let Some(player) = self.world.player(player_id).cloned() else {
                continue;
            };
            let parent_shape = SquadShape::from_world(&self.world, parent_id);
            if parent_shape.size < 19 {
                continue;
            }
            let better = self
                .world
                .senior_players_of_club(parent_id)
                .filter(|candidate| {
                    candidate.hidden.current_ability > player.hidden.current_ability
                })
                .count();
            if better < 2 && parent_shape.size < 23 {
                continue;
            }
            let group = player.position.group();
            let parent_club = self.world.club(parent_id).cloned();
            let parent_tier = parent_club
                .as_ref()
                .and_then(|club| self.world.league(club.league_id))
                .map_or(2, |league| league.tier);
            let parent_reputation = parent_club.as_ref().map_or(10, |club| club.reputation);
            let mut clubs: Vec<ClubId> = self
                .world
                .clubs
                .iter()
                .map(|club| club.id)
                .filter(|club_id| *club_id != parent_id && *club_id != self.user_club_id)
                .collect();
            for club_attempt in 0..16 {
                if clubs.is_empty() {
                    break;
                }
                let index = side_activity_index(
                    self.seed,
                    self.date,
                    10 + (offset as u64) * 20 + club_attempt as u64,
                    clubs.len(),
                );
                let borrower_id = clubs.swap_remove(index);
                if self.incoming_loan_count(borrower_id) >= MAX_INCOMING_LOANS_PER_CLUB {
                    continue;
                }
                let Some(borrower_club) = self.world.club(borrower_id).cloned() else {
                    continue;
                };
                if !crate::charter::signing_nationality_allowed(&borrower_club, player.nation_id) {
                    continue;
                }
                let borrower_tier = self
                    .world
                    .league(borrower_club.league_id)
                    .map_or(2, |league| league.tier);
                if borrower_tier < parent_tier && borrower_club.reputation > parent_reputation {
                    continue;
                }
                if borrower_club.balance < 2_000_000 {
                    continue;
                }
                let shape = SquadShape::from_world(&self.world, borrower_id);
                if shape.size >= 25 {
                    continue;
                }
                let group_count = shape.count_for_group(group);
                if group_count >= SquadShape::maximum_for_group(group) {
                    continue;
                }
                let minimum = SquadShape::minimum_for_group(group);
                if group_count > minimum + 2 && shape.size >= 22 {
                    continue;
                }
                let mut chosen_share = None;
                for share in [50u8, 75, 100] {
                    let borrower_share = crate::finance::loan_wage_shares(player.wage, share).0;
                    if self
                        .senior_player_wage_bill(borrower_id)
                        .saturating_add(borrower_share)
                        <= borrower_club.wage_budget * 95 / 100
                    {
                        chosen_share = Some(share);
                        break;
                    }
                }
                let Some(share) = chosen_share else {
                    continue;
                };
                if self
                    .create_loan_agreement(player_id, parent_id, borrower_id, share, None, false)
                    .is_ok()
                {
                    return;
                }
            }
        }
    }

    fn try_ai_loan_offer_for_user(&mut self, report: &mut DayReport) -> bool {
        let candidates: Vec<PlayerId> = self
            .loan_list
            .iter()
            .copied()
            .filter(|player_id| {
                self.world.player(*player_id).is_some_and(|player| {
                    player.club_id == Some(self.user_club_id)
                        && !player.reject_all_offers
                        && self.active_loan(*player_id).is_none()
                        && self.pending_transfer_for(*player_id).is_none()
                })
            })
            .collect();
        if candidates.is_empty() {
            return false;
        }
        let player_id = candidates[side_activity_index(self.seed, self.date, 4, candidates.len())];
        if self
            .loan_offers
            .iter()
            .any(|offer| offer.player_id == player_id && offer.is_active_on(self.date))
        {
            return false;
        }
        let Some(player) = self.world.player(player_id).cloned() else {
            return false;
        };
        if player.reject_all_offers {
            return false;
        }
        let value = player_value(&player);
        let user_tier = self
            .world
            .league(self.user_league_id())
            .map_or(1, |league| league.tier);
        let promising = (18..=21).contains(&player.age)
            && player.hidden.potential >= player.hidden.current_ability.saturating_add(10);
        let all_clubs: Vec<ClubId> = self
            .world
            .clubs
            .iter()
            .map(|club| club.id)
            .filter(|club_id| *club_id != self.user_club_id)
            .collect();
        let mut pool: Vec<ClubId> = if promising && user_tier == 1 {
            self.world
                .clubs
                .iter()
                .filter(|club| {
                    club.id != self.user_club_id
                        && self
                            .world
                            .league(club.league_id)
                            .is_some_and(|league| league.tier == 2)
                })
                .map(|club| club.id)
                .collect()
        } else {
            self.world
                .clubs
                .iter()
                .filter(|club| {
                    if club.id == self.user_club_id {
                        return false;
                    }
                    let tier = self
                        .world
                        .league(club.league_id)
                        .map_or(2, |league| league.tier);
                    tier >= user_tier
                })
                .map(|club| club.id)
                .collect()
        };
        if pool.is_empty() {
            pool = all_clubs;
        }
        let group = player.position.group();
        for offer_attempt in 0..12 {
            if pool.is_empty() {
                break;
            }
            let index =
                side_activity_index(self.seed, self.date, 20 + offer_attempt as u64, pool.len());
            let borrower_id = pool.swap_remove(index);
            if self.incoming_loan_count(borrower_id) >= MAX_INCOMING_LOANS_PER_CLUB {
                continue;
            }
            let Some(borrower_club) = self.world.club(borrower_id).cloned() else {
                continue;
            };
            if !crate::charter::signing_nationality_allowed(&borrower_club, player.nation_id) {
                continue;
            }
            let shape = SquadShape::from_world(&self.world, borrower_id);
            if shape.size >= 25
                || shape.count_for_group(group) >= SquadShape::maximum_for_group(group)
            {
                continue;
            }
            let mut chosen_share = None;
            for share in [50u8, 75, 100] {
                let borrower_share = crate::finance::loan_wage_shares(player.wage, share).0;
                if self
                    .senior_player_wage_bill(borrower_id)
                    .saturating_add(borrower_share)
                    <= borrower_club.wage_budget * 95 / 100
                {
                    chosen_share = Some(share);
                    break;
                }
            }
            let Some(share) = chosen_share else {
                continue;
            };
            let playing_time = if promising {
                SquadRole::FirstTeam
            } else {
                SquadRole::Rotation
            };
            let optional_buy_fee = if promising && player.id % 3 == 0 {
                Some(round_fee(value as f64 * 0.9).max(5_000))
            } else {
                None
            };
            let offer_id = self.next_loan_offer_id.max(1);
            self.next_loan_offer_id = offer_id.saturating_add(1);
            let expires_on = self.date.add_days(7);
            self.loan_offers.push(LoanOffer {
                id: offer_id,
                player_id,
                from_club_id: self.user_club_id,
                to_club_id: borrower_id,
                wage_share_pct: share,
                optional_buy_fee,
                can_recall: false,
                playing_time,
                received_on: self.date,
                expires_on,
            });
            let player_name = player.name.clone();
            let borrower_name = borrower_club.name.clone();
            let user_name = self.user_club().name.clone();
            self.push_inbox(
                report,
                InboxKind::TransferBid,
                format!("Loan offer received: {player_name}"),
                vec![
                    format!("{borrower_name} want {player_name} on loan for the season.",),
                    format!(
                        "They will pay {share}% of his wages and promise {} football.",
                        playing_time.label().to_lowercase()
                    ),
                ],
                vec![
                    InboxEntity::player(player_id, player_name),
                    InboxEntity::club(borrower_id, borrower_name),
                    InboxEntity::club(self.user_club_id, user_name),
                ],
            );
            return true;
        }
        false
    }

    fn run_ai_pre_contract_market(&mut self, report: &mut DayReport) {
        if !(1..=6).contains(&self.date.month()) {
            return;
        }
        if !side_activity_chance(self.seed, self.date, 5, 8) {
            return;
        }
        if self.pending_transfers.len() >= 4 {
            return;
        }
        let eligible: Vec<(PlayerId, ClubId)> = self
            .world
            .players
            .iter()
            .filter(|player| {
                player.squad_tier == SquadTier::Senior
                    && player.club_id.is_some()
                    && within_six_months(player.contract_expires, self.date)
                    && player.age <= 32
                    && self.loans.iter().all(|loan| loan.player_id != player.id)
                    && self
                        .pending_transfers
                        .iter()
                        .all(|pending| pending.player_id != player.id)
            })
            .filter_map(|player| player.club_id.map(|club_id| (player.id, club_id)))
            .collect();
        if eligible.is_empty() {
            return;
        }
        let effective_date = match GameDate::new(self.season_start_year.saturating_add(1), 7, 1) {
            Ok(date) => date,
            Err(_) => return,
        };
        for pre_contract_attempt in 0..1 {
            let mut clubs: Vec<ClubId> = self
                .world
                .clubs
                .iter()
                .map(|club| club.id)
                .filter(|club_id| {
                    *club_id != self.user_club_id
                        && self
                            .pending_transfers
                            .iter()
                            .filter(|pending| pending.to_club_id == *club_id)
                            .count()
                            < 2
                })
                .collect();
            if clubs.is_empty() {
                break;
            }
            let index = side_activity_index(
                self.seed,
                self.date,
                30 + pre_contract_attempt as u64,
                clubs.len(),
            );
            let club_id = clubs.swap_remove(index);
            let Some(club) = self.world.club(club_id).cloned() else {
                continue;
            };
            let pending_wages: u32 = self
                .pending_transfers
                .iter()
                .filter(|pending| pending.to_club_id == club_id)
                .map(|pending| pending.wage)
                .sum();
            let wage_bill = self
                .senior_player_wage_bill(club_id)
                .saturating_add(pending_wages);
            let room = u64::from(club.wage_budget).saturating_sub(u64::from(wage_bill)) as u32;
            if room == 0 {
                continue;
            }
            let Some(model) = TransferInterestModel::for_game(self, club_id) else {
                continue;
            };
            let shape = SquadShape::from_world(&self.world, club_id);
            let pending_incoming: Vec<&PendingTransfer> = self
                .pending_transfers
                .iter()
                .filter(|pending| pending.to_club_id == club_id)
                .collect();
            if shape.size.saturating_add(pending_incoming.len() as u32) >= 28 {
                continue;
            }
            let pending_group = |group: crate::PositionGroup| -> u32 {
                pending_incoming
                    .iter()
                    .filter_map(|pending| self.world.player(pending.player_id))
                    .filter(|player| player.position.group() == group)
                    .count() as u32
            };
            let mut best: Option<(PlayerId, u32, SquadRole, i32)> = None;
            for (player_id, from_club_id) in &eligible {
                if *from_club_id == club_id
                    || self
                        .pending_transfers
                        .iter()
                        .any(|pending| pending.player_id == *player_id)
                {
                    continue;
                }
                let Some(player) = self.world.player(*player_id) else {
                    continue;
                };
                if !crate::charter::signing_nationality_allowed(&club, player.nation_id) {
                    continue;
                }
                let group = player.position.group();
                if shape
                    .count_for_group(group)
                    .saturating_add(pending_group(group))
                    >= SquadShape::maximum_for_group(group)
                {
                    continue;
                }
                let assessment = model.evaluate_id(&self.world, *player_id);
                if !matches!(
                    assessment.tier,
                    TransferInterest::Keen | TransferInterest::Open
                ) {
                    continue;
                }
                let role = role_for_ai_target(&shape, player);
                let demand = contract_demand(player, &club, role);
                if demand > room {
                    continue;
                }
                let mut score = i32::from(player.hidden.current_ability);
                if assessment.tier == TransferInterest::Keen {
                    score += 15;
                }
                if player.age <= 24 {
                    score += 10;
                } else if player.age >= 30 {
                    score -= 15;
                }
                if best.is_none_or(|(_, _, _, best_score)| score > best_score) {
                    best = Some((*player_id, demand, role, score));
                }
            }
            let Some((player_id, wage, role, _)) = best else {
                continue;
            };
            let Some(from_club_id) = self
                .world
                .player(player_id)
                .and_then(|player| player.club_id)
            else {
                continue;
            };
            self.pending_transfers.push(PendingTransfer {
                player_id,
                from_club_id,
                to_club_id: club_id,
                wage,
                contract_years: 3,
                squad_role: role,
                release_clause: None,
                effective_date,
            });
            if from_club_id == self.user_club_id {
                let player_name = self.player_name(player_id);
                let from_name = self.club_name(from_club_id);
                let to_name = club.name.clone();
                self.push_inbox(
                    report,
                    InboxKind::TransferNews,
                    format!("Pre-contract agreed: {player_name}"),
                    vec![format!(
                        "{player_name} has agreed to join {to_name} on {effective_date} when his {from_name} contract expires."
                    )],
                    vec![
                        InboxEntity::player(player_id, player_name),
                        InboxEntity::club(from_club_id, from_name),
                        InboxEntity::club(club_id, to_name),
                    ],
                );
            }
        }
    }

    fn process_loan_option_prompts(&mut self, report: &mut DayReport) {
        if !matches!(self.date.month(), 5 | 6) {
            return;
        }
        let pending: Vec<LoanAgreement> = self
            .loans
            .iter()
            .filter(|loan| {
                self.loan_option_pending(loan)
                    && !self.loan_option_prompted.contains(&loan.player_id)
            })
            .cloned()
            .collect();
        for loan in pending {
            self.loan_option_prompted.insert(loan.player_id);
            let player_name = self.player_name(loan.player_id);
            let fee = loan.optional_buy_fee.unwrap_or(0);
            let parent_name = self.club_name(loan.parent_club_id);
            let user_name = self.user_club().name.clone();
            self.push_inbox(
                report,
                InboxKind::TransferNews,
                format!("Loan buy option: {player_name}"),
                vec![
                    format!(
                        "{player_name}'s loan includes a {} permanent option.",
                        money(fee)
                    ),
                    format!(
                        "Trigger the move or return him to {parent_name} from the Transfer Centre before the season rolls over."
                    ),
                ],
                vec![
                    InboxEntity::player(loan.player_id, player_name),
                    InboxEntity::club(loan.parent_club_id, parent_name),
                    InboxEntity::club(self.user_club_id, user_name),
                ],
            );
        }
    }

    fn return_expired_loans(&mut self, report: &mut DayReport) {
        let due: Vec<LoanAgreement> = self
            .loans
            .iter()
            .filter(|loan| loan.end_date < self.date)
            .cloned()
            .collect();
        if due.is_empty() {
            return;
        }
        let due_ids: HashSet<PlayerId> = due.iter().map(|loan| loan.player_id).collect();
        self.loans.retain(|loan| !due_ids.contains(&loan.player_id));
        let mut notices = Vec::new();
        for loan in due {
            let Some(player) = self.world.player(loan.player_id).cloned() else {
                continue;
            };
            if player.club_id != Some(loan.borrowing_club_id) {
                continue;
            }
            let squad_number = self.next_squad_number(loan.parent_club_id);
            if let Some(entry) = self
                .world
                .players
                .iter_mut()
                .find(|entry| entry.id == loan.player_id)
            {
                entry.club_id = Some(loan.parent_club_id);
                entry.squad_number = squad_number;
            }
            if loan.parent_club_id == self.user_club_id
                || loan.borrowing_club_id == self.user_club_id
            {
                notices.push((loan, player.name));
            }
        }
        ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
        for (loan, player_name) in notices {
            let parent_name = self.club_name(loan.parent_club_id);
            let borrowing_name = self.club_name(loan.borrowing_club_id);
            self.push_inbox(
                report,
                InboxKind::TransferNews,
                format!("Loan return: {player_name}"),
                vec![format!(
                    "{player_name} has returned to {parent_name} after his loan at {borrowing_name}."
                )],
                vec![
                    InboxEntity::player(loan.player_id, player_name),
                    InboxEntity::club(loan.parent_club_id, parent_name),
                    InboxEntity::club(loan.borrowing_club_id, borrowing_name),
                ],
            );
        }
    }

    fn execute_pending_transfers(&mut self, report: &mut DayReport) -> Result<(), CareerError> {
        let pending = std::mem::take(&mut self.pending_transfers);
        for transfer in pending {
            if transfer.effective_date > self.date {
                self.pending_transfers.push(transfer);
                continue;
            }
            let Some(player) = self.world.player(transfer.player_id).cloned() else {
                continue;
            };
            if player.club_id != Some(transfer.from_club_id) {
                continue;
            }
            while self
                .world
                .senior_players_of_club(transfer.to_club_id)
                .count()
                >= 30
            {
                if !self.release_surplus_for_signing(transfer.to_club_id) {
                    break;
                }
            }
            let player_name = player.name.clone();
            let from_name = self.club_name(transfer.from_club_id);
            let to_name = self.club_name(transfer.to_club_id);
            match self.complete_transfer_with_terms(
                transfer.player_id,
                transfer.to_club_id,
                0,
                transfer.wage,
                transfer.contract_years,
                transfer.squad_role,
                transfer.release_clause,
                0,
            ) {
                Ok((_record, changes)) => {
                    if transfer.to_club_id == self.user_club_id {
                        self.push_inbox(
                            report,
                            InboxKind::TransferNews,
                            format!("Pre-contract completed: {player_name}"),
                            vec![format!(
                                "{player_name} has joined on a free transfer from {from_name}."
                            )],
                            vec![
                                InboxEntity::player(transfer.player_id, player_name),
                                InboxEntity::club(transfer.from_club_id, from_name),
                                InboxEntity::club(self.user_club_id, to_name),
                            ],
                        );
                    }
                    self.add_record_changes(&changes, report);
                }
                Err(_) => continue,
            }
        }
        Ok(())
    }

    fn pay_weekly_wages(&mut self, report: &mut DayReport) {
        if !self.days_simulated.is_multiple_of(7) {
            return;
        }
        let mut player_bills: HashMap<ClubId, u32> = HashMap::new();
        for player in &self.world.players {
            let Some(club_id) = player.club_id else {
                continue;
            };
            if let Some(loan) = self
                .loans
                .iter()
                .find(|loan| loan.player_id == player.id && loan.borrowing_club_id == club_id)
            {
                let (borrower_share, parent_share) =
                    crate::finance::loan_wage_shares(player.wage, loan.wage_share_pct);
                let borrower_entry = player_bills.entry(club_id).or_insert(0);
                *borrower_entry = borrower_entry.saturating_add(borrower_share);
                let parent_entry = player_bills.entry(loan.parent_club_id).or_insert(0);
                *parent_entry = parent_entry.saturating_add(parent_share);
            } else {
                let entry = player_bills.entry(club_id).or_insert(0);
                *entry = entry.saturating_add(player.wage);
            }
        }
        let staff_bills: HashMap<ClubId, u32> =
            self.world
                .staff
                .iter()
                .fold(HashMap::new(), |mut bills, member| {
                    if let Some(club_id) = member.club_id {
                        bills
                            .entry(club_id)
                            .and_modify(|bill| *bill = bill.saturating_add(member.wage_weekly))
                            .or_insert(member.wage_weekly);
                    }
                    bills
                });
        let upkeep: HashMap<ClubId, u32> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                let facilities = self
                    .world
                    .facilities_of_club(club.id)
                    .cloned()
                    .unwrap_or_else(|| {
                        crate::operations::default_club_facilities(club.id, club.reputation)
                    });
                (
                    club.id,
                    weekly_facility_upkeep(&facilities, club.stadium.capacity),
                )
            })
            .collect();
        let weekly_income: HashMap<ClubId, (i64, i64)> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                let baseline = crate::finance::annual_commercial_baseline(&self.world, club);
                let contract = crate::finance::effective_sponsor_contract(self, club);
                let chapter_bonus = if club.id == self.user_club_id {
                    1.0 + f64::from(self.chapter_commercial_bonus_pct) / 100.0
                } else {
                    1.0
                };
                let commercial = ((baseline.saturating_add(contract.base_seasonal) as f64
                    * chapter_bonus)
                    .round() as i64)
                    / 52;
                let operations = crate::finance::annual_operations(club) / 52;
                (club.id, (commercial, operations))
            })
            .collect();
        let mut total_upkeep = 0i64;
        let mut ledger_deltas: Vec<(ClubId, i64, i64, i64, i64, i64)> = Vec::new();
        for club in &mut self.world.clubs {
            let player_bill = player_bills.get(&club.id).copied().unwrap_or(0);
            let staff_bill = staff_bills.get(&club.id).copied().unwrap_or(0);
            let club_upkeep = upkeep.get(&club.id).copied().unwrap_or(500);
            let (commercial, operations) = weekly_income.get(&club.id).copied().unwrap_or((0, 0));
            total_upkeep = total_upkeep.saturating_add(i64::from(club_upkeep));
            let expenditure = i64::from(player_bill)
                .saturating_add(i64::from(staff_bill))
                .saturating_add(i64::from(club_upkeep))
                .saturating_add(operations);
            club.balance = club
                .balance
                .saturating_add(commercial)
                .saturating_sub(expenditure);
            ledger_deltas.push((
                club.id,
                commercial,
                i64::from(player_bill),
                i64::from(staff_bill),
                i64::from(club_upkeep),
                operations,
            ));
        }
        for (club_id, commercial, players, staff, upkeep_cost, operations) in ledger_deltas {
            let ledger = self.ledger_entry(club_id);
            ledger.commercial = ledger.commercial.saturating_add(commercial);
            ledger.player_wages = ledger.player_wages.saturating_add(players);
            ledger.staff_wages = ledger.staff_wages.saturating_add(staff);
            ledger.facility_upkeep = ledger.facility_upkeep.saturating_add(upkeep_cost);
            ledger.operations = ledger.operations.saturating_add(operations);
        }
        self.season_facility_upkeep = self.season_facility_upkeep.saturating_add(total_upkeep);
        self.refresh_squad_sharpness();
        self.simulate_academy_week();
        self.run_weekly_mentoring();
        self.advance_player_retraining(report);
    }

    /// Weekly squad sharpness: the assistant manager nudges form and morale back
    /// towards a healthy baseline. It is deliberately gentle, so a good assistant
    /// is a tailwind rather than a switch that turns every squad into world beaters.
    fn refresh_squad_sharpness(&mut self) {
        let support: HashMap<ClubId, (u8, u8)> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                (
                    club.id,
                    (
                        self.world
                            .staff_rating(club.id, StaffRole::AssistantManager),
                        self.world
                            .facilities_of_club(club.id)
                            .map_or(0, |facilities| facilities.training_level),
                    ),
                )
            })
            .collect();
        let identity_perks: HashMap<ClubId, bool> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                let identity = self.club_identity(club.id);
                let legacy_identity = ClubIdentity {
                    preset: identity.preset,
                    axes: legacy_ai_axes(identity.preset),
                    squad_ethos: identity.squad_ethos,
                };
                let profile =
                    season_style_profile(&legacy_identity, self.legacy_season_style.get(&club.id));
                (club.id, profile.perk_active)
            })
            .collect();
        for player in &mut self.world.players {
            let Some(club_id) = player.club_id else {
                continue;
            };
            let (assistant, training) = support.get(&club_id).copied().unwrap_or((0, 0));
            let perk = identity_perks.get(&club_id).copied().unwrap_or(false);
            let form_chance = 12 + u32::from(assistant) * 3 + u32::from(training) / 2;
            if player.form < 12 && self.rng.chance(form_chance) {
                player.form = player.form.saturating_add(1).min(20);
            }
            let model_pro = player.has_trait(PlayerTrait::ModelPro);
            let morale_cap = if model_pro {
                16
            } else if perk {
                15
            } else {
                14
            };
            let morale_chance = 10
                + u32::from(assistant) * 3
                + u32::from(assistant_morale_bonus(assistant))
                + if perk { 10 } else { 0 }
                + if model_pro { 12 } else { 0 };
            if player.morale < morale_cap && self.rng.chance(morale_chance) {
                let step = if perk || model_pro { 2 } else { 1 };
                player.morale = player.morale.saturating_add(step).min(20);
            }
        }
    }

    /// Zero-click weekly mentoring. Senior professionals aged 28+ who play
    /// regularly guide young team-mates in the same position group. It never
    /// consumes the career RNG and growth is capped per season.
    fn run_weekly_mentoring(&mut self) {
        let starts_by_player: HashMap<PlayerId, u16> = self
            .player_stats
            .iter()
            .map(|(player_id, stats)| (*player_id, stats.starts))
            .collect();
        let assignments = compute_mentoring_assignments(&self.world, &starts_by_player);
        let mut next_assignments = BTreeMap::new();
        let mut progress = std::mem::take(&mut self.mentoring_progress);
        let mut gains = std::mem::take(&mut self.mentoring_season_gains);
        let seed = self.seed;
        let season = self.season_start_year;
        for (mentee_id, mentor_id) in assignments {
            next_assignments.insert(mentee_id, mentor_id);
            let Some(player) = self
                .world
                .players
                .iter_mut()
                .find(|player| player.id == mentee_id)
            else {
                continue;
            };
            if player.age > 21 || player.hidden.current_ability >= player.hidden.potential {
                continue;
            }
            let ticks = progress.entry(mentee_id).or_insert(0);
            *ticks = ticks.saturating_add(1);
            let season_gains = gains.entry(mentee_id).or_insert(0);
            if *ticks >= 4 && *season_gains < 1 {
                let current = player.hidden.current_ability;
                let mut local_rng = SplitMix64::new(
                    seed ^ (u64::from(mentee_id) << 32)
                        ^ u64::from(season)
                        ^ u64::from(*season_gains + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                );
                grow_towards(player, current.saturating_add(1), &mut local_rng);
                *season_gains = season_gains.saturating_add(1);
                *ticks = 0;
            }
        }
        let existing: HashSet<PlayerId> =
            self.world.players.iter().map(|player| player.id).collect();
        progress.retain(|player_id, _| existing.contains(player_id));
        gains.retain(|player_id, _| existing.contains(player_id));
        self.mentor_assignments = next_assignments;
        self.mentoring_progress = progress;
        self.mentoring_season_gains = gains;
    }

    /// Low annual chance for mentored youth to inherit a positive mentor trait.
    fn apply_mentoring_trait_inheritance(&mut self) {
        let world_seed = self.seed;
        let season = self.season_start_year;
        let assignments: Vec<(PlayerId, PlayerId)> = self
            .mentor_assignments
            .iter()
            .map(|(mentee, mentor)| (*mentee, *mentor))
            .collect();
        for (mentee_id, mentor_id) in assignments {
            let Some(mentor) = self.world.player(mentor_id).cloned() else {
                continue;
            };
            let Some(mentee) = self
                .world
                .players
                .iter_mut()
                .find(|player| player.id == mentee_id)
            else {
                continue;
            };
            if mentee.club_id != mentor.club_id
                || mentee.position.group() != mentor.position.group()
            {
                continue;
            }
            maybe_inherit_mentored_trait(mentee, &mentor, world_seed, season);
        }
    }

    /// Lightweight weekly academy fixtures. Every club's U19 group plays one
    /// opponent from the same division. The result is not a full match report;
    /// it only records appearances, goals, clean sheets, and a rating so youth
    /// form can feed development and the Academy tab.
    fn simulate_academy_week(&mut self) {
        type AcademyFixture = (ClubId, ClubId, Vec<PlayerId>, f64, Vec<PlayerId>, f64);
        let mut fixtures: Vec<AcademyFixture> = Vec::new();
        for league in &self.world.leagues {
            let mut clubs: Vec<ClubId> = self
                .world
                .clubs_in_league(league.id)
                .map(|club| club.id)
                .collect();
            clubs.sort_unstable();
            for pair in clubs.chunks(2) {
                if pair.len() < 2 {
                    continue;
                }
                let mut sides = Vec::new();
                for club_id in pair {
                    let mut prospects: Vec<&Player> =
                        self.world.academy_players_of_club(*club_id).collect();
                    prospects.sort_by(|first, second| {
                        second
                            .hidden
                            .potential
                            .cmp(&first.hidden.potential)
                            .then_with(|| {
                                second
                                    .hidden
                                    .current_ability
                                    .cmp(&first.hidden.current_ability)
                            })
                            .then_with(|| first.id.cmp(&second.id))
                    });
                    let ids: Vec<PlayerId> = prospects.iter().take(11).map(|p| p.id).collect();
                    let average = if ids.is_empty() {
                        0.0
                    } else {
                        ids.iter()
                            .filter_map(|id| self.world.player(*id))
                            .map(|player| f64::from(player.hidden.current_ability))
                            .sum::<f64>()
                            / ids.len() as f64
                    };
                    sides.push((*club_id, ids, average));
                }
                if sides[0].1.len() >= 5 && sides[1].1.len() >= 5 {
                    fixtures.push((
                        sides[0].0,
                        sides[1].0,
                        sides[0].1.clone(),
                        sides[0].2,
                        sides[1].1.clone(),
                        sides[1].2,
                    ));
                }
            }
        }
        if fixtures.is_empty() {
            return;
        }
        let mut updates: Vec<(PlayerId, ClubId, u16, u16, f64, bool)> = Vec::new();
        for (home_id, away_id, home_players, home_avg, away_players, away_avg) in fixtures {
            let home_goals = academy_goals(home_avg, away_avg, &mut self.rng);
            let away_goals = academy_goals(away_avg, home_avg, &mut self.rng);
            for (club_id, scored) in [(home_id, home_goals), (away_id, away_goals)] {
                let matches = self.academy_matches_by_club.entry(club_id).or_insert(0);
                *matches = matches.saturating_add(1);
                let goals = self.academy_goals_by_club.entry(club_id).or_insert(0);
                *goals = goals.saturating_add(u32::from(scored));
            }
            for (club_id, players, goals, conceded, strength) in [
                (home_id, &home_players, home_goals, away_goals, home_avg),
                (away_id, &away_players, away_goals, home_goals, away_avg),
            ] {
                let mut scorers: Vec<PlayerId> = Vec::new();
                for _ in 0..goals {
                    if let Some(player_id) =
                        pick_academy_scorer(&self.world, players, &mut self.rng)
                    {
                        scorers.push(player_id);
                    }
                }
                for player_id in players {
                    let goals = scorers.iter().filter(|id| *id == player_id).count() as u16;
                    let assists = if self.rng.chance(28) && !scorers.is_empty() {
                        1
                    } else {
                        0
                    };
                    let form = (((5.1
                        + (strength - 70.0) / 85.0
                        + f64::from(self.rng.range_u32(0, 120)) / 100.0
                        + f64::from(goals) * 0.35)
                        .clamp(3.0, 10.0))
                        * 100.0)
                        .round()
                        / 100.0;
                    updates.push((*player_id, club_id, goals, assists, form, conceded == 0));
                }
            }
        }
        for (player_id, club_id, goals, assists, rating, clean_sheet) in updates {
            let entry = self
                .academy_stats
                .entry(player_id)
                .or_insert_with(|| PlayerSeasonStats::new(player_id, Some(club_id)));
            entry.club_id = Some(club_id);
            entry.apps = entry.apps.saturating_add(1);
            entry.starts = entry.starts.saturating_add(1);
            entry.goals = entry.goals.saturating_add(goals);
            entry.assists = entry.assists.saturating_add(assists);
            entry.minutes = entry.minutes.saturating_add(90);
            // Keep youth rating totals at two decimals so a JSON save round trip
            // is bit-identical instead of drifting by a few ULPs.
            entry.rating_total = (((entry.rating_total + rating) * 100.0).round()) / 100.0;
            entry.rating_count = entry.rating_count.saturating_add(1);
            if clean_sheet {
                entry.clean_sheets = entry.clean_sheets.saturating_add(1);
            }
        }
    }

    /// Match attendance and normalized gate receipts for one fixture: current
    /// league form and table position dampened by fan loyalty, opponent draw,
    /// stakes, and ticket policy.
    fn match_gate_for_fixture(&self, fixture: &Fixture) -> (u32, i64) {
        let Some(home) = self.world.club(fixture.home_club_id) else {
            return (0, 0);
        };
        let Some(away) = self.world.club(fixture.away_club_id) else {
            return (0, 0);
        };
        let policy = if home.id == self.user_club_id {
            self.finance.ticket_pricing
        } else {
            crate::finance::TicketPricingPolicy::Standard
        };
        let performance = self.attendance_performance(home.id, fixture.date);
        let stakes = crate::club_memory::match_stakes(self, fixture);
        let stakes_multiplier = crate::finance::stakes_attendance_multiplier(&stakes);
        let home_tier = self
            .world
            .league(home.league_id)
            .map(|league| league.tier)
            .unwrap_or(2);
        crate::finance::match_gate_income_for_fixture(
            home,
            away,
            fixture.id,
            crate::finance::AttendanceContext {
                policy,
                performance,
                stakes_multiplier,
                home_tier: Some(home_tier),
            },
        )
    }

    /// Blend recent league form with table position into a -1..=1 signal.
    fn attendance_performance(&self, club_id: ClubId, through: crate::GameDate) -> f64 {
        let Some(club) = self.world.club(club_id) else {
            return 0.0;
        };
        let table = self.league_table(club.league_id);
        let position_component = table
            .and_then(|table| table.row(club_id).map(|row| (row, table.rows.len())))
            .map_or(0.0, |(row, count)| {
                if row.played == 0 || count <= 1 {
                    0.0
                } else {
                    let middle = (count as f64 + 1.0) / 2.0;
                    ((middle - f64::from(row.position)) / (count as f64 / 2.0)).clamp(-1.0, 1.0)
                }
            });
        let mut results: Vec<(crate::GameDate, u8)> = self
            .world
            .fixtures
            .iter()
            .filter(|fixture| {
                fixture.is_league()
                    && fixture.league_id == club.league_id
                    && fixture.season_start_year == self.season_start_year
                    && fixture.date <= through
                    && (fixture.home_club_id == club_id || fixture.away_club_id == club_id)
            })
            .filter_map(|fixture| {
                let result = fixture.result?;
                let (goals_for, goals_against) = if fixture.home_club_id == club_id {
                    (result.home_goals, result.away_goals)
                } else {
                    (result.away_goals, result.home_goals)
                };
                let points = match goals_for.cmp(&goals_against) {
                    std::cmp::Ordering::Greater => 3,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Less => 0,
                };
                Some((fixture.date, points))
            })
            .collect();
        results.sort_by_key(|(date, _)| *date);
        let recent = results.len().min(5);
        let form_component = if recent == 0 {
            0.0
        } else {
            let points: u32 = results[results.len() - recent..]
                .iter()
                .map(|(_, points)| u32::from(*points))
                .sum();
            let points_per_game = f64::from(points) / recent as f64;
            ((points_per_game - 1.35) / 1.35).clamp(-1.0, 1.0)
        };
        (0.65 * form_component + 0.35 * position_component).clamp(-1.0, 1.0)
    }

    fn settle_matchday_finance(&mut self, played: &PlayedFixture, gate: i64) {
        let Some(fixture) = self.world.fixtures.get(played.fixture_index).cloned() else {
            return;
        };
        let Some(home) = self.world.club(fixture.home_club_id).cloned() else {
            return;
        };
        let policy = if home.id == self.user_club_id {
            self.finance.ticket_pricing
        } else {
            crate::finance::TicketPricingPolicy::Standard
        };
        let cost = crate::finance::matchday_cost_per_match(&home);

        match fixture.competition {
            crate::FixtureCompetition::League => {
                if let Some(club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|c| c.id == fixture.home_club_id)
                {
                    club.balance = club.balance.saturating_add(gate).saturating_sub(cost);
                }
                let ledger = self.ledger_entry(fixture.home_club_id);
                ledger.matchday = ledger.matchday.saturating_add(gate);
                ledger.matchday_costs = ledger.matchday_costs.saturating_add(cost);
            }
            crate::FixtureCompetition::DomesticCup => {
                // 50/50 gate split gives a lower-tier visitor a real windfall.
                let half = gate / 2;
                let home_share = gate - half;
                for (club_id, share) in [
                    (fixture.home_club_id, home_share),
                    (fixture.away_club_id, half),
                ] {
                    if let Some(club) = self.world.clubs.iter_mut().find(|c| c.id == club_id) {
                        club.balance = club.balance.saturating_add(share);
                    }
                    let ledger = self.ledger_entry(club_id);
                    ledger.cup_gates = ledger.cup_gates.saturating_add(share);
                }
                if let Some(club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|c| c.id == fixture.home_club_id)
                {
                    club.balance = club.balance.saturating_sub(cost);
                }
                let ledger = self.ledger_entry(fixture.home_club_id);
                ledger.matchday_costs = ledger.matchday_costs.saturating_add(cost);
            }
            crate::FixtureCompetition::ContinentalCup => {
                if let Some(club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|c| c.id == fixture.home_club_id)
                {
                    club.balance = club.balance.saturating_add(gate).saturating_sub(cost);
                }
                let ledger = self.ledger_entry(fixture.home_club_id);
                ledger.cup_gates = ledger.cup_gates.saturating_add(gate);
                ledger.matchday_costs = ledger.matchday_costs.saturating_add(cost);
            }
        }

        // Ticket pricing morale effects only touch the managed club's home games.
        if fixture.home_club_id == self.user_club_id {
            let home_won = played.report.home_goals > played.report.away_goals;
            let poor_run = self.user_position().is_some_and(|position| position > 12);
            let player_ids: Vec<PlayerId> = self
                .world
                .senior_players_of_club(self.user_club_id)
                .map(|player| player.id)
                .collect();
            match policy {
                crate::finance::TicketPricingPolicy::Low => {
                    for player_id in player_ids {
                        if let Some(player) =
                            self.world.players.iter_mut().find(|p| p.id == player_id)
                        {
                            if player.morale < 17 {
                                player.morale = player.morale.saturating_add(1);
                            }
                        }
                    }
                }
                crate::finance::TicketPricingPolicy::Premium => {
                    if poor_run && !home_won {
                        for player_id in player_ids.into_iter().take(5) {
                            if let Some(player) =
                                self.world.players.iter_mut().find(|p| p.id == player_id)
                            {
                                if player.morale > 4 {
                                    player.morale = player.morale.saturating_sub(1);
                                }
                            }
                        }
                    }
                }
                crate::finance::TicketPricingPolicy::Standard => {}
            }
        }
    }

    // ----- News -----------------------------------------------------------

    pub(crate) fn push_inbox(
        &mut self,
        report: &mut DayReport,
        kind: InboxKind,
        headline: impl Into<String>,
        body: Vec<String>,
        entities: Vec<InboxEntity>,
    ) {
        let item = self.push_inbox_direct(kind, headline, body, entities);
        report.new_inbox.push(item);
    }

    pub(crate) fn push_inbox_direct(
        &mut self,
        kind: InboxKind,
        headline: impl Into<String>,
        body: Vec<String>,
        entities: Vec<InboxEntity>,
    ) -> InboxItem {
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
        item
    }

    fn add_user_match_report(
        &mut self,
        fixture_id: FixtureId,
        match_report: &MatchReport,
        ratings: &[PlayerMatchRating],
        summary: &MatchSummary,
        report: &mut DayReport,
    ) {
        let scorers = group_goal_scorers(&match_report.events, |player_id| {
            self.player_name(player_id)
        });
        let scorer_line = format_scorer_summary(&scorers);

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
        for scorer in &scorers {
            if entities.len() >= MAX_INBOX_ENTITIES {
                break;
            }
            if !entities.iter().any(|entity| {
                entity.kind == crate::EntityKind::Player && entity.id == scorer.player_id
            }) {
                entities.push(InboxEntity::player(
                    scorer.player_id,
                    scorer.player_name.clone(),
                ));
            }
        }
        let mut body = vec![scorer_line, second_line];
        if let Some(shootout) = &match_report.shootout {
            let winner = match shootout.winner {
                TeamSide::Home => summary.home_name.as_str(),
                TeamSide::Away => summary.away_name.as_str(),
            };
            body.push(format!(
                "After extra time: {} {}-{} {} · penalties {}-{}, {} win{}{}.",
                summary.home_name,
                summary.home_goals,
                summary.away_goals,
                summary.away_name,
                shootout.home_penalties,
                shootout.away_penalties,
                winner,
                if shootout.sudden_death {
                    " after sudden death"
                } else {
                    ""
                },
                ""
            ));
        } else if match_report.extra_time {
            body.push(format!(
                "After extra time: {} {}-{} {}.",
                summary.home_name, summary.home_goals, summary.away_goals, summary.away_name
            ));
        }
        self.push_inbox(
            report,
            InboxKind::MatchReport,
            summary.scoreline(),
            body,
            entities,
        );
    }

    fn add_league_roundup(&mut self, summary: &MatchSummary, report: &mut DayReport) {
        let league_id = summary.league_id;
        let mut results: Vec<(FixtureId, u8, String, ClubId, ClubId)> = self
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
                    fixture.home_club_id,
                    fixture.away_club_id,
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
            .map(|(_, _, text, _, _)| text.as_str())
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
        if let Some((fixture_id, _, _, _, _)) = results.first() {
            entities.push(InboxEntity::match_item(*fixture_id, "Match report"));
        }
        for (_, _, _, home_id, away_id) in results.iter().take(3) {
            for club_id in [home_id, away_id] {
                if entities.len() >= MAX_INBOX_ENTITIES {
                    break;
                }
                if !entities
                    .iter()
                    .any(|entity| entity.kind == crate::EntityKind::Club && entity.id == *club_id)
                {
                    let club_name = self.club_name(*club_id);
                    entities.push(InboxEntity::club(*club_id, club_name));
                }
            }
        }
        self.push_inbox(
            report,
            InboxKind::LeagueRoundup,
            format!("{league} — matchday {}", summary.matchday),
            vec![line, line_two],
            entities,
        );
    }

    fn add_cup_roundup(&mut self, summary: &MatchSummary, report: &mut DayReport) {
        let Some(fixture) = self
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.id == summary.fixture_id)
            .cloned()
        else {
            return;
        };
        let cup_id = fixture.cup_id.unwrap_or(0);
        let stage = fixture.stage.unwrap_or(crate::CupStage::Group);
        let (competition_name, stage_label) = self.cup_descriptor(&fixture);
        let mut results: Vec<(FixtureId, String, ClubId, ClubId)> = self
            .world
            .fixtures
            .iter()
            .filter(|other| {
                other.cup_id == Some(cup_id)
                    && other.stage == Some(stage)
                    && other.date == fixture.date
                    && other.result.is_some()
            })
            .map(|other| {
                let result = other.result.expect("filtered to played");
                (
                    other.id,
                    format!(
                        "{} {}-{} {}",
                        self.club_name(other.home_club_id),
                        result.home_goals,
                        result.away_goals,
                        self.club_name(other.away_club_id)
                    ),
                    other.home_club_id,
                    other.away_club_id,
                )
            })
            .collect();
        results.sort_by_key(|(fixture_id, _, _, _)| *fixture_id);
        let line = if results.is_empty() {
            "The round is complete.".to_string()
        } else {
            format!(
                "Results: {}.",
                results
                    .iter()
                    .take(6)
                    .map(|(_, text, _, _)| text.as_str())
                    .collect::<Vec<_>>()
                    .join(" · ")
            )
        };
        let user_line = format!("Your tie: {}. {}.", summary.scoreline(), stage_label);
        let user_name = self.user_club().name.clone();
        let mut entities = vec![
            InboxEntity::club(self.user_club_id, user_name),
            InboxEntity::match_item(fixture.id, summary.scoreline()),
        ];
        for (_, _, home_id, away_id) in results.iter().take(6) {
            for club_id in [home_id, away_id] {
                if entities.len() >= MAX_INBOX_ENTITIES {
                    break;
                }
                if !entities
                    .iter()
                    .any(|entity| entity.kind == crate::EntityKind::Club && entity.id == *club_id)
                {
                    let club_name = self.club_name(*club_id);
                    entities.push(InboxEntity::club(*club_id, club_name));
                }
            }
        }
        self.push_inbox(
            report,
            InboxKind::CupRoundup,
            format!("{competition_name} — {}", stage_label),
            vec![user_line, line],
            entities,
        );
    }

    pub fn cup_descriptor(&self, fixture: &Fixture) -> (String, String) {
        let stage = fixture
            .stage
            .map_or_else(|| "Cup".to_string(), |stage| stage.label().to_string());
        match fixture.competition {
            crate::FixtureCompetition::League => ("League".to_string(), stage),
            crate::FixtureCompetition::DomesticCup => {
                let nation_id = fixture
                    .cup_id
                    .and_then(|cup_id| self.cups.domestic.iter().find(|cup| cup.id == cup_id))
                    .map(|cup| cup.name.clone())
                    .unwrap_or_else(|| "Domestic Cup".to_string());
                (nation_id, stage)
            }
            crate::FixtureCompetition::ContinentalCup => {
                let name = self
                    .cups
                    .continental
                    .as_ref()
                    .map_or_else(|| "Continental Cup".to_string(), |cup| cup.name.clone());
                (name, stage)
            }
        }
    }

    // ----- Monthly awards --------------------------------------------------

    fn maybe_award_month_end(&mut self, month_date: GameDate, report: &mut DayReport) -> bool {
        let year = month_date.year();
        let month = month_date.month();
        let key = format!("{year:04}-{month:02}");
        let league_id = self.user_league_id();
        let league_fixture_count = self
            .world
            .fixtures
            .iter()
            .filter(|fixture| {
                fixture.competition == crate::FixtureCompetition::League
                    && fixture.league_id == league_id
                    && fixture.date.year() == year
                    && fixture.date.month() == month
                    && fixture.result.is_some()
            })
            .count();
        let Some(league) = self.world.league(league_id).cloned() else {
            return false;
        };
        let month_stats = self.monthly_player_stats.remove(&key).unwrap_or_default();
        if league_fixture_count < 3 {
            return false;
        }

        let player_shortlist = self.monthly_player_shortlist(&month_stats, league_id);
        let player_of_month = player_shortlist.first().cloned();
        let (manager_of_month, manager_runner_up) =
            self.monthly_manager_ranking(league_id, year, month);
        if player_of_month.is_none() && manager_of_month.is_none() {
            return false;
        }
        let month_label = format!(
            "{} {}",
            GameDate::new(year, month, 1).map_or("", |date| date.month_name()),
            year
        );
        let awards = MonthlyAwards {
            season_start_year: self.season_start_year,
            year,
            month,
            month_label,
            league_id,
            league_name: league.name,
            player_of_month,
            player_shortlist,
            manager_of_month,
            manager_runner_up,
        };
        self.monthly_awards.push(awards.clone());

        if let Some(winner) = &awards.player_of_month {
            if let Some(player) = self
                .world
                .players
                .iter_mut()
                .find(|player| player.id == winner.player_id)
            {
                if player.club_id == Some(self.user_club_id) {
                    player.morale = player.morale.saturating_add(2).min(20);
                }
            }
            let season = self.season_label();
            self.add_player_honor(
                winner.player_id,
                PlayerCareerHonor {
                    season,
                    season_start_year: self.season_start_year,
                    kind: "player_of_month".to_string(),
                    label: format!(
                        "Player of the Month · {} · {}",
                        awards.month_label, winner.detail
                    ),
                    club_name: winner.club_name.clone(),
                },
            );
        }
        self.add_monthly_awards_inbox(&awards, report);
        true
    }

    fn monthly_player_shortlist(
        &self,
        month_stats: &BTreeMap<PlayerId, PlayerSeasonStats>,
        league_id: LeagueId,
    ) -> Vec<MonthlyPlayerAward> {
        const MIN_APPS: u16 = 2;
        const MAX_TIEBREAK: f64 = 0.05;
        const MIN_SPREAD: f64 = 0.01;
        let qualified: Vec<(PlayerId, PositionGroup, f64)> = month_stats
            .values()
            .filter(|stats| stats.apps >= MIN_APPS && stats.rating_count > 0)
            .filter_map(|stats| {
                let player = self.world.player(stats.player_id)?;
                let club_id = stats.club_id.or(player.club_id)?;
                let club = self.world.club(club_id)?;
                if club.league_id != league_id {
                    return None;
                }
                let rating = stats.average_rating();
                (rating > 0.0).then_some((stats.player_id, player.position.group(), rating))
            })
            .collect();
        if qualified.is_empty() {
            return Vec::new();
        }

        let mut group_stats: BTreeMap<PositionGroup, (f64, f64, u32)> = BTreeMap::new();
        let mut total = (0.0_f64, 0.0_f64, 0_u32);
        for (_, group, rating) in &qualified {
            let entry = group_stats.entry(*group).or_insert((0.0, 0.0, 0));
            entry.0 += rating;
            entry.1 += rating * rating;
            entry.2 = entry.2.saturating_add(1);
            total.0 += rating;
            total.1 += rating * rating;
            total.2 = total.2.saturating_add(1);
        }
        let mean_spread = |(sum, squares, count): (f64, f64, u32)| -> (f64, f64) {
            let n = f64::from(count.max(1));
            let mean = sum / n;
            let variance = (squares / n - mean * mean).max(0.0);
            (mean, variance.sqrt().max(MIN_SPREAD))
        };
        let overall = mean_spread(total);
        let baseline = |group: PositionGroup| -> (f64, f64) {
            match group_stats.get(&group) {
                Some(stats) if stats.2 >= 3 => mean_spread(*stats),
                _ => overall,
            }
        };

        let mut ranked: Vec<(f64, u32, PlayerId, MonthlyPlayerAward)> = qualified
            .into_iter()
            .filter_map(|(player_id, group, rating)| {
                let stats = month_stats.get(&player_id)?;
                let player = self.world.player(player_id)?;
                let (group_mean, group_spread) = baseline(group);
                let deviations = (rating - group_mean) / group_spread;
                let appearances = f64::from(stats.apps.max(1));
                let clean_sheets =
                    if matches!(group, PositionGroup::Goalkeeper | PositionGroup::Defence) {
                        stats.clean_sheets
                    } else {
                        0
                    };
                let contributions = f64::from(stats.goals)
                    + f64::from(stats.assists) * 0.6
                    + f64::from(clean_sheets) * 1.2;
                let tiebreak =
                    ((contributions / appearances).clamp(0.0, 1.25) * 0.04).min(MAX_TIEBREAK);
                let mut detail = format!(
                    "{:.2} avg · {:+.1}σ {} · {}g {}a",
                    rating,
                    deviations,
                    position_group_code(group),
                    stats.goals,
                    stats.assists
                );
                if matches!(group, PositionGroup::Goalkeeper | PositionGroup::Defence) {
                    detail.push_str(&format!(" · {}cs", stats.clean_sheets));
                }
                let club_id = stats.club_id.or(player.club_id);
                let club_name = club_id
                    .and_then(|club_id| self.world.club(club_id))
                    .map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
                Some((
                    deviations * 0.1 + tiebreak,
                    (contributions * 10.0).round() as u32,
                    player_id,
                    MonthlyPlayerAward {
                        player_id,
                        player_name: player.name.clone(),
                        club_id,
                        club_name,
                        detail,
                        goals: stats.goals,
                    },
                ))
            })
            .collect();
        ranked.sort_by(|first, second| {
            second
                .0
                .partial_cmp(&first.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| second.1.cmp(&first.1))
                .then_with(|| first.2.cmp(&second.2))
        });
        ranked.truncate(3);
        ranked.into_iter().map(|(_, _, _, award)| award).collect()
    }

    fn monthly_manager_ranking(
        &self,
        league_id: LeagueId,
        year: u16,
        month: u8,
    ) -> (Option<MonthlyManagerAward>, Option<MonthlyManagerAward>) {
        #[derive(Clone)]
        struct MonthLine {
            club_id: ClubId,
            played: u32,
            points: u32,
            goal_diff: i32,
            expected: f64,
        }
        let mut lines: BTreeMap<ClubId, MonthLine> = BTreeMap::new();
        for club in self.world.clubs_in_league(league_id) {
            lines.insert(
                club.id,
                MonthLine {
                    club_id: club.id,
                    played: 0,
                    points: 0,
                    goal_diff: 0,
                    expected: 0.0,
                },
            );
        }
        for fixture in &self.world.fixtures {
            if fixture.competition != crate::FixtureCompetition::League
                || fixture.league_id != league_id
                || fixture.date.year() != year
                || fixture.date.month() != month
            {
                continue;
            }
            let Some(result) = fixture.result else {
                continue;
            };
            let home_rep = self
                .world
                .club(fixture.home_club_id)
                .map_or(10, |club| club.reputation);
            let away_rep = self
                .world
                .club(fixture.away_club_id)
                .map_or(10, |club| club.reputation);
            let home_expected =
                (1.35 + (f64::from(home_rep) - f64::from(away_rep)) * 0.07).clamp(0.4, 2.6);
            let away_expected =
                (1.35 + (f64::from(away_rep) - f64::from(home_rep)) * 0.07).clamp(0.4, 2.6);
            let home_goals = i32::from(result.home_goals);
            let away_goals = i32::from(result.away_goals);
            if let Some(line) = lines.get_mut(&fixture.home_club_id) {
                line.played += 1;
                line.goal_diff += home_goals - away_goals;
                line.expected += home_expected;
                line.points += match home_goals.cmp(&away_goals) {
                    std::cmp::Ordering::Greater => 3,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Less => 0,
                };
            }
            if let Some(line) = lines.get_mut(&fixture.away_club_id) {
                line.played += 1;
                line.goal_diff += away_goals - home_goals;
                line.expected += away_expected;
                line.points += match away_goals.cmp(&home_goals) {
                    std::cmp::Ordering::Greater => 3,
                    std::cmp::Ordering::Equal => 1,
                    std::cmp::Ordering::Less => 0,
                };
            }
        }
        let mut ranked: Vec<(f64, f64, i32, ClubId, MonthlyManagerAward)> = lines
            .values()
            .filter(|line| line.played > 0)
            .map(|line| {
                let played = f64::from(line.played.max(1));
                let ppg = f64::from(line.points) / played;
                let over = f64::from(line.points) - line.expected;
                let score = ppg * 2.0 + (f64::from(line.goal_diff) / played) * 0.5 + over * 0.75;
                let club_name = self.club_name(line.club_id);
                (
                    score,
                    ppg,
                    line.goal_diff,
                    line.club_id,
                    MonthlyManagerAward {
                        club_id: line.club_id,
                        club_name,
                        detail: format!(
                            "{:.2} PPG · {:+} GD · {:+.1} xP",
                            ppg, line.goal_diff, over
                        ),
                    },
                )
            })
            .collect();
        ranked.sort_by(|first, second| {
            second
                .0
                .partial_cmp(&first.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    second
                        .1
                        .partial_cmp(&first.1)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| second.2.cmp(&first.2))
                .then_with(|| first.3.cmp(&second.3))
        });
        let winner = ranked.first().map(|(_, _, _, _, award)| award.clone());
        let runner_up = ranked.get(1).map(|(_, _, _, _, award)| award.clone());
        (winner, runner_up)
    }

    fn add_monthly_awards_inbox(&mut self, awards: &MonthlyAwards, report: &mut DayReport) {
        let mut body = Vec::new();
        let mut entities = Vec::new();
        if let Some(winner) = &awards.player_of_month {
            body.push(format!(
                "Player of the Month: {} ({}) — {}.",
                winner.player_name, winner.club_name, winner.detail
            ));
            entities.push(InboxEntity::player(
                winner.player_id,
                winner.player_name.clone(),
            ));
            if let Some(club_id) = winner.club_id {
                entities.push(InboxEntity::club(club_id, winner.club_name.clone()));
            }
        }
        let other_shortlist: Vec<&MonthlyPlayerAward> =
            awards.player_shortlist.iter().skip(1).collect();
        if !other_shortlist.is_empty() {
            let names = other_shortlist
                .iter()
                .map(|player| format!("{} ({})", player.player_name, player.club_name))
                .collect::<Vec<_>>()
                .join(", ");
            body.push(format!("Shortlist: {names}."));
            for player in &other_shortlist {
                if entities.len() >= MAX_INBOX_ENTITIES {
                    break;
                }
                entities.push(InboxEntity::player(
                    player.player_id,
                    player.player_name.clone(),
                ));
                if let Some(club_id) = player.club_id {
                    if entities.len() < MAX_INBOX_ENTITIES
                        && !entities.iter().any(|entity| {
                            entity.kind == crate::EntityKind::Club && entity.id == club_id
                        })
                    {
                        entities.push(InboxEntity::club(club_id, player.club_name.clone()));
                    }
                }
            }
        }
        if let Some(manager) = &awards.manager_of_month {
            let mut line = format!(
                "Manager of the Month: {} — {}.",
                manager.club_name, manager.detail
            );
            if let Some(runner_up) = &awards.manager_runner_up {
                line.push_str(&format!(" Runner-up: {}.", runner_up.club_name));
            }
            body.push(line);
            if entities.len() < MAX_INBOX_ENTITIES {
                entities.push(InboxEntity::club(
                    manager.club_id,
                    manager.club_name.clone(),
                ));
            }
            if let Some(runner_up) = &awards.manager_runner_up {
                if entities.len() < MAX_INBOX_ENTITIES {
                    entities.push(InboxEntity::club(
                        runner_up.club_id,
                        runner_up.club_name.clone(),
                    ));
                }
            }
        }
        entities.truncate(MAX_INBOX_ENTITIES);
        self.push_inbox(
            report,
            InboxKind::MonthlyAwards,
            format!("Monthly awards — {}", awards.month_label),
            body,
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
        let assistant = self.staff_rating(self.user_club_id, StaffRole::AssistantManager);
        let insight = if assistant >= 15 {
            Some(format!(
                "Assistant's note: the group is sharp; {assistant}/20 coaching is lifting recovery."
            ))
        } else if self.user_club().balance < 0 {
            Some("Assistant's note: the balance is negative. Cut wages or sell before the board acts.".to_string())
        } else {
            None
        };
        let mut body = vec![first, mood];
        if let Some(insight) = insight {
            body.push(insight);
        }
        self.push_inbox(
            report,
            InboxKind::BoardUpdate,
            format!("Board update — {month_label}"),
            body,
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

    fn add_record_changes(&mut self, changes: &[ClubRecordChange], report: &mut DayReport) {
        for change in changes {
            if change.club_id != self.user_club_id {
                continue;
            }
            let record_line = format!("{} — {}", change.headline, change.detail);
            if !self.season_record_breaks.contains(&record_line) {
                self.season_record_breaks.push(record_line);
            }
            let club_name = self.club_name(change.club_id);
            let headline = format!("Club record — {club_name}: {}", change.headline);
            let mut entities = vec![InboxEntity::club(change.club_id, club_name)];
            if let Some(player_id) = change.player_id {
                if self.world.player(player_id).is_some() {
                    let name = change
                        .player_name
                        .clone()
                        .unwrap_or_else(|| self.player_name(player_id));
                    entities.push(InboxEntity::player(player_id, name));
                }
            }
            if let Some(opponent_id) = change.opponent_club_id {
                if self.world.club(opponent_id).is_some() {
                    let name = change
                        .opponent_name
                        .clone()
                        .unwrap_or_else(|| self.club_name(opponent_id));
                    entities.push(InboxEntity::club(opponent_id, name));
                }
            }
            if let Some(fixture_id) = change.fixture_id {
                entities.push(InboxEntity::match_item(fixture_id, "Match report"));
            }
            entities.truncate(6);
            self.push_inbox(
                report,
                InboxKind::ClubRecord,
                headline,
                vec![change.detail.clone(), change.context.clone()],
                entities,
            );
        }
    }

    fn add_match_milestones(
        &mut self,
        milestones: &[PlayerMilestone],
        summary: &MatchSummary,
        report: &mut DayReport,
    ) {
        let user_milestones: Vec<&PlayerMilestone> = milestones
            .iter()
            .filter(|milestone| milestone.club_id == self.user_club_id)
            .collect();
        if user_milestones.is_empty() {
            return;
        }
        let mut body = Vec::new();
        let debuts: Vec<&str> = user_milestones
            .iter()
            .filter(|milestone| milestone.kind == PlayerMilestoneKind::SeniorDebut)
            .map(|milestone| milestone.player_name.as_str())
            .collect();
        if !debuts.is_empty() {
            body.push(format!("Senior debuts: {}.", debuts.join(", ")));
        }
        let others: Vec<String> = user_milestones
            .iter()
            .filter(|milestone| milestone.kind != PlayerMilestoneKind::SeniorDebut)
            .map(|milestone| format!("{}: {}", milestone.player_name, milestone.label))
            .collect();
        if !others.is_empty() {
            body.push(others.join(" · "));
        }
        if body.is_empty() {
            return;
        }
        let club_name = self.user_club().name.clone();
        let mut entities = vec![
            InboxEntity::match_item(summary.fixture_id, summary.scoreline()),
            InboxEntity::club(self.user_club_id, club_name),
        ];
        let mut seen_players = HashSet::new();
        for milestone in &user_milestones {
            if entities.len() >= MAX_INBOX_ENTITIES {
                break;
            }
            if seen_players.insert(milestone.player_id)
                && self.world.player(milestone.player_id).is_some()
            {
                entities.push(InboxEntity::player(
                    milestone.player_id,
                    milestone.player_name.clone(),
                ));
            }
        }
        self.push_inbox(
            report,
            InboxKind::MatchMilestones,
            format!("Match milestones — {}", summary.scoreline()),
            body,
            entities,
        );
    }

    fn maybe_push_matchday_preview(&mut self, report: &mut DayReport) {
        let Some(fixture) = self.pending_user_fixture().cloned() else {
            return;
        };
        if self.last_matchday_preview_fixture == Some(fixture.id) {
            return;
        }
        self.last_matchday_preview_fixture = Some(fixture.id);
        let home_name = self.club_name(fixture.home_club_id);
        let away_name = self.club_name(fixture.away_club_id);
        let venue = self.world.club(fixture.home_club_id).map_or_else(
            || "Home ground".to_string(),
            |club| club.stadium.name.clone(),
        );
        let competition = self.fixture_competition_label(&fixture);
        let stakes = match_stakes(self, &fixture);
        let first_line = if stakes.is_empty() {
            "No special table stake — three points are on the line.".to_string()
        } else {
            let labels = stakes
                .iter()
                .take(2)
                .map(|stake| stake.label.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            format!("{labels}: {}", stakes[0].note)
        };
        let second_line = format!("{competition} · {} · {}.", fixture.date, venue);
        self.push_inbox(
            report,
            InboxKind::MatchdayPreview,
            format!(
                "Matchday {}: {} v {}",
                fixture.matchday, home_name, away_name
            ),
            vec![first_line, second_line],
            vec![
                InboxEntity::club(fixture.home_club_id, home_name),
                InboxEntity::club(fixture.away_club_id, away_name),
                InboxEntity::match_item(fixture.id, "Match preview"),
            ],
        );
    }

    // ----- Season rollover -------------------------------------------------

    fn should_rollover_season(&self) -> bool {
        self.date.month() == 7
            && self.date.day() == 1
            && self.date.year() == self.season_start_year.saturating_add(1)
    }

    fn record_season_rollover_records(&mut self, season_label: &str, report: &mut DayReport) {
        let table_rows: Vec<(ClubId, u8, u16)> = self
            .tables
            .iter()
            .flat_map(|(league_id, table)| {
                let tier = self
                    .world
                    .league(*league_id)
                    .map_or(0, |league| league.tier);
                table
                    .rows
                    .iter()
                    .map(move |row| (row.club_id, tier, row.position))
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut changes = Vec::new();
        for (club_id, tier, position) in table_rows {
            let record = self.club_records.entry(club_id).or_default();
            if position == 1 {
                record.add_league_title();
            }
            if let Some(change) = record.record_league_finish(club_id, tier, position, season_label)
            {
                changes.push(change);
            }
        }
        let season = self.season_start_year;
        let domestic_winners: Vec<ClubId> = self
            .cups
            .domestic
            .iter()
            .filter(|cup| cup.season_start_year == season)
            .filter_map(|cup| cup.winner)
            .collect();
        for club_id in domestic_winners {
            self.club_records
                .entry(club_id)
                .or_default()
                .add_domestic_cup();
        }
        if let Some(winner) = self
            .cups
            .continental
            .as_ref()
            .filter(|cup| cup.season_start_year == season)
            .and_then(|cup| cup.winner)
        {
            self.club_records
                .entry(winner)
                .or_default()
                .add_continental_cup();
        }
        self.add_record_changes(&changes, report);
    }

    fn rollover_season(&mut self, report: &mut DayReport) -> Result<(), CareerError> {
        let old_season = self.season_start_year;
        let summary = self.build_season_summary();
        let season_had_matches = summary.matches > 0;
        self.finalize_player_career_history(&summary);
        if season_had_matches {
            if let Some(captain_id) = self.user_club().captain_id {
                let club_id = self.user_club_id;
                let count = self
                    .club_captain_seasons
                    .entry(club_id)
                    .or_default()
                    .entry(captain_id)
                    .or_insert(0);
                *count = count.saturating_add(1);
            }
        }
        let mut chapter_outcome = crate::board_chapter::ChapterOutcome::default();
        if summary.matches > 0 {
            self.add_season_review(&summary, report);
            self.add_season_awards(&summary.awards, report);
            self.archive_season_identity(&summary, report);
            self.record_season_rollover_records(&summary.season_label, report);
            chapter_outcome = self.evaluate_board_chapter_at_rollover(&summary, report);
            let wrapped = self.build_season_wrapped_summary(&summary);
            self.season_wrapped_summaries.push(wrapped);
        }
        if chapter_outcome.completed {
            if let Some(record) = self.completed_chapters.last().cloned() {
                self.apply_board_chapter_completion_reward(record.kind, &record, report);
                let readout = self.chapter_readout();
                if let Some(wrapped) = self.season_wrapped_summaries.last_mut() {
                    wrapped.manager_reputation = self.manager_reputation;
                    wrapped.board_confidence = self.board_confidence.score;
                    wrapped.chapter_readout = readout;
                }
            }
        } else if chapter_outcome.finished {
            if let Some(record) = self.completed_chapters.last().cloned() {
                let club_name = self.user_club().name.clone();
                self.push_inbox(
                    report,
                    InboxKind::BoardUpdate,
                    format!("Chapter review — {}", record.title),
                    vec![
                        format!("Target missed: {}.", record.target_summary),
                        format!(
                            "Progress finished at {}%. The board has reset the chapter menu.",
                            record.progress_pct
                        ),
                    ],
                    vec![InboxEntity::club(self.user_club_id, club_name)],
                );
            }
        }
        let old_tables = self.tables.clone();
        let relegated_clubs = crate::managers::relegated_clubs_from_tables(self, &old_tables);
        self.league_tactical_shifts.clear();
        if season_had_matches {
            self.record_league_meta_snapshots(&old_tables, old_season);
        }
        self.run_rollover_manager_lifecycle(&old_tables, &relegated_clubs, report);

        // End-of-season revenue is paid against the table that just finished,
        // then the economy snapshot records post-revenue balances. That is the
        // number a club actually carries into the summer.
        self.pay_season_revenue(report);
        self.update_nation_coefficients_and_dynamics(old_season);
        // AI boards spend part of their summer surplus before the economy
        // snapshot, so the soak sees the cash sink rather than a paper reserve.
        self.run_ai_facility_investment();
        let economy = self.capture_economy_report(&summary.season_label);
        if summary.matches > 0 {
            self.season_summaries.push(summary);
            self.economy_reports.push(economy);
        }
        self.return_expired_loans(report);
        let old_tiers: HashMap<ClubId, u8> = self
            .world
            .clubs
            .iter()
            .filter_map(|club| {
                self.world
                    .league(club.league_id)
                    .map(|league| (club.id, league.tier))
            })
            .collect();
        let user_tier_before_promotion = self.user_league().tier;
        self.apply_promotion_relegation(report);
        let promoted_this_rollover = self.user_league().tier < user_tier_before_promotion;
        if season_had_matches {
            self.run_tactical_contagion(&old_tables, old_season, report);
            self.drift_club_fanbases(&old_tiers);
        }
        self.snapshot_attribute_baselines_before_development();
        self.apply_mentoring_trait_inheritance();
        self.age_and_develop_players();
        let club_retirements = self.retire_players(report);
        self.promote_ai_academy_prospects();
        self.process_academy_graduates(report);
        self.season_start_year = self.season_start_year.saturating_add(1);
        self.world.season_start_year = self.season_start_year;
        self.execute_pending_transfers(report)?;
        self.prepare_new_season_finance(report);
        self.refresh_contracts();
        let next_year = self.season_start_year;
        let quality: HashMap<ClubId, f64> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                let facilities = self
                    .world
                    .facilities_of_club(club.id)
                    .cloned()
                    .unwrap_or_else(|| {
                        crate::operations::default_club_facilities(club.id, club.reputation)
                    });
                let head = self.world.staff_rating(club.id, StaffRole::HeadOfYouth);
                let effective_youth =
                    crate::charter::effective_youth_level(club, facilities.youth_level);
                let nation_regen = self
                    .world
                    .nation(club.nation_id)
                    .map_or(10, |nation| nation.regen_quality.max(1));
                let baseline_regen = self
                    .nation_dynamics
                    .get(&club.nation_id)
                    .map_or(nation_regen, |state| state.baseline_regen_quality.max(1));
                let quality = youth_development_factor(effective_youth, head)
                    * crate::charter::youth_intake_quality_multiplier(club)
                    * crate::world_dynamics::nation_regen_quality_multiplier(
                        nation_regen,
                        baseline_regen,
                    );
                (club.id, quality)
            })
            .collect();
        let intake_target = self
            .world
            .clubs
            .len()
            .saturating_mul(2)
            .saturating_add(club_retirements);
        crate::generator::generate_youth_intake_with_legacy(
            &mut self.world,
            &mut self.rng,
            next_year,
            intake_target,
            &quality,
            &mut self.legacy_player_names,
        );
        crate::generator::generate_free_agents_with_legacy(
            &mut self.world,
            &mut self.rng,
            next_year,
            24,
            &mut self.legacy_player_names,
        );
        self.trim_squads(report);
        self.trim_ai_academies();
        self.ensure_roster_minimums();
        ensure_world_personality(&mut self.world);
        self.generate_next_season_fixtures()?;
        crate::cup::generate_cups_for_season(self, self.season_start_year);
        self.tick_federation_directive(report);
        self.push_tactical_trend_note(report);
        self.ensure_attribute_baselines();
        let season_label = self.season_label();
        self.tables = build_tables(&self.world, &season_label);
        self.player_stats.clear();
        self.monthly_player_stats.clear();
        self.match_details.clear();
        self.match_identity_pulses.clear();
        self.season_style.clear();
        self.legacy_season_style.clear();
        self.identity_midseason_checked = false;
        self.academy_stats.clear();
        self.academy_matches_by_club.clear();
        self.academy_goals_by_club.clear();
        self.club_season_stats.clear();
        self.season_facility_investment = 0;
        self.season_facility_upkeep = 0;
        self.season_matches = 0;
        self.season_goals = 0;
        self.season_home_wins = 0;
        self.season_draws = 0;
        self.season_away_wins = 0;
        self.transfer_list.clear();
        self.fire_sale_listings.clear();
        self.season_record_breaks.clear();
        self.loan_list.clear();
        self.loan_offers.clear();
        self.loan_option_prompted.clear();
        self.loan_option_declined.clear();
        self.pending_transfers
            .retain(|pending| pending.effective_date > self.date);
        self.season_transfer_listed.clear();
        self.season_listed_moved.clear();
        self.mentoring_progress.clear();
        self.mentoring_season_gains.clear();
        self.mentor_assignments.clear();
        for player in &mut self.world.players {
            player.fitness = player.fitness.max(90);
            player.form = 10;
        }
        self.transfer_offers
            .retain(|offer| offer.is_active_on(self.date));
        let _ = crate::world_events::run_offseason_world_events(
            self,
            old_season,
            &old_tables,
            &relegated_clubs,
            report,
        );
        let _ = self.maybe_trigger_economic_weather(report);
        self.generate_summer_job_offers(old_season, report);
        self.ensure_attribute_baselines();
        let season_two = self.season_start_year == self.initial_season_start_year.saturating_add(1);
        if (chapter_outcome.finished || promoted_this_rollover || season_two)
            && self.active_chapter.is_none()
            && self.pending_board_chapters.is_empty()
        {
            self.offer_board_chapters(report, false);
        }
        report.season_changed = true;
        Ok(())
    }

    // ----- Player career history, honors, and club match stats -----------

    fn club_league_details(&self, club_id: Option<ClubId>) -> (String, Option<LeagueId>, String) {
        let Some(club) = club_id.and_then(|club_id| self.world.club(club_id)) else {
            return ("Free agent".to_string(), None, "—".to_string());
        };
        let league_name = self
            .world
            .league(club.league_id)
            .map_or_else(|| "—".to_string(), |league| league.name.clone());
        (club.name.clone(), Some(club.league_id), league_name)
    }

    fn career_transfer_fee_for(&self, player_id: PlayerId, club_id: ClubId) -> Option<i64> {
        self.transfer_history
            .iter()
            .rev()
            .find(|record| {
                record.player_id == player_id
                    && record.season_start_year == self.season_start_year
                    && record.to_club_id == club_id
                    && record.date <= self.date
            })
            .map(|record| record.fee)
    }

    fn synthesize_current_career_row(&self, player_id: PlayerId) -> PlayerCareerSeason {
        let stats = self.player_stats.get(&player_id);
        let club_id = stats.and_then(|stats| stats.club_id).or_else(|| {
            self.world
                .player(player_id)
                .and_then(|player| player.club_id)
        });
        let (club_name, league_id, league_name) = self.club_league_details(club_id);
        let mut row = PlayerCareerSeason::new(
            self.season_label(),
            self.season_start_year,
            club_id,
            club_name,
            league_id,
            league_name,
            None,
        );
        if let Some(stats) = stats {
            row.apps = stats.apps;
            row.starts = stats.starts;
            row.minutes = stats.minutes;
            row.goals = stats.goals;
            row.assists = stats.assists;
            row.clean_sheets = stats.clean_sheets;
            row.avg_rating = stats.average_rating();
        }
        row
    }

    /// Existing saves predate stints. Seed one active row per player from the
    /// current season stats before the next match or rollover updates them.
    fn ensure_player_season_stints(&mut self) {
        let season_start_year = self.season_start_year;
        let season_label = self.season_label();
        let mut missing: Vec<PlayerId> = Vec::new();
        for stats in self.player_stats.values() {
            if stats.apps == 0 {
                continue;
            }
            let has_current = self
                .player_season_stints
                .get(&stats.player_id)
                .is_some_and(|rows| {
                    rows.iter()
                        .any(|row| row.season_start_year == season_start_year)
                });
            if !has_current {
                missing.push(stats.player_id);
            }
        }
        for player_id in missing {
            let Some(stats) = self.player_stats.get(&player_id).cloned() else {
                continue;
            };
            let (club_name, league_id, league_name) = self.club_league_details(stats.club_id);
            let mut row = PlayerCareerSeason::new(
                season_label.clone(),
                season_start_year,
                stats.club_id,
                club_name,
                league_id,
                league_name,
                None,
            );
            row.apps = stats.apps;
            row.starts = stats.starts;
            row.minutes = stats.minutes;
            row.goals = stats.goals;
            row.assists = stats.assists;
            row.clean_sheets = stats.clean_sheets;
            row.avg_rating = stats.average_rating();
            self.player_season_stints
                .entry(player_id)
                .or_default()
                .push(row);
        }
    }

    fn record_player_stint_match(&mut self, rating: &PlayerMatchRating) {
        let season_start_year = self.season_start_year;
        let season_label = self.season_label();
        let (club_name, league_id, league_name) = self.club_league_details(Some(rating.club_id));
        let transfer_fee = self.career_transfer_fee_for(rating.player_id, rating.club_id);
        let stints = self
            .player_season_stints
            .entry(rating.player_id)
            .or_default();
        let same_as_last = stints.last().is_some_and(|row| {
            row.season_start_year == season_start_year && row.club_id == Some(rating.club_id)
        });
        if !same_as_last {
            stints.push(PlayerCareerSeason::new(
                season_label,
                season_start_year,
                Some(rating.club_id),
                club_name,
                league_id,
                league_name,
                transfer_fee,
            ));
        }
        let row = stints.last_mut().expect("stint was just ensured");
        let previous_apps = row.apps;
        row.apps = row.apps.saturating_add(1);
        if rating.started {
            row.starts = row.starts.saturating_add(1);
        }
        row.minutes = row.minutes.saturating_add(rating.minutes);
        row.goals = row.goals.saturating_add(rating.goals);
        row.assists = row.assists.saturating_add(rating.assists);
        if rating.conceded == 0 {
            row.clean_sheets = row.clean_sheets.saturating_add(1);
        }
        let weighted = row.avg_rating * f64::from(previous_apps) + rating.rating;
        row.avg_rating = weighted / f64::from(row.apps.max(1));
    }

    pub(crate) fn record_player_transfer_stint(
        &mut self,
        player_id: PlayerId,
        to_club_id: ClubId,
        fee: i64,
    ) {
        self.ensure_player_season_stints();
        let season_start_year = self.season_start_year;
        let season_label = self.season_label();
        let has_current = self
            .player_season_stints
            .get(&player_id)
            .is_some_and(|rows| {
                rows.iter()
                    .any(|row| row.season_start_year == season_start_year)
            });
        if !has_current {
            return;
        }
        let (club_name, league_id, league_name) = self.club_league_details(Some(to_club_id));
        let rows = self.player_season_stints.entry(player_id).or_default();
        if rows.last().is_some_and(|row| {
            row.season_start_year == season_start_year && row.club_id == Some(to_club_id)
        }) {
            return;
        }
        rows.push(PlayerCareerSeason::new(
            season_label,
            season_start_year,
            Some(to_club_id),
            club_name,
            league_id,
            league_name,
            Some(fee),
        ));
    }

    fn add_player_honor(&mut self, player_id: PlayerId, honor: PlayerCareerHonor) {
        let honors = self.player_honors.entry(player_id).or_default();
        let duplicate = honors.iter().any(|existing| {
            existing.season_start_year == honor.season_start_year
                && existing.kind == honor.kind
                && existing.label == honor.label
        });
        if !duplicate {
            honors.push(honor);
        }
    }

    fn finalize_player_career_history(&mut self, summary: &SeasonSummary) {
        self.ensure_player_season_stints();
        let season_start_year = self.season_start_year;
        let season_label = self.season_label();
        let player_ids: Vec<PlayerId> = self.player_season_stints.keys().copied().collect();
        for player_id in player_ids {
            let Some(mut rows) = self.player_season_stints.remove(&player_id) else {
                continue;
            };
            rows.retain(|row| row.apps > 0 || row.minutes > 0 || row.transfer_fee.is_some());
            if rows.is_empty() {
                continue;
            }
            let existing = self
                .player_career_history
                .get(&player_id)
                .cloned()
                .unwrap_or_default();
            let mut current_by_club: BTreeMap<Option<ClubId>, (u16, String)> = BTreeMap::new();
            for row in &rows {
                let entry = current_by_club
                    .entry(row.club_id)
                    .or_insert_with(|| (0, row.club_name.clone()));
                entry.0 = entry.0.saturating_add(row.apps);
            }
            let mut milestones = Vec::new();
            for (club_id, (apps_added, club_name)) in current_by_club {
                if apps_added == 0 {
                    continue;
                }
                let before = existing
                    .iter()
                    .filter(|row| row.club_id == club_id)
                    .fold(0u16, |total, row| total.saturating_add(row.apps));
                let after = before.saturating_add(apps_added);
                for threshold in [50u16, 100, 200, 300] {
                    if before < threshold && after >= threshold {
                        milestones.push(PlayerCareerHonor {
                            season: season_label.clone(),
                            season_start_year,
                            kind: "appearance_milestone".to_string(),
                            label: format!("{threshold} appearances for {club_name}"),
                            club_name: club_name.clone(),
                        });
                    }
                }
            }
            self.player_career_history
                .entry(player_id)
                .or_default()
                .extend(rows);
            for honor in milestones {
                self.add_player_honor(player_id, honor);
            }
        }

        // League titles go to players who appeared for the champions this season.
        let champions: Vec<(ClubId, String, String)> = self
            .tables
            .iter()
            .filter_map(|(league_id, table)| {
                let row = table.rows.iter().find(|row| row.position == 1)?;
                let league_name = self
                    .world
                    .league(*league_id)
                    .map_or_else(|| table.league_name.clone(), |league| league.name.clone());
                Some((row.club_id, row.club_name.clone(), league_name))
            })
            .collect();
        for (club_id, club_name, league_name) in champions {
            let winners: Vec<PlayerId> = self
                .player_career_history
                .iter()
                .filter_map(|(player_id, rows)| {
                    rows.iter()
                        .any(|row| {
                            row.season_start_year == season_start_year
                                && row.club_id == Some(club_id)
                                && row.apps > 0
                        })
                        .then_some(*player_id)
                })
                .collect();
            for player_id in winners {
                self.add_player_honor(
                    player_id,
                    PlayerCareerHonor {
                        season: season_label.clone(),
                        season_start_year,
                        kind: "league_title".to_string(),
                        label: format!("League Title · {league_name}"),
                        club_name: club_name.clone(),
                    },
                );
            }
        }
        if let Some(winner) = &summary.awards.golden_boot {
            self.add_player_honor(
                winner.id,
                PlayerCareerHonor {
                    season: season_label.clone(),
                    season_start_year,
                    kind: "golden_boot".to_string(),
                    label: format!("Golden Boot · {}", winner.detail),
                    club_name: winner.club_name.clone(),
                },
            );
        }
        if let Some(winner) = &summary.awards.player_of_season {
            self.add_player_honor(
                winner.id,
                PlayerCareerHonor {
                    season: season_label.clone(),
                    season_start_year,
                    kind: "player_of_season".to_string(),
                    label: format!("Player of the Season · {}", winner.detail),
                    club_name: winner.club_name.clone(),
                },
            );
        }
    }

    fn record_club_match_stats(
        &mut self,
        played: &PlayedFixture,
        home_alignment: u8,
        away_alignment: u8,
        home_attendance: u32,
    ) {
        if played.fixture_id != 0
            && self
                .world
                .fixtures
                .iter()
                .find(|fixture| fixture.id == played.fixture_id)
                .is_some_and(Fixture::is_cup)
        {
            return;
        }
        let home_club = self.world.club(played.home_club_id).cloned();
        let away_club = self.world.club(played.away_club_id).cloned();
        let home_possession = played.report.stats.home_possession_percent();
        let away_possession = 100.0 - home_possession;
        if let Some(club) = &home_club {
            let attendance = home_attendance.min(club.stadium.capacity);
            self.club_season_stats
                .entry(club.id)
                .or_insert_with(|| ClubSeasonStats::new(club.id))
                .record_match(
                    &played.report.stats.home,
                    f64::from(home_possession),
                    played.report.home_goals,
                    played.report.away_goals,
                    true,
                    Some((u64::from(attendance), u64::from(club.stadium.capacity))),
                    home_alignment,
                );
        }
        if let Some(club) = &away_club {
            self.club_season_stats
                .entry(club.id)
                .or_insert_with(|| ClubSeasonStats::new(club.id))
                .record_match(
                    &played.report.stats.away,
                    f64::from(away_possession),
                    played.report.away_goals,
                    played.report.home_goals,
                    false,
                    None,
                    away_alignment,
                );
        }
    }

    /// Fold one completed match into club records, cumulative player totals,
    /// and managed-club milestones. Returns inbox-ready changes and milestones.
    fn record_club_memory_match(
        &mut self,
        played: &PlayedFixture,
        ratings: &[PlayerMatchRating],
        fixture: &Fixture,
    ) -> (Vec<PlayerMilestone>, Vec<ClubRecordChange>) {
        let season_start_year = self.season_start_year;
        let season_label = self.season_label();
        let user_club_id = self.user_club_id;
        let names: HashMap<PlayerId, String> = ratings
            .iter()
            .map(|rating| (rating.player_id, self.player_name(rating.player_id)))
            .collect();
        let competition = self.fixture_competition_label(fixture);
        let home_name = self.club_name(played.home_club_id);
        let away_name = self.club_name(played.away_club_id);

        let mut milestones = Vec::new();
        let mut record_changes = Vec::new();
        for rating in ratings {
            if rating.minutes == 0 {
                continue;
            }
            let name = names
                .get(&rating.player_id)
                .cloned()
                .unwrap_or_else(|| format!("Player {}", rating.player_id));
            let (old_apps, old_goals, new_apps, new_goals) = {
                let players = self.player_club_totals.entry(rating.club_id).or_default();
                let entry = players
                    .entry(rating.player_id)
                    .or_insert_with(|| PlayerClubTotal {
                        player_id: rating.player_id,
                        player_name: name.clone(),
                        apps: 0,
                        goals: 0,
                    });
                let old_apps = entry.apps;
                let old_goals = entry.goals;
                entry.player_name = name.clone();
                entry.apps = old_apps.saturating_add(1);
                entry.goals = old_goals.saturating_add(u32::from(rating.goals));
                (old_apps, old_goals, entry.apps, entry.goals)
            };
            if rating.club_id == user_club_id {
                milestones.extend(detect_player_milestones(
                    rating.player_id,
                    &name,
                    rating.club_id,
                    old_apps,
                    old_goals,
                    new_apps,
                    new_goals,
                    rating.goals,
                ));
            }
            let season_goals = self
                .player_season_stints
                .get(&rating.player_id)
                .and_then(|rows| {
                    rows.iter()
                        .rev()
                        .find(|row| {
                            row.season_start_year == season_start_year
                                && row.club_id == Some(rating.club_id)
                        })
                        .map(|row| u32::from(row.goals))
                })
                .or_else(|| {
                    self.player_stats
                        .get(&rating.player_id)
                        .filter(|stats| stats.club_id == Some(rating.club_id))
                        .map(|stats| u32::from(stats.goals))
                });
            let mut changes = Vec::new();
            {
                let record = self.club_records.entry(rating.club_id).or_default();
                if let Some(change) =
                    record.record_appearance(rating.club_id, rating.player_id, &name, new_apps)
                {
                    changes.push(change);
                }
                if let Some(change) =
                    record.record_goal_total(rating.club_id, rating.player_id, &name, new_goals)
                {
                    changes.push(change);
                }
                if let Some(season_goals) = season_goals {
                    if let Some(change) = record.record_season_goals(
                        rating.club_id,
                        rating.player_id,
                        &name,
                        season_goals,
                        &season_label,
                    ) {
                        changes.push(change);
                    }
                }
            }
            if rating.club_id == user_club_id {
                for mut change in changes {
                    change.fixture_id = Some(played.fixture_id);
                    record_changes.push(change);
                }
            }
        }

        let home_changes = self
            .club_records
            .entry(played.home_club_id)
            .or_default()
            .record_match_result(
                played.home_club_id,
                played.away_club_id,
                &away_name,
                played.report.home_goals,
                played.report.away_goals,
                &competition,
                fixture.date,
                Some(played.fixture_id),
            );
        if played.home_club_id == user_club_id {
            record_changes.extend(home_changes);
        }
        let away_changes = self
            .club_records
            .entry(played.away_club_id)
            .or_default()
            .record_match_result(
                played.away_club_id,
                played.home_club_id,
                &home_name,
                played.report.away_goals,
                played.report.home_goals,
                &competition,
                fixture.date,
                Some(played.fixture_id),
            );
        if played.away_club_id == user_club_id {
            record_changes.extend(away_changes);
        }
        (milestones, record_changes)
    }

    /// Complete career history for one player, including the active stints or a
    /// synthesized current-season row for saves written before history existed.
    pub fn player_career_history_for(&self, player_id: PlayerId) -> Vec<PlayerCareerSeason> {
        let mut rows = self
            .player_career_history
            .get(&player_id)
            .cloned()
            .unwrap_or_default();
        let has_current = rows
            .iter()
            .any(|row| row.season_start_year == self.season_start_year);
        if !has_current {
            let stints = self.player_season_stints.get(&player_id);
            match stints.filter(|stints| !stints.is_empty()) {
                Some(stints) => rows.extend(stints.clone()),
                None => rows.push(self.synthesize_current_career_row(player_id)),
            }
        }
        rows.sort_by_key(|row| row.season_start_year);
        rows
    }

    pub fn player_honors_for(&self, player_id: PlayerId) -> &[PlayerCareerHonor] {
        self.player_honors
            .get(&player_id)
            .map_or(&[], Vec::as_slice)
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
            awards: self.build_season_awards(),
        }
    }

    fn build_season_awards(&self) -> SeasonAwards {
        let golden_boot = self
            .top_scorers(1)
            .into_iter()
            .next()
            .map(|scorer| AwardWinner {
                id: scorer.player_id,
                name: scorer.player_name.clone(),
                club_name: scorer.club_name.clone(),
                detail: format!("{} goals", scorer.goals),
                goals: scorer.goals,
            });

        SeasonAwards {
            golden_boot,
            player_of_season: self.player_of_season_award(),
            manager_of_season: self.manager_of_season_award(),
        }
    }

    /// Player of the Season: the best average match rating, measured against
    /// the player's positional peers.
    ///
    /// Match ratings reward goals far more than clean sheets or tackles, so a
    /// raw average-rating table is a striker table: across ten soak seasons the
    /// best striker averages about 7.4 while the best keeper averages about
    /// 6.6. The award instead ranks players by how many standard deviations
    /// their average rating sits above the norm for their position group, which
    /// keeps the average rating as the primary signal while letting keepers,
    /// defenders, and midfielders win it on merit. Goals, assists, and clean
    /// sheets only nudge near-ties: the bonus is capped at 0.05 rating points,
    /// or half a standard deviation.
    fn player_of_season_award(&self) -> Option<AwardWinner> {
        const MIN_APPS: u16 = 25;
        const MAX_TIEBREAK: f64 = 0.05;
        const MIN_SPREAD: f64 = 0.01;
        let qualified: Vec<(PlayerId, PositionGroup, f64)> = self
            .player_stats
            .values()
            .filter(|stats| stats.apps >= MIN_APPS && stats.rating_count > 0)
            .filter_map(|stats| {
                let player = self.world.player(stats.player_id)?;
                let rating = stats.average_rating();
                (rating > 0.0).then_some((stats.player_id, player.position.group(), rating))
            })
            .collect();
        if qualified.is_empty() {
            return None;
        }

        // Sum, sum of squares, count: enough for a mean and population spread.
        let mut group_stats: BTreeMap<PositionGroup, (f64, f64, u32)> = BTreeMap::new();
        let mut total = (0.0_f64, 0.0_f64, 0_u32);
        for (_, group, rating) in &qualified {
            let entry = group_stats.entry(*group).or_insert((0.0, 0.0, 0));
            entry.0 += rating;
            entry.1 += rating * rating;
            entry.2 = entry.2.saturating_add(1);
            total.0 += rating;
            total.1 += rating * rating;
            total.2 = total.2.saturating_add(1);
        }
        let mean_spread = |(sum, squares, count): (f64, f64, u32)| -> (f64, f64) {
            let n = f64::from(count.max(1));
            let mean = sum / n;
            let variance = (squares / n - mean * mean).max(0.0);
            (mean, variance.sqrt().max(MIN_SPREAD))
        };
        let overall = mean_spread(total);
        let baseline = |group: PositionGroup| -> (f64, f64) {
            match group_stats.get(&group) {
                Some(stats) if stats.2 >= 3 => mean_spread(*stats),
                _ => overall,
            }
        };

        qualified
            .into_iter()
            .filter_map(|(player_id, group, rating)| {
                let stats = self.player_stats.get(&player_id)?;
                let player = self.world.player(player_id)?;
                let (group_mean, group_spread) = baseline(group);
                let deviations = (rating - group_mean) / group_spread;
                let appearances = f64::from(stats.apps.max(1));
                let clean_sheets =
                    if matches!(group, PositionGroup::Goalkeeper | PositionGroup::Defence) {
                        stats.clean_sheets
                    } else {
                        0
                    };
                let contributions = f64::from(stats.goals)
                    + f64::from(stats.assists) * 0.6
                    + f64::from(clean_sheets) * 1.2;
                let tiebreak =
                    ((contributions / appearances).clamp(0.0, 1.25) * 0.04).min(MAX_TIEBREAK);
                let mut detail = format!(
                    "{:.2} avg · {:+.1}σ {} · {}g {}a",
                    rating,
                    deviations,
                    position_group_code(group),
                    stats.goals,
                    stats.assists
                );
                if matches!(group, PositionGroup::Goalkeeper | PositionGroup::Defence) {
                    detail.push_str(&format!(" · {}cs", stats.clean_sheets));
                }
                let club_name = stats
                    .club_id
                    .and_then(|club_id| self.world.club(club_id))
                    .map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
                Some((
                    deviations * 0.1 + tiebreak,
                    (contributions * 10.0).round() as u32,
                    player_id,
                    AwardWinner {
                        id: player_id,
                        name: player.name.clone(),
                        club_name,
                        detail,
                        goals: stats.goals,
                    },
                ))
            })
            .max_by(|first, second| {
                first
                    .0
                    .partial_cmp(&second.0)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| first.1.cmp(&second.1))
                    .then_with(|| second.2.cmp(&first.2))
            })
            .map(|(_, _, _, award)| award)
    }

    /// Manager of the Season: points, plus an explicit reward for beating the
    /// club's resource rank, plus a title bonus.
    ///
    /// Resource rank uses the wage budget (the best available read on where a
    /// club was expected to finish), with reputation as the tie-break. Weighting
    /// places at 10 points each means a side that finishes well above its budget
    /// can beat a champion that was always expected to win.
    fn manager_of_season_award(&self) -> Option<AwardWinner> {
        const TITLE_BONUS: f64 = 20.0;
        const PLACES_WEIGHT: f64 = 10.0;
        let mut best: Option<(f64, AwardWinner)> = None;
        for (league_id, table) in &self.tables {
            let Some(league) = self.world.league(*league_id) else {
                continue;
            };
            let mut resources: Vec<ClubId> = self
                .world
                .clubs_in_league(*league_id)
                .map(|club| club.id)
                .collect();
            let weight = |club_id: ClubId| -> (u32, u8) {
                self.world
                    .club(club_id)
                    .map_or((0, 0), |club| (club.wage_budget, club.reputation))
            };
            resources.sort_by_key(|club_id| std::cmp::Reverse(weight(*club_id)));
            for row in &table.rows {
                let expected = resources
                    .iter()
                    .position(|club_id| *club_id == row.club_id)
                    .map_or(row.position, |index| index as u16 + 1);
                let overperformance = i32::from(expected) - i32::from(row.position);
                let title_bonus = if row.position == 1 { TITLE_BONUS } else { 0.0 };
                let score = f64::from(row.points)
                    + f64::from(overperformance) * PLACES_WEIGHT
                    + title_bonus;
                let award = AwardWinner {
                    id: row.club_id,
                    name: row.club_name.clone(),
                    club_name: row.club_name.clone(),
                    detail: format!(
                        "{}: {} with {} points · expected {} · {:+} places",
                        league.name,
                        ordinal(row.position),
                        row.points,
                        ordinal(expected),
                        overperformance
                    ),
                    goals: 0,
                };
                if best
                    .as_ref()
                    .is_none_or(|(best_score, _)| score > *best_score)
                {
                    best = Some((score, award));
                }
            }
        }
        best.map(|(_, award)| award)
    }

    fn add_season_awards(&mut self, awards: &SeasonAwards, report: &mut DayReport) {
        let mut body = Vec::new();
        let mut entities = Vec::new();
        let add_club_for = |entities: &mut Vec<InboxEntity>, club_name: &str| {
            if entities.len() >= MAX_INBOX_ENTITIES {
                return;
            }
            if let Some(club) = self.world.clubs.iter().find(|club| club.name == club_name) {
                if !entities
                    .iter()
                    .any(|entity| entity.kind == crate::EntityKind::Club && entity.id == club.id)
                {
                    entities.push(InboxEntity::club(club.id, club.name.clone()));
                }
            }
        };
        if let Some(winner) = &awards.golden_boot {
            body.push(format!(
                "Golden Boot: {} ({}, {}).",
                winner.name, winner.club_name, winner.detail
            ));
            entities.push(InboxEntity::player(winner.id, winner.name.clone()));
            add_club_for(&mut entities, &winner.club_name);
        }
        if let Some(winner) = &awards.player_of_season {
            body.push(format!(
                "Player of the Season: {} ({}, {}).",
                winner.name, winner.club_name, winner.detail
            ));
            entities.push(InboxEntity::player(winner.id, winner.name.clone()));
            add_club_for(&mut entities, &winner.club_name);
        }
        if let Some(winner) = &awards.manager_of_season {
            body.push(format!(
                "Manager of the Season: {} ({}).",
                winner.name, winner.detail
            ));
            entities.push(InboxEntity::club(winner.id, winner.club_name.clone()));
        }
        if body.is_empty() {
            return;
        }
        self.push_inbox(
            report,
            InboxKind::SeasonAwards,
            format!("Season awards — {}", self.season_label()),
            body,
            entities,
        );
    }

    fn pay_season_revenue(&mut self, report: &mut DayReport) {
        use crate::finance::{
            effective_sponsor_contract, league_position_prize, SponsorBonusResult,
        };
        let mut prizes: HashMap<ClubId, i64> = HashMap::new();
        let mut tiers: HashMap<ClubId, u8> = HashMap::new();
        let mut user_row: Option<(u16, u16, String, i64)> = None;
        for (league_id, table) in &self.tables {
            let league = self.world.league(*league_id);
            let league_reputation = i64::from(league.map_or(10, |league| league.reputation));
            let tier = league.map_or(2, |league| league.tier);
            let team_count = table.rows.len() as u16;
            for row in &table.rows {
                tiers.insert(row.club_id, tier);
                let prize =
                    league_position_prize(tier, league_reputation as u8, row.position, team_count);
                prizes.insert(row.club_id, prize);
                if row.club_id == self.user_club_id {
                    user_row = Some((row.position, team_count, table.league_name.clone(), prize));
                }
            }
        }
        let mut sponsor_bonuses: HashMap<ClubId, SponsorBonusResult> = HashMap::new();
        for club in &self.world.clubs {
            let contract = effective_sponsor_contract(self, club);
            if !contract.has_bonuses() {
                continue;
            }
            let tier = tiers.get(&club.id).copied().unwrap_or(2);
            let row = self.tables.iter().find_map(|(league_id, table)| {
                if self.world.league(*league_id).map_or(2, |l| l.tier) == tier {
                    table.row(club.id)
                } else {
                    None
                }
            });
            let position = row.map_or(20, |row| row.position);
            let promotion_spots = self
                .world
                .league(club.league_id)
                .map_or(3, |league| league.promotion_spots);
            let performance = match contract.kind {
                crate::finance::SponsorDealKind::Performance => {
                    let top_four = tier == 1 && position <= 4;
                    let promoted = tier > 1 && position <= u16::from(promotion_spots.max(1));
                    if top_four || promoted {
                        contract.performance_bonus
                    } else {
                        0
                    }
                }
                _ => 0,
            };
            let cup = match contract.kind {
                crate::finance::SponsorDealKind::Performance
                    if self.club_reached_cup_quarter_final(club.id) =>
                {
                    contract.cup_bonus
                }
                _ => 0,
            };
            let identity = match contract.kind {
                crate::finance::SponsorDealKind::IdentityYouth => {
                    let profile = self.club_style_profile(club.id);
                    if profile.matches > 0
                        && profile.alignment_score >= 70
                        && profile.u23_minutes_percent >= 25.0
                    {
                        contract.identity_bonus
                    } else {
                        0
                    }
                }
                _ => 0,
            };
            let result = SponsorBonusResult {
                performance,
                cup,
                identity,
            };
            if result.total() > 0 {
                sponsor_bonuses.insert(club.id, result);
            }
        }

        let mut awards: Vec<(ClubId, i64, i64, SponsorBonusResult)> = Vec::new();
        for club in &self.world.clubs {
            let tier = tiers.get(&club.id).copied().unwrap_or(2);
            let broadcast = self.effective_annual_broadcast(club, tier);
            let prize = prizes.get(&club.id).copied().unwrap_or(0);
            let bonus = sponsor_bonuses.get(&club.id).copied().unwrap_or_default();
            awards.push((club.id, broadcast, prize, bonus));
        }
        for (club_id, broadcast, prize, bonus) in &awards {
            if let Some(club) = self.world.clubs.iter_mut().find(|c| c.id == *club_id) {
                club.balance = club
                    .balance
                    .saturating_add(*broadcast)
                    .saturating_add(*prize)
                    .saturating_add(bonus.total());
            }
            let ledger = self.ledger_entry(*club_id);
            ledger.broadcast = ledger.broadcast.saturating_add(*broadcast);
            ledger.prize_money = ledger.prize_money.saturating_add(*prize);
            ledger.commercial = ledger.commercial.saturating_add(bonus.total());
        }

        // A board dividend drains idle cash above a sensible reserve.
        let mut dividends: Vec<(ClubId, i64)> = Vec::new();
        for club in &self.world.clubs {
            let tier = tiers.get(&club.id).copied().unwrap_or(2);
            let threshold = if tier == 1 {
                120_000_000 + i64::from(club.reputation) * 2_000_000
            } else {
                55_000_000 + i64::from(club.reputation) * 1_500_000
            };
            if club.balance > threshold {
                let levy = (club.balance - threshold) * 35 / 100;
                dividends.push((club.id, levy));
            }
        }
        for (club_id, levy) in dividends {
            if let Some(club) = self.world.clubs.iter_mut().find(|c| c.id == club_id) {
                club.balance = club.balance.saturating_sub(levy);
            }
            let ledger = self.ledger_entry(club_id);
            ledger.board_dividends = ledger.board_dividends.saturating_add(levy);
        }

        let user_bonus = sponsor_bonuses
            .get(&self.user_club_id)
            .copied()
            .unwrap_or_default();
        if let Some((position, team_count, league_name, prize)) = user_row {
            let club_name = self.user_club().name.clone();
            let mut body = vec![format!(
                "{} finished {} of {} in the {league_name} and earned {} in league prize money.",
                club_name,
                ordinal(position),
                team_count,
                money(prize)
            )];
            if user_bonus.total() > 0 {
                body.push(format!(
                    "Main sponsor bonus: {}.",
                    money(user_bonus.total())
                ));
            } else {
                body.push(
                    "League prize is paid into the club ledger under Prize Money.".to_string(),
                );
            }
            self.push_inbox(
                report,
                InboxKind::BoardUpdate,
                format!("End-of-season payout — {}", self.season_label()),
                body,
                vec![InboxEntity::club(self.user_club_id, club_name)],
            );
        }
    }

    fn club_reached_cup_quarter_final(&self, club_id: ClubId) -> bool {
        crate::cup::reached_quarter_final(self, club_id)
    }

    fn apply_promotion_relegation(&mut self, report: &mut DayReport) {
        let old_user_tier = self.user_league().tier;
        let nation_ids: BTreeSet<u32> = self
            .world
            .leagues
            .iter()
            .map(|league| league.nation_id)
            .collect();
        let mut moves: Vec<(ClubId, LeagueId)> = Vec::new();
        for nation_id in nation_ids {
            let mut leagues: Vec<crate::League> = self
                .world
                .leagues
                .iter()
                .filter(|league| league.nation_id == nation_id)
                .cloned()
                .collect();
            leagues.sort_by_key(|league| league.tier);
            for pair in leagues.windows(2) {
                let upper = &pair[0];
                let lower = &pair[1];
                let count = usize::from(upper.relegation_spots.min(lower.promotion_spots));
                if count == 0 {
                    continue;
                }
                let Some(upper_table) = self.tables.get(&upper.id) else {
                    continue;
                };
                let Some(lower_table) = self.tables.get(&lower.id) else {
                    continue;
                };
                for row in upper_table.rows.iter().rev().take(count) {
                    moves.push((row.club_id, lower.id));
                }
                for row in lower_table.rows.iter().take(count) {
                    moves.push((row.club_id, upper.id));
                }
            }
        }
        for (club_id, league_id) in moves {
            if let Some(club) = self.world.clubs.iter_mut().find(|club| club.id == club_id) {
                club.league_id = league_id;
            }
        }
        let new_user_tier = self.user_league().tier;
        if new_user_tier != old_user_tier {
            let direction = if new_user_tier < old_user_tier {
                "promoted"
            } else {
                "relegated"
            };
            let league_name = self.user_league().name.clone();
            let club_name = self.user_club().name.clone();
            self.push_inbox(
                report,
                InboxKind::BoardUpdate,
                format!("{club_name} {direction}!"),
                vec![
                    format!("The club will play in the {league_name} next season."),
                    "The board expects the squad to be competitive at the new level.".to_string(),
                ],
                vec![InboxEntity::club(self.user_club_id, club_name)],
            );
        }
    }

    /// Gently drift each club's supporter base after promotion, relegation,
    /// trophies, and a sustained league finish.
    fn drift_club_fanbases(&mut self, old_tiers: &HashMap<ClubId, u8>) {
        let season = self.season_start_year;
        let mut finishes: HashMap<ClubId, (u16, u16)> = HashMap::new();
        for (league_id, table) in &self.tables {
            let _ = league_id;
            let count = table.rows.len() as u16;
            for row in &table.rows {
                finishes.insert(row.club_id, (row.position, count));
            }
        }
        let mut trophy_bonus: HashMap<ClubId, f64> = HashMap::new();
        for list in [&self.cups.domestic] {
            for cup in list.iter().filter(|cup| cup.season_start_year == season) {
                if let Some(winner) = cup.winner {
                    *trophy_bonus.entry(winner).or_insert(1.0) *= 1.02;
                }
            }
        }
        if let Some(cup) = self
            .cups
            .continental
            .as_ref()
            .filter(|cup| cup.season_start_year == season)
        {
            if let Some(winner) = cup.winner {
                *trophy_bonus.entry(winner).or_insert(1.0) *= 1.03;
            }
        }
        let new_tiers: HashMap<ClubId, u8> = self
            .world
            .clubs
            .iter()
            .filter_map(|club| {
                self.world
                    .league(club.league_id)
                    .map(|league| (club.id, league.tier))
            })
            .collect();
        let cult_hero_clubs: HashSet<ClubId> = self
            .world
            .clubs
            .iter()
            .filter(|club| club_has_cult_hero(&self.world, club.id))
            .map(|club| club.id)
            .collect();
        for club in &mut self.world.clubs {
            crate::finance::ensure_club_fanbase(
                club,
                new_tiers.get(&club.id).copied().unwrap_or(2),
            );
            let old_tier = old_tiers
                .get(&club.id)
                .copied()
                .unwrap_or_else(|| new_tiers.get(&club.id).copied().unwrap_or(2));
            let new_tier = new_tiers.get(&club.id).copied().unwrap_or(old_tier);
            if new_tier != old_tier {
                let delta_fill = (crate::finance::tier_fanbase_bias(new_tier)
                    - crate::finance::tier_fanbase_bias(old_tier))
                    / 100.0;
                let adjusted =
                    f64::from(club.fanbase_size) + f64::from(club.stadium.capacity) * delta_fill;
                club.fanbase_size = adjusted.round().max(0.0) as u32;
            }
            let mut factor = 1.0f64;
            if new_tier < old_tier {
                factor *= 1.015;
            } else if new_tier > old_tier {
                factor *= 0.985;
            }
            if let Some((position, count)) = finishes.get(&club.id).copied() {
                let count = count.max(1);
                if position == 1 {
                    factor *= 1.012;
                } else if position <= 3 {
                    factor *= 1.008;
                } else if position <= 6 {
                    factor *= 1.004;
                } else if position > count.saturating_sub(3) {
                    factor *= 0.994;
                } else if position > count / 2 {
                    factor *= 0.998;
                }
            }
            if let Some(bonus) = trophy_bonus.get(&club.id) {
                factor *= *bonus;
            }
            if factor < 1.0 && cult_hero_clubs.contains(&club.id) {
                factor = 1.0 - (1.0 - factor) * 0.72;
            }
            let max_size = club.stadium.capacity.saturating_mul(3).max(1_000);
            club.fanbase_size = ((f64::from(club.fanbase_size) * factor).round() as u32)
                .clamp(250.min(max_size), max_size);
        }
    }

    fn age_and_develop_players(&mut self) {
        for player in &mut self.world.players {
            player.age = player.age.saturating_add(1).min(50);
        }
        let stats_by_player = self.player_stats.clone();
        let academy_by_player = self.academy_stats.clone();
        let support: HashMap<ClubId, (ClubFacilities, u8, u8, u8)> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                let facilities = self
                    .world
                    .facilities_of_club(club.id)
                    .cloned()
                    .unwrap_or_else(|| {
                        crate::operations::default_club_facilities(club.id, club.reputation)
                    });
                (
                    club.id,
                    (
                        facilities,
                        self.world.staff_rating(club.id, StaffRole::FirstTeamCoach),
                        self.world
                            .staff_rating(club.id, StaffRole::GoalkeepingCoach),
                        self.world.staff_rating(club.id, StaffRole::HeadOfYouth),
                    ),
                )
            })
            .collect();
        let u21_charter_multipliers: HashMap<ClubId, f64> = self
            .world
            .clubs
            .iter()
            .map(|club| {
                (
                    club.id,
                    if club.charter == Some(crate::charter::ClubCharter::AcademyFactory) {
                        crate::charter::ACADEMY_FACTORY_U21_DEVELOPMENT_MULTIPLIER
                    } else {
                        1.0
                    },
                )
            })
            .collect();
        for player in &mut self.world.players {
            let is_academy = player.squad_tier == SquadTier::Academy;
            let support = player
                .club_id
                .and_then(|club_id| support.get(&club_id).cloned())
                .unwrap_or_else(|| (crate::operations::default_club_facilities(0, 10), 0, 0, 0));
            let goalkeeper = player.position == crate::Position::Goalkeeper;
            let mut development_factor = if is_academy {
                youth_development_factor(support.0.youth_level, support.3)
            } else if goalkeeper {
                goalkeeper_development_factor(support.0.training_level, support.2)
            } else {
                outfield_development_factor(support.0.training_level, support.1)
            };
            if player.age <= 21 {
                if let Some(multiplier) = player
                    .club_id
                    .and_then(|club_id| u21_charter_multipliers.get(&club_id).copied())
                {
                    development_factor *= multiplier;
                }
            }
            let potential = player.hidden.potential;
            let current = player.hidden.current_ability;
            if player.age >= 31 {
                let coach = if goalkeeper { support.2 } else { support.1 };
                // A strong specialist coach can shave up to a third off the
                // physical decline without ever stopping it.
                let cushion = (1.0 - f64::from(coach.clamp(0, 20)) * 0.016).clamp(0.66, 1.0);
                let decline = ((f64::from(player.age - 30) * 0.32
                    + f64::from(self.rng.range_u32(0, 150)) / 100.0)
                    * cushion)
                    .round() as u8;
                decline_physical(player, decline.min(10));
                continue;
            }
            if current >= potential {
                continue;
            }
            let rate = match player.age {
                0..=18 => 0.22,
                19..=20 => 0.18,
                21..=22 => 0.13,
                23..=24 => 0.07,
                25..=27 => 0.025,
                _ => 0.0,
            };
            if rate <= 0.0 {
                continue;
            }
            let stats = if is_academy {
                academy_by_player.get(&player.id)
            } else {
                stats_by_player.get(&player.id)
            };
            let minutes = stats.map_or(0, |line| line.minutes);
            let rating = stats.map_or(6.0, |line| line.average_rating());
            let minute_denominator = if is_academy { 900.0 } else { 1_800.0 };
            let minutes_factor = (f64::from(minutes) / minute_denominator).clamp(0.0, 1.0);
            let rating_factor = if stats.is_some_and(|line| line.rating_count > 0) {
                ((rating - 6.0) / 2.0).clamp(0.0, 1.0)
            } else {
                0.25
            };
            let room = f64::from(potential - current);
            let growth = (room
                * rate
                * development_factor
                * (0.35 + 0.65 * minutes_factor)
                * (0.40 + 0.60 * rating_factor))
                .round() as u8;
            if growth > 0 {
                grow_towards(
                    player,
                    current.saturating_add(growth.min(10)),
                    &mut self.rng,
                );
            }
        }
    }

    pub(crate) fn retire_players(&mut self, report: &mut DayReport) -> usize {
        let mut retired: Vec<PlayerId> = Vec::new();
        let mut user_retirements: Vec<(PlayerId, String, u8)> = Vec::new();
        let mut club_retirements = 0usize;
        for player in &self.world.players {
            let has_club = player.club_id.is_some();
            let chance = retirement_chance(player, has_club);
            if chance > 0 && self.rng.chance(chance) {
                retired.push(player.id);
                if has_club {
                    club_retirements += 1;
                }
                if player.club_id == Some(self.user_club_id) {
                    user_retirements.push((player.id, player.name.clone(), player.age));
                }
            }
        }
        let retired_set_preview: HashSet<PlayerId> = retired.iter().copied().collect();
        let retired_snapshots: Vec<RetiredPlayerSnapshot> = self
            .world
            .players
            .iter()
            .filter(|player| retired_set_preview.contains(&player.id))
            .map(|player| {
                let was_captain = player.club_id.is_some_and(|club_id| {
                    self.world.club(club_id).is_some_and(|club| {
                        club.captain_id == Some(player.id)
                            || club.vice_captain_id == Some(player.id)
                    })
                });
                self.snapshot_retired_player(player, was_captain)
            })
            .collect();
        for (player_id, name, age) in user_retirements {
            self.push_inbox(
                report,
                InboxKind::BoardUpdate,
                format!("Retirement: {name}"),
                vec![format!("{} has retired at {age}. Good luck to him.", name)],
                vec![InboxEntity::player(player_id, name)],
            );
        }
        if retired.is_empty() {
            return 0;
        }
        let retired_set: HashSet<PlayerId> = retired.iter().copied().collect();
        self.world
            .players
            .retain(|player| !retired_set.contains(&player.id));
        self.scout_assignments
            .retain(|player_id, _| !retired_set.contains(player_id));
        self.scouted_players
            .retain(|player_id| !retired_set.contains(player_id));
        self.scouting_reports
            .retain(|report| !retired_set.contains(&report.player_id));
        self.transfer_list
            .retain(|player_id| !retired_set.contains(player_id));
        self.fire_sale_listings
            .retain(|player_id, _| !retired_set.contains(player_id));
        self.loan_list
            .retain(|player_id| !retired_set.contains(player_id));
        self.loans
            .retain(|loan| !retired_set.contains(&loan.player_id));
        self.loan_offers
            .retain(|offer| !retired_set.contains(&offer.player_id));
        self.pending_transfers
            .retain(|pending| !retired_set.contains(&pending.player_id));
        if self
            .user_lineup
            .iter()
            .any(|player_id| retired_set.contains(player_id))
        {
            self.user_lineup.clear();
        }
        ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
        self.process_retired_legends(&retired_snapshots, report);
        club_retirements
    }

    fn trim_squads(&mut self, report: &mut DayReport) {
        let club_ids: Vec<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        let mut released: HashSet<PlayerId> = HashSet::new();
        for club_id in club_ids {
            let target = if club_id == self.user_club_id { 28 } else { 24 };
            let mut squad: Vec<Player> = self
                .world
                .senior_players_of_club(club_id)
                .cloned()
                .collect();
            let gk_excess = squad
                .iter()
                .filter(|player| player.position.group() == crate::PositionGroup::Goalkeeper)
                .count()
                > 4;
            if squad.len() <= target && !gk_excess {
                continue;
            }
            squad.sort_by_key(|player| {
                (
                    release_bucket(player),
                    player.hidden.current_ability,
                    player.hidden.potential,
                    std::cmp::Reverse(player.age),
                )
            });
            let mut counts = [0u32; 4];
            for player in &squad {
                counts[group_index(player.position.group())] += 1;
            }
            let mut size = squad.len();
            for player in squad {
                if self.loans.iter().any(|loan| loan.player_id == player.id) {
                    continue;
                }
                let index = group_index(player.position.group());
                let squad_excess = size > target;
                let gk_excess = index == 0 && counts[0] > 4;
                if !squad_excess && !gk_excess {
                    continue;
                }
                if counts[index] <= minimum_for_group_index(index) {
                    continue;
                }
                counts[index] = counts[index].saturating_sub(1);
                size -= 1;
                released.insert(player.id);
            }
        }
        if released.is_empty() {
            return;
        }
        let user_released: Vec<(PlayerId, String)> = self
            .world
            .players
            .iter()
            .filter(|player| {
                released.contains(&player.id) && player.club_id == Some(self.user_club_id)
            })
            .map(|player| (player.id, player.name.clone()))
            .collect();
        for player in &mut self.world.players {
            if released.contains(&player.id) {
                player.club_id = None;
                player.squad_number = None;
                player.morale = player.morale.min(10);
            }
        }
        self.transfer_list
            .retain(|player_id| !released.contains(player_id));
        if !user_released.is_empty() {
            let names = user_released
                .iter()
                .take(2)
                .map(|(_, name)| name.clone())
                .collect::<Vec<_>>()
                .join(", ");
            let suffix = if user_released.len() > 2 {
                format!(" and {} more", user_released.len() - 2)
            } else {
                String::new()
            };
            let mut entities = vec![InboxEntity::club(
                self.user_club_id,
                self.user_club().name.clone(),
            )];
            for (player_id, name) in user_released.iter().take(2) {
                entities.push(InboxEntity::player(*player_id, name.clone()));
            }
            self.push_inbox(
                report,
                InboxKind::BoardUpdate,
                format!("Squad trimmed: {} released", user_released.len()),
                vec![format!("Released: {names}{suffix}.")],
                entities,
            );
        }
        ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
        self.reconcile_iconic_numbers();
        let managed = self.user_managed_clubs.clone();
        self.sync_former_club_players(&managed);
    }

    /// AI clubs give their very best teenagers a first-team path before 20.
    /// This keeps the senior age profile young and mirrors how a real manager
    /// bloods a special prospect once the academy has done its job.
    fn promote_ai_academy_prospects(&mut self) {
        let club_ids: Vec<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        for club_id in club_ids {
            if club_id == self.user_club_id {
                continue;
            }
            if self.world.senior_players_of_club(club_id).count() >= 24 {
                continue;
            }
            let mut prospects: Vec<Player> = self
                .world
                .academy_players_of_club(club_id)
                .filter(|player| player.age >= 18 && player.hidden.potential >= 110)
                .cloned()
                .collect();
            prospects.sort_by(|first, second| {
                second
                    .hidden
                    .potential
                    .cmp(&first.hidden.potential)
                    .then_with(|| first.id.cmp(&second.id))
            });
            let mut promoted = 0usize;
            for player in prospects {
                let senior_count = self.world.senior_players_of_club(club_id).count();
                if senior_count >= 24 || promoted >= 2 {
                    break;
                }
                if player.position == crate::Position::Goalkeeper {
                    let keepers = self
                        .world
                        .senior_players_of_club(club_id)
                        .filter(|candidate| candidate.position == crate::Position::Goalkeeper)
                        .count();
                    if keepers >= 4 {
                        continue;
                    }
                }
                if self
                    .move_academy_player_for(club_id, player.id, true)
                    .is_ok()
                {
                    promoted += 1;
                }
            }
        }
    }

    /// Age-20 academy decisions. The user gets an actionable inbox prompt; AI
    /// clubs promote their best prospects and release the rest, which keeps the
    /// senior soft cap intact without an academy full of stalled teenagers.
    fn process_academy_graduates(&mut self, report: &mut DayReport) {
        let club_ids: Vec<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        for club_id in club_ids {
            let mut graduates: Vec<Player> = self
                .world
                .academy_players_of_club(club_id)
                .filter(|player| player.age >= 20)
                .cloned()
                .collect();
            if graduates.is_empty() {
                continue;
            }
            graduates.sort_by(|first, second| {
                second
                    .hidden
                    .potential
                    .cmp(&first.hidden.potential)
                    .then_with(|| {
                        second
                            .hidden
                            .current_ability
                            .cmp(&first.hidden.current_ability)
                    })
                    .then_with(|| first.id.cmp(&second.id))
            });
            if club_id == self.user_club_id {
                let names: Vec<String> = graduates
                    .iter()
                    .take(2)
                    .map(|player| player.name.clone())
                    .collect();
                let suffix = if graduates.len() > 2 {
                    format!(" and {} more", graduates.len() - 2)
                } else {
                    String::new()
                };
                let club_name = self.user_club().name.clone();
                self.push_inbox(
                    report,
                    InboxKind::AcademyUpdate,
                    format!(
                        "Academy decision: {} player{} turned 20",
                        graduates.len(),
                        if graduates.len() == 1 { "" } else { "s" }
                    ),
                    vec![
                        format!("{}{suffix} must be promoted or released.", names.join(", ")),
                        "Open Squad & Tactics → Academy to decide.".to_string(),
                    ],
                    graduates
                        .iter()
                        .take(3)
                        .map(|player| InboxEntity::player(player.id, player.name.clone()))
                        .chain(std::iter::once(InboxEntity::club(club_id, club_name)))
                        .collect(),
                );
                continue;
            }

            let mut senior_count = self.world.senior_players_of_club(club_id).count();
            let mut promoted = 0usize;
            for (index, player) in graduates.iter().enumerate() {
                let best_prospect = index < 2 && player.hidden.potential >= 100;
                let elite_prospect = player.hidden.potential >= 125;
                let goalkeeper_blocked = player.position == crate::Position::Goalkeeper
                    && self
                        .world
                        .senior_players_of_club(club_id)
                        .filter(|candidate| candidate.position == crate::Position::Goalkeeper)
                        .count()
                        >= 4;
                if senior_count < 24
                    && promoted < 2
                    && !goalkeeper_blocked
                    && (best_prospect || elite_prospect)
                    && self
                        .move_academy_player_for(club_id, player.id, true)
                        .is_ok()
                {
                    senior_count += 1;
                    promoted += 1;
                    continue;
                }
                let _ = self.move_academy_player_for(club_id, player.id, false);
            }
        }
    }

    /// Keep AI academies small enough to be plausible. The user's academy is
    /// never trimmed automatically; the manager decides who stays.
    fn trim_ai_academies(&mut self) {
        let club_ids: Vec<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        for club_id in club_ids {
            if club_id == self.user_club_id {
                continue;
            }
            let mut prospects: Vec<Player> = self
                .world
                .academy_players_of_club(club_id)
                .cloned()
                .collect();
            if prospects.len() <= 14 {
                continue;
            }
            prospects.sort_by(|first, second| {
                second
                    .hidden
                    .potential
                    .cmp(&first.hidden.potential)
                    .then_with(|| first.age.cmp(&second.age))
                    .then_with(|| first.id.cmp(&second.id))
            });
            for player in prospects.into_iter().skip(12) {
                let _ = self.move_academy_player_for(club_id, player.id, false);
            }
        }
    }

    /// Wealthy AI clubs reinvest part of their surplus each summer. The reserve
    /// makes sure an upgrade never leaves a club unable to pay wages.
    fn run_ai_facility_investment(&mut self) {
        let clubs = self.world.clubs.clone();
        for club in clubs {
            if club.id == self.user_club_id {
                continue;
            }
            let facilities = self.club_facilities(club.id);
            if facilities.projects.len() >= 2 {
                continue;
            }
            let tier = self
                .world
                .league(club.league_id)
                .map_or(2, |league| league.tier);
            let reserve = if tier == 1 { 90_000_000 } else { 25_000_000 };
            let surplus = club.balance.saturating_sub(reserve);
            if surplus <= 0 || !self.rng.chance(55) {
                continue;
            }
            let mut options: Vec<(u8, i64, FacilityTrack)> = Vec::new();
            for track in FacilityTrack::ALL {
                // Scouting Network upgrades are a manager decision; the AI keeps
                // its existing training/youth/stadium investment pattern so the
                // long-term economy stays calibrated.
                if track == FacilityTrack::ScoutingNetwork || facilities.has_project(track) {
                    continue;
                }
                let (target, seats, cost, _) = facility_upgrade_preview(
                    &facilities,
                    club.reputation,
                    club.stadium.capacity,
                    track,
                );
                if cost <= 0 || cost > surplus {
                    continue;
                }
                let level = match track {
                    FacilityTrack::TrainingGround => facilities.training_level,
                    FacilityTrack::YouthAcademy => facilities.youth_level,
                    FacilityTrack::ScoutingNetwork => facilities.scouting_level,
                    FacilityTrack::Stadium => {
                        let _ = (target, seats);
                        crate::operations::stadium_level(club.stadium.capacity)
                    }
                };
                options.push((level, cost, track));
            }
            options.sort_by_key(|(level, cost, track)| (*level, *cost, *track));
            if let Some((_, _, track)) = options.first() {
                let _ = self.start_facility_upgrade_for(club.id, *track, false);
            }
        }
    }

    pub(crate) fn ensure_roster_minimums(&mut self) {
        let mut needed: Vec<(ClubId, crate::Position)> = Vec::new();
        for club in &self.world.clubs {
            let shape = SquadShape::from_world(&self.world, club.id);
            if shape.goalkeepers < 2 {
                for _ in shape.goalkeepers..2 {
                    needed.push((club.id, crate::Position::Goalkeeper));
                }
            }
            if shape.defenders == 0 {
                needed.push((club.id, crate::Position::CentreBack));
            }
            if shape.midfielders == 0 {
                needed.push((club.id, crate::Position::CentreMidfielder));
            }
            if shape.forwards == 0 {
                needed.push((club.id, crate::Position::Striker));
            }
            let mut size = shape.size;
            let filler_positions = [
                crate::Position::CentreBack,
                crate::Position::CentreMidfielder,
                crate::Position::Striker,
                crate::Position::RightBack,
                crate::Position::LeftWing,
            ];
            let mut filler = 0usize;
            while size < 16 {
                needed.push((club.id, filler_positions[filler % filler_positions.len()]));
                filler += 1;
                size += 1;
            }
        }
        if needed.is_empty() {
            return;
        }
        let season = self.season_start_year;
        for (club_id, position) in needed {
            let mut promoted = false;
            if self
                .world
                .club(club_id)
                .is_some_and(|club| club.charter == Some(crate::charter::ClubCharter::DomesticOnly))
            {
                let candidate = self
                    .world
                    .academy_players_of_club(club_id)
                    .filter(|player| {
                        player.nation_id
                            == self.world.club(club_id).map_or(0, |club| club.nation_id)
                            && (player.position == position
                                || player.position.group() == position.group())
                    })
                    .map(|player| player.id)
                    .min();
                if let Some(player_id) = candidate {
                    promoted = self
                        .move_academy_player_for(club_id, player_id, true)
                        .is_ok();
                }
            }
            if promoted {
                continue;
            }
            crate::generator::generate_emergency_player(
                &mut self.world,
                &mut self.rng,
                club_id,
                position,
                season,
                &mut self.legacy_player_names,
            );
            let domestic_only = self.world.club(club_id).is_some_and(|club| {
                club.charter == Some(crate::charter::ClubCharter::DomesticOnly)
            });
            if domestic_only {
                if let Some(club_nation) = self.world.club(club_id).map(|club| club.nation_id) {
                    if let Some(player) = self
                        .world
                        .players
                        .iter_mut()
                        .rev()
                        .find(|player| player.club_id == Some(club_id))
                    {
                        player.nation_id = club_nation;
                    }
                }
            }
        }
        ensure_world_club_captains(&mut self.world);
    }

    fn refresh_contracts(&mut self) {
        for player in &mut self.world.players {
            if player.contract_expires.year() <= self.season_start_year {
                let years = self.rng.range_u16(1, 3);
                if let Ok(date) = GameDate::new(self.season_start_year.saturating_add(years), 6, 30)
                {
                    player.contract_expires = date;
                }
            }
        }
        for member in &mut self.world.staff {
            if member.contract_expiry.year() <= self.season_start_year {
                if let Ok(date) = GameDate::new(self.season_start_year.saturating_add(2), 6, 30) {
                    member.contract_expiry = date;
                }
            }
        }
    }

    fn prepare_new_season_finance(&mut self, report: &mut DayReport) {
        use crate::finance::{SponsorContract, SponsorOffers};
        let new_year = self.season_start_year;
        let clubs = self.world.clubs.clone();
        for club in &clubs {
            if club.id == self.user_club_id {
                let expires = self
                    .finance
                    .sponsor_contracts
                    .get(&club.id)
                    .is_some_and(|contract| contract.seasons_remaining <= 1);
                if expires {
                    self.finance.sponsor_contracts.remove(&club.id);
                } else if let Some(contract) = self.finance.sponsor_contracts.get_mut(&club.id) {
                    contract.seasons_remaining = contract.seasons_remaining.saturating_sub(1);
                }
            } else {
                let expires = self
                    .finance
                    .sponsor_contracts
                    .get(&club.id)
                    .is_none_or(|contract| contract.seasons_remaining <= 1);
                if expires {
                    self.finance
                        .sponsor_contracts
                        .insert(club.id, SponsorContract::auto_for_ai(club, new_year));
                } else if let Some(contract) = self.finance.sponsor_contracts.get_mut(&club.id) {
                    contract.seasons_remaining = contract.seasons_remaining.saturating_sub(1);
                }
            }
        }
        let user_club = self.user_club().clone();
        let user_has_contract = self.finance.sponsor_contracts.contains_key(&user_club.id);
        if user_has_contract {
            self.finance.sponsor_offers = None;
            self.finance.sponsor_offer_prompted = false;
        } else {
            let tier = self
                .world
                .league(user_club.league_id)
                .map_or(2, |league| league.tier);
            self.finance.sponsor_offers = Some(SponsorOffers::for_club(&user_club, tier, new_year));
            self.finance.sponsor_offer_prompted = true;
            self.push_sponsor_offer_inbox(report);
        }
        self.finance.ledgers.clear();
        self.finance.initialize_club_ledgers(&self.world, new_year);
    }

    fn capture_economy_report(&self, season_label: &str) -> SeasonEconomyReport {
        let records: Vec<&TransferRecord> = self
            .transfer_history
            .iter()
            .filter(|record| record.season_start_year == self.season_start_year)
            .collect();
        let paid: Vec<&&TransferRecord> = records
            .iter()
            .filter(|record| record.kind == TransferKind::Paid)
            .collect();
        let fees: Vec<i64> = paid.iter().map(|record| record.fee).collect();
        let ratios: Vec<f64> = paid
            .iter()
            .filter(|record| record.value > 0)
            .map(|record| record.fee_value_ratio())
            .collect();
        let spend: i64 = paid.iter().map(|record| record.fee).sum();
        let total_cash: i64 = self.world.clubs.iter().map(|club| club.balance).sum();
        let mut balances: Vec<i64> = self.world.clubs.iter().map(|club| club.balance).collect();
        let mut tier_balances: BTreeMap<u8, Vec<i64>> = BTreeMap::new();
        for club in &self.world.clubs {
            let tier = self
                .world
                .league(club.league_id)
                .map_or(0, |league| league.tier);
            tier_balances.entry(tier).or_default().push(club.balance);
        }
        let tier_balances: Vec<TierBalance> = tier_balances
            .into_iter()
            .map(|(tier, mut values)| {
                values.sort_unstable();
                TierBalance {
                    tier,
                    clubs: values.len() as u32,
                    min: values.first().copied().unwrap_or(0),
                    median: percentile_i64(&values, 0.5),
                    max: values.last().copied().unwrap_or(0),
                }
            })
            .collect();
        balances.sort_unstable();
        let negative_clubs = self
            .world
            .clubs
            .iter()
            .filter(|club| club.balance < 0)
            .count() as u32;
        let mut squad_sizes: Vec<u32> = Vec::new();
        let mut wage_utilisation = Vec::new();
        let mut age_sum = 0u64;
        let mut age_count = 0u64;
        let mut senior_ability_sum = 0u64;
        let mut senior_ability_count = 0u64;
        let mut max_senior_ability = 0u8;
        let mut academy_players = 0u32;
        let mut young = 0u64;
        let mut peak = 0u64;
        let mut veteran = 0u64;
        let mut under_two_gks = 0u32;
        let mut over_four_gks = 0u32;
        let mut without_def = 0u32;
        let mut without_mid = 0u32;
        let mut without_fwd = 0u32;
        for club in &self.world.clubs {
            let shape = SquadShape::from_world(&self.world, club.id);
            squad_sizes.push(shape.size);
            if club.wage_budget > 0 {
                wage_utilisation
                    .push(f64::from(shape.wage_bill) / f64::from(club.wage_budget) * 100.0);
            }
            if shape.goalkeepers < 2 {
                under_two_gks += 1;
            }
            if shape.goalkeepers > 4 {
                over_four_gks += 1;
            }
            if shape.defenders == 0 {
                without_def += 1;
            }
            if shape.midfielders == 0 {
                without_mid += 1;
            }
            if shape.forwards == 0 {
                without_fwd += 1;
            }
            for player in self.world.senior_players_of_club(club.id) {
                age_sum += u64::from(player.age);
                age_count += 1;
                senior_ability_sum += u64::from(player.hidden.current_ability);
                senior_ability_count += 1;
                max_senior_ability = max_senior_ability.max(player.hidden.current_ability);
                match player.age {
                    0..=21 => young += 1,
                    22..=29 => peak += 1,
                    _ => veteran += 1,
                }
            }
            academy_players += self.world.academy_players_of_club(club.id).count() as u32;
        }
        let squad_min = squad_sizes.iter().copied().min().unwrap_or(0);
        let squad_max = squad_sizes.iter().copied().max().unwrap_or(0);
        let squad_average = if squad_sizes.is_empty() {
            0.0
        } else {
            squad_sizes.iter().map(|size| f64::from(*size)).sum::<f64>() / squad_sizes.len() as f64
        };
        let tier_moves_up = records
            .iter()
            .filter(|record| matches!((record.from_tier, record.to_tier), (Some(from), to) if to < from))
            .count() as u32;
        let tier_moves_down = records
            .iter()
            .filter(|record| matches!((record.from_tier, record.to_tier), (Some(from), to) if to > from))
            .count() as u32;
        let tier_moves_same = records
            .iter()
            .filter(|record| matches!((record.from_tier, record.to_tier), (Some(from), to) if to == from))
            .count() as u32;
        let ping_pong_transfers = self
            .transfer_history
            .iter()
            .enumerate()
            .filter(|(index, record)| {
                record.season_start_year == self.season_start_year
                    && self.transfer_history[..*index].iter().any(|previous| {
                        previous.player_id == record.player_id
                            && previous.date.add_days(366) >= record.date
                    })
            })
            .count() as u32;
        let mut top_deals: Vec<&TransferRecord> = paid.iter().map(|record| **record).collect();
        top_deals.sort_by(|first, second| {
            second
                .fee
                .cmp(&first.fee)
                .then_with(|| first.player_id.cmp(&second.player_id))
        });
        let top_deals: Vec<DealLine> = top_deals
            .into_iter()
            .take(30)
            .map(TransferRecord::deal_line)
            .collect();
        let listed_players = self.season_transfer_listed.len() as u32;
        let listed_moved = self.season_listed_moved.len() as u32;
        let clubs = self.world.clubs.len() as u32;
        let transfers = records.len() as u32;
        let paid_transfers = paid.len() as u32;
        let free_signings = transfers.saturating_sub(paid_transfers);

        let mut pnl_by_tier: BTreeMap<u8, Vec<crate::finance::ClubFinanceLedger>> = BTreeMap::new();
        for club in &self.world.clubs {
            let tier = self
                .world
                .league(club.league_id)
                .map_or(0, |league| league.tier);
            let ledger = self
                .finance
                .ledgers
                .get(&club.id)
                .cloned()
                .unwrap_or_else(|| crate::finance::ClubFinanceLedger::new(self.season_start_year));
            pnl_by_tier.entry(tier).or_default().push(ledger);
        }
        let pnl_breakdown = pnl_by_tier
            .into_iter()
            .map(|(tier, ledgers)| {
                let refs: Vec<&crate::finance::ClubFinanceLedger> = ledgers.iter().collect();
                crate::finance::build_tier_pnl(tier, &refs)
            })
            .collect();
        SeasonEconomyReport {
            season_label: season_label.to_string(),
            season_start_year: self.season_start_year,
            clubs,
            transfers,
            transfers_per_club: if clubs == 0 {
                0.0
            } else {
                f64::from(transfers) / f64::from(clubs)
            },
            paid_transfers,
            free_signings,
            listed_players,
            listed_moved,
            listed_move_percent: if listed_players == 0 {
                0.0
            } else {
                100.0 * f64::from(listed_moved) / f64::from(listed_players)
            },
            median_fee: percentile_i64(&fees, 0.5),
            p90_fee: percentile_i64(&fees, 0.9),
            record_fee: fees.iter().copied().max().unwrap_or(0),
            median_fee_value_ratio: percentile_f64(&ratios, 0.5),
            p90_fee_value_ratio: percentile_f64(&ratios, 0.9),
            total_spend: spend,
            total_cash,
            spend_to_cash_percent: if total_cash <= 0 {
                0.0
            } else {
                100.0 * spend as f64 / total_cash as f64
            },
            balance_min: balances.first().copied().unwrap_or(0),
            balance_median: percentile_i64(&balances, 0.5),
            balance_max: balances.last().copied().unwrap_or(0),
            tier_balances,
            negative_clubs,
            wage_utilisation_percent: if wage_utilisation.is_empty() {
                0.0
            } else {
                wage_utilisation.iter().sum::<f64>() / wage_utilisation.len() as f64
            },
            squad_min,
            squad_average,
            squad_max,
            clubs_under_two_gks: under_two_gks,
            clubs_over_four_gks: over_four_gks,
            clubs_without_defenders: without_def,
            clubs_without_midfielders: without_mid,
            clubs_without_forwards: without_fwd,
            average_age: if age_count == 0 {
                0.0
            } else {
                age_sum as f64 / age_count as f64
            },
            age_21_and_under_percent: if age_count == 0 {
                0.0
            } else {
                100.0 * young as f64 / age_count as f64
            },
            age_22_to_29_percent: if age_count == 0 {
                0.0
            } else {
                100.0 * peak as f64 / age_count as f64
            },
            age_30_plus_percent: if age_count == 0 {
                0.0
            } else {
                100.0 * veteran as f64 / age_count as f64
            },
            tier_moves_up,
            tier_moves_same,
            tier_moves_down,
            ping_pong_transfers,
            top_deals,
            facility_investment: self.season_facility_investment,
            facility_upkeep: self.season_facility_upkeep,
            staff_wage_bill: self
                .world
                .staff
                .iter()
                .filter(|member| member.club_id.is_some())
                .map(|member| i64::from(member.wage_weekly))
                .sum(),
            staff_count: self
                .world
                .staff
                .iter()
                .filter(|member| member.club_id.is_some())
                .count() as u32,
            academy_players,
            average_senior_ability: if senior_ability_count == 0 {
                0.0
            } else {
                senior_ability_sum as f64 / senior_ability_count as f64
            },
            max_senior_ability,
            pnl_breakdown,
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
            let rounds = berger_schedule_seeded(
                &teams,
                schedule_seed(self.seed, self.season_start_year, league_id),
            )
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
                        competition: crate::FixtureCompetition::League,
                        cup_id: None,
                        stage: None,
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
        let league_name = if fixture.is_cup() {
            self.cup_descriptor(fixture).0
        } else {
            self.world
                .league(fixture.league_id)
                .map_or_else(|| "League".to_string(), |league| league.name.clone())
        };
        Some(MatchSummary {
            fixture_id: fixture.id,
            date: fixture.date,
            league_id: fixture.league_id,
            league_name,
            matchday: fixture.matchday,
            home_club_id: fixture.home_club_id,
            home_name: self.club_name(fixture.home_club_id),
            away_club_id: fixture.away_club_id,
            away_name: self.club_name(fixture.away_club_id),
            home_goals: result.home_goals,
            away_goals: result.away_goals,
        })
    }

    pub(crate) fn club_name(&self, club_id: ClubId) -> String {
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
        for club in &self.world.clubs {
            if let Some(identity) = &club.identity {
                identity.validate().map_err(CareerError::InvalidState)?;
            }
            let mut iconic_numbers = HashSet::new();
            for record in &club.iconic_numbers {
                if !(1..=99).contains(&record.number) {
                    return Err(CareerError::InvalidState(format!(
                        "club {} has invalid iconic number {}",
                        club.id, record.number
                    )));
                }
                if !iconic_numbers.insert(record.number) {
                    return Err(CareerError::InvalidState(format!(
                        "club {} claims iconic number {} twice",
                        club.id, record.number
                    )));
                }
                if record.legend_name.trim().is_empty() {
                    return Err(CareerError::InvalidState(format!(
                        "club {} has an empty iconic legend name",
                        club.id
                    )));
                }
                if let Some(holder_id) = record.holder_player_id {
                    let valid_holder = self
                        .world
                        .player(holder_id)
                        .is_some_and(|player| player.club_id == Some(club.id));
                    if !valid_holder {
                        return Err(CareerError::InvalidState(format!(
                            "club {} iconic number {} holder {} is not in the squad",
                            club.id, record.number, holder_id
                        )));
                    }
                }
            }
        }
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
                if player.club_id != Some(self.user_club_id)
                    || player.squad_tier != SquadTier::Senior
                {
                    return Err(CareerError::InvalidState(format!(
                        "player {player_id} in the user starting XI is not in the senior squad"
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
        for negotiation in &self.transfer_negotiations {
            if negotiation.id >= self.next_transfer_negotiation_id.max(1) {
                return Err(CareerError::InvalidState(format!(
                    "transfer negotiation {} is newer than the next id",
                    negotiation.id
                )));
            }
            if !(1..=5).contains(&negotiation.terms.contract_years) {
                return Err(CareerError::InvalidState(format!(
                    "transfer negotiation {} has an invalid contract length",
                    negotiation.id
                )));
            }
        }
        for (player_id, assignment) in &self.scout_assignments {
            if assignment.days_remaining == 0 {
                return Err(CareerError::InvalidState(format!(
                    "player {player_id} has a zero-day scouting brief"
                )));
            }
            if self.world.player(*player_id).is_none() {
                return Err(CareerError::InvalidState(format!(
                    "scouting brief references missing player {player_id}"
                )));
            }
        }
        if self.next_scouting_report_id == 0 {
            return Err(CareerError::InvalidState(
                "next scouting report id must be at least 1".to_string(),
            ));
        }
        for (scout_id, assignment) in &self.scouting_assignments {
            if assignment.scout_id != *scout_id {
                return Err(CareerError::InvalidState(format!(
                    "scouting assignment keyed by {scout_id} carries scout {}",
                    assignment.scout_id
                )));
            }
            let scout = self
                .world
                .staff
                .iter()
                .find(|member| member.id == *scout_id);
            if scout.is_none_or(|member| member.role != StaffRole::Scout) {
                return Err(CareerError::InvalidState(format!(
                    "scouting assignment references non-scout staff {scout_id}"
                )));
            }
            if let Some(nation_id) = assignment.target_nation {
                if self.world.nation(nation_id).is_none() {
                    return Err(CareerError::InvalidState(format!(
                        "scouting assignment targets missing nation {nation_id}"
                    )));
                }
            }
            if let Some(league_id) = assignment.target_league {
                let league = self.world.league(league_id).ok_or_else(|| {
                    CareerError::InvalidState(format!(
                        "scouting assignment targets missing league {league_id}"
                    ))
                })?;
                if assignment
                    .target_nation
                    .is_some_and(|nation_id| nation_id != league.nation_id)
                {
                    return Err(CareerError::InvalidState(format!(
                        "scouting assignment targets league {league_id} outside its nation"
                    )));
                }
            }
            if assignment.days_until_evaluation > 60 {
                return Err(CareerError::InvalidState(format!(
                    "scouting assignment for scout {scout_id} has an implausible countdown"
                )));
            }
        }
        for report in &self.scouting_reports {
            if report.id == 0 || report.id >= self.next_scouting_report_id {
                return Err(CareerError::InvalidState(format!(
                    "scouting report {} is newer than the next id",
                    report.id
                )));
            }
            if self.world.player(report.player_id).is_none() {
                return Err(CareerError::InvalidState(format!(
                    "scouting report {} references missing player {}",
                    report.id, report.player_id
                )));
            }
            if report.ability_low == 0
                || report.ability_high > 200
                || report.ability_low > report.ability_high
            {
                return Err(CareerError::InvalidState(format!(
                    "scouting report {} has an invalid ability band",
                    report.id
                )));
            }
            if !(2..=3).contains(&report.bullets()) {
                return Err(CareerError::InvalidState(format!(
                    "scouting report {} has {} pros/cons bullets",
                    report.id,
                    report.bullets()
                )));
            }
        }
        for player_id in &self.transfer_list {
            let player = self.world.player(*player_id).ok_or_else(|| {
                CareerError::InvalidState(format!(
                    "transfer list references missing player {player_id}"
                ))
            })?;
            if player.club_id.is_none() {
                return Err(CareerError::InvalidState(format!(
                    "free agent {player_id} is on a transfer list"
                )));
            }
        }
        for (player_id, discount) in &self.fire_sale_listings {
            let player = self.world.player(*player_id).ok_or_else(|| {
                CareerError::InvalidState(format!(
                    "fire-sale listing references missing player {player_id}"
                ))
            })?;
            if player.club_id.is_none() || !(1..=100).contains(discount) {
                return Err(CareerError::InvalidState(format!(
                    "fire-sale listing for player {player_id} is malformed"
                )));
            }
        }
        if self.manager_reputation == 0 || self.manager_reputation > 20 {
            return Err(CareerError::InvalidState(
                "manager reputation must be between 1 and 20".to_string(),
            ));
        }
        let mut manager_ids: HashSet<AiManagerId> = HashSet::new();
        let mut managed_clubs: HashSet<ClubId> = HashSet::new();
        for manager in &self.ai_managers {
            if manager.id == 0 || !manager_ids.insert(manager.id) {
                return Err(CareerError::InvalidState(format!(
                    "AI manager {} has an invalid or duplicate id",
                    manager.id
                )));
            }
            if manager.name.trim().is_empty() {
                return Err(CareerError::InvalidState(format!(
                    "AI manager {} has an empty name",
                    manager.id
                )));
            }
            if let Some(club_id) = manager.club_id {
                if self.world.club(club_id).is_none() || club_id == self.user_club_id {
                    return Err(CareerError::InvalidState(format!(
                        "AI manager {} references invalid club {club_id}",
                        manager.id
                    )));
                }
                if !managed_clubs.insert(club_id) {
                    return Err(CareerError::InvalidState(format!(
                        "multiple AI managers are assigned to club {club_id}"
                    )));
                }
            }
        }
        for manager_id in self.manager_h2h.keys() {
            if !manager_ids.contains(manager_id) {
                return Err(CareerError::InvalidState(format!(
                    "head-to-head record references missing manager {manager_id}"
                )));
            }
        }
        for manager in &self.ai_managers {
            if let Some(club_id) = manager.mentor_club_id {
                if self.world.club(club_id).is_none() {
                    return Err(CareerError::InvalidState(format!(
                        "AI manager {} references missing mentor club {club_id}",
                        manager.id
                    )));
                }
            }
        }
        for club_id in &self.user_managed_clubs {
            if self.world.club(*club_id).is_none() {
                return Err(CareerError::InvalidState(format!(
                    "managed club history references missing club {club_id}"
                )));
            }
        }
        for record in &self.former_club_players {
            if self.world.club(record.club_id).is_none() {
                return Err(CareerError::InvalidState(format!(
                    "former player index references missing club {}",
                    record.club_id
                )));
            }
            if record.player_id == 0 || record.player_name.trim().is_empty() {
                return Err(CareerError::InvalidState(
                    "former player index has a malformed player".to_string(),
                ));
            }
            if !record.avg_rating.is_finite() {
                return Err(CareerError::InvalidState(format!(
                    "former player {} has a non-finite average rating",
                    record.player_id
                )));
            }
        }
        for offer in &self.job_offers {
            if offer.id == 0 || offer.id >= self.next_job_offer_id.max(1) {
                return Err(CareerError::InvalidState(format!(
                    "job offer {} is newer than the next id",
                    offer.id
                )));
            }
            if self.world.club(offer.club_id).is_none() || offer.club_id == self.user_club_id {
                return Err(CareerError::InvalidState(format!(
                    "job offer {} references invalid club {}",
                    offer.id, offer.club_id
                )));
            }
            if offer.expires_on < offer.offered_on {
                return Err(CareerError::InvalidState(format!(
                    "job offer {} expires before it was offered",
                    offer.id
                )));
            }
            if let Some(former_club_id) = offer.former_club_id {
                if self.world.club(former_club_id).is_none() {
                    return Err(CareerError::InvalidState(format!(
                        "job offer {} references missing former club {former_club_id}",
                        offer.id
                    )));
                }
            }
        }
        for record in &self.world_event_history {
            if record.season > self.season_start_year {
                return Err(CareerError::InvalidState(
                    "a world event record references an invalid season".to_string(),
                ));
            }
            if record.kind.is_economic_weather() {
                if record.club_id != 0 {
                    return Err(CareerError::InvalidState(
                        "an economic weather record must not reference a club".to_string(),
                    ));
                }
                if record
                    .nation_id
                    .is_some_and(|nation_id| self.world.nation(nation_id).is_none())
                {
                    return Err(CareerError::InvalidState(
                        "an economic weather record references a missing nation".to_string(),
                    ));
                }
            } else if self.world.club(record.club_id).is_none() {
                return Err(CareerError::InvalidState(
                    "a world event record references an invalid club".to_string(),
                ));
            }
        }
        if self.board_confidence.score < 0 || self.board_confidence.score > 100 {
            return Err(CareerError::InvalidState(
                "board confidence must be between 0 and 100".to_string(),
            ));
        }
        if self.pending_stadium_discount_pct > 25 {
            return Err(CareerError::InvalidState(
                "stadium chapter discount must not exceed 25 percent".to_string(),
            ));
        }
        if let Some(chapter) = &self.active_chapter {
            if chapter.end_season < chapter.start_season
                || chapter.end_season - chapter.start_season != 2
                || chapter.progress_pct > 100
            {
                return Err(CareerError::InvalidState(
                    "the active board chapter is malformed".to_string(),
                ));
            }
        }
        for coefficient in &self.nation_coefficients {
            if self.world.nation(coefficient.nation_id).is_none()
                || !coefficient.points.is_finite()
                || coefficient.points < 0.0
                || coefficient.season > self.season_start_year
            {
                return Err(CareerError::InvalidState(
                    "a nation coefficient record is malformed".to_string(),
                ));
            }
        }
        for (nation_id, state) in &self.nation_dynamics {
            if self.world.nation(*nation_id).is_none()
                || !(8800..=11200).contains(&state.broadcast_multiplier_bp)
            {
                return Err(CareerError::InvalidState(
                    "nation dynamic state is out of bounds".to_string(),
                ));
            }
        }
        for pair in self.season_wrapped_summaries.windows(2) {
            if pair[0].season_start_year >= pair[1].season_start_year {
                return Err(CareerError::InvalidState(
                    "season wrapped summaries are not in season order".to_string(),
                ));
            }
        }
        if let Some(last) = self.season_wrapped_summaries.last() {
            if last.season_start_year >= self.season_start_year {
                return Err(CareerError::InvalidState(
                    "a season wrapped summary is not in the past".to_string(),
                ));
            }
        }
        let mut loaned_players: HashSet<PlayerId> = HashSet::new();
        let mut incoming_loans: HashMap<ClubId, u32> = HashMap::new();
        for loan in &self.loans {
            if !loaned_players.insert(loan.player_id) {
                return Err(CareerError::InvalidState(format!(
                    "player {} is loaned twice",
                    loan.player_id
                )));
            }
            let Some(player) = self.world.player(loan.player_id) else {
                return Err(CareerError::InvalidState(format!(
                    "loan references missing player {}",
                    loan.player_id
                )));
            };
            if self.world.club(loan.parent_club_id).is_none()
                || self.world.club(loan.borrowing_club_id).is_none()
                || loan.parent_club_id == loan.borrowing_club_id
            {
                return Err(CareerError::InvalidState(format!(
                    "loan for player {} has invalid clubs",
                    loan.player_id
                )));
            }
            if player.club_id != Some(loan.borrowing_club_id) {
                return Err(CareerError::InvalidState(format!(
                    "loaned player {} is not at the borrowing club",
                    loan.player_id
                )));
            }
            if !LOAN_WAGE_SHARE_OPTIONS.contains(&loan.wage_share_pct) {
                return Err(CareerError::InvalidState(format!(
                    "loan for player {} has an invalid wage share",
                    loan.player_id
                )));
            }
            if loan.optional_buy_fee.is_some_and(|fee| fee <= 0) {
                return Err(CareerError::InvalidState(format!(
                    "loan for player {} has an invalid buy option",
                    loan.player_id
                )));
            }
            let count = incoming_loans.entry(loan.borrowing_club_id).or_insert(0);
            *count += 1;
            if *count > MAX_INCOMING_LOANS_PER_CLUB {
                return Err(CareerError::InvalidState(format!(
                    "club {} exceeds the incoming loan cap",
                    loan.borrowing_club_id
                )));
            }
        }
        for offer in &self.loan_offers {
            if offer.id == 0 || offer.id >= self.next_loan_offer_id.max(1) {
                return Err(CareerError::InvalidState(format!(
                    "loan offer {} is newer than the next id",
                    offer.id
                )));
            }
            if self.world.player(offer.player_id).is_none()
                || self.world.club(offer.from_club_id).is_none()
                || self.world.club(offer.to_club_id).is_none()
                || !LOAN_WAGE_SHARE_OPTIONS.contains(&offer.wage_share_pct)
            {
                return Err(CareerError::InvalidState(format!(
                    "loan offer {} is malformed",
                    offer.id
                )));
            }
        }
        let mut pending_players: HashSet<PlayerId> = HashSet::new();
        for transfer in &self.pending_transfers {
            if !pending_players.insert(transfer.player_id) {
                return Err(CareerError::InvalidState(format!(
                    "player {} has two pending pre-contracts",
                    transfer.player_id
                )));
            }
            let Some(player) = self.world.player(transfer.player_id) else {
                return Err(CareerError::InvalidState(format!(
                    "pending transfer references missing player {}",
                    transfer.player_id
                )));
            };
            if self.world.club(transfer.from_club_id).is_none()
                || self.world.club(transfer.to_club_id).is_none()
                || transfer.from_club_id == transfer.to_club_id
                || player.club_id != Some(transfer.from_club_id)
                || !(1..=5).contains(&transfer.contract_years)
                || transfer.wage == 0
            {
                return Err(CareerError::InvalidState(format!(
                    "pending transfer for player {} is malformed",
                    transfer.player_id
                )));
            }
        }
        for player_id in &self.loan_list {
            let Some(player) = self.world.player(*player_id) else {
                return Err(CareerError::InvalidState(format!(
                    "loan list references missing player {player_id}"
                )));
            };
            if player.club_id.is_none() || loaned_players.contains(player_id) {
                return Err(CareerError::InvalidState(format!(
                    "player {player_id} cannot be on the loan list"
                )));
            }
        }
        for record in &self.transfer_history {
            if record.fee < 0 || record.value <= 0 || record.player_id == 0 {
                return Err(CareerError::InvalidState(
                    "a transfer history record is malformed".to_string(),
                ));
            }
        }
        if let Some(last) = self.season_summaries.last() {
            if last.season_start_year >= self.season_start_year {
                return Err(CareerError::InvalidState(
                    "a completed season summary is not in the past".to_string(),
                ));
            }
        }
        for pair in self.economy_reports.windows(2) {
            if pair[0].season_start_year >= pair[1].season_start_year {
                return Err(CareerError::InvalidState(
                    "economy reports are not in season order".to_string(),
                ));
            }
        }
        for pair in self.identity_history.windows(2) {
            if pair[0].season_start_year >= pair[1].season_start_year {
                return Err(CareerError::InvalidState(
                    "identity history is not in season order".to_string(),
                ));
            }
        }
        if let Some(last) = self.identity_history.last() {
            if last.season_start_year >= self.season_start_year {
                return Err(CareerError::InvalidState(
                    "an archived identity season is not in the past".to_string(),
                ));
            }
        }
        for (first, second) in self.pair_starts.keys() {
            if first >= second {
                return Err(CareerError::InvalidState(format!(
                    "pair starts key ({first}, {second}) is not canonical"
                )));
            }
        }
        for (mentee_id, mentor_id) in &self.mentor_assignments {
            let mentee = self.world.player(*mentee_id).ok_or_else(|| {
                CareerError::InvalidState(format!(
                    "mentoring assignment references missing player {mentee_id}"
                ))
            })?;
            let mentor = self.world.player(*mentor_id).ok_or_else(|| {
                CareerError::InvalidState(format!(
                    "mentoring assignment references missing mentor {mentor_id}"
                ))
            })?;
            if mentee.club_id.is_none() || mentee.club_id != mentor.club_id {
                return Err(CareerError::InvalidState(format!(
                    "mentoring pair {mentee_id}->{mentor_id} is not at the same club"
                )));
            }
        }

        Ok(())
    }
}

#[derive(Debug)]
pub(crate) enum TransferVerdict {
    Accept,
    Counter(TransferTerms, String),
    Reject(String),
}

struct AiTarget {
    player_id: PlayerId,
    seller_id: Option<ClubId>,
    fee: i64,
    wage: u32,
    years: u8,
    role: SquadRole,
    trigger_release_clause: bool,
}

fn role_for_ai_target(shape: &SquadShape, player: &Player) -> SquadRole {
    if player.hidden.current_ability as u16 >= shape.average_ability + 22 {
        SquadRole::KeyPlayer
    } else if player.hidden.current_ability as u16 >= shape.average_ability + 8 {
        SquadRole::FirstTeam
    } else if player.age <= 22 && player.hidden.potential > player.hidden.current_ability + 20 {
        SquadRole::Prospect
    } else {
        SquadRole::Rotation
    }
}

fn validate_manager_name(name: &str) -> Result<&str, CareerError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(CareerError::InvalidManagerName);
    }
    Ok(name)
}

fn round_fee(value: f64) -> i64 {
    ((value / 5_000.0).round() as i64) * 5_000
}

/// Deterministic roll for non-core side activity (loans, Bosman hunting). It
/// never consumes the career RNG stream, so these extra markets cannot shift
/// match simulation, youth intake, or the main transfer market.
fn side_activity_hash(seed: u64, date: GameDate, salt: u64) -> u64 {
    let day_salt =
        (u64::from(date.year()) << 32) ^ (u64::from(date.month()) << 16) ^ u64::from(date.day());
    deadline_mix(seed ^ day_salt, date.day(), salt)
}

fn side_activity_chance(seed: u64, date: GameDate, salt: u64, percent: u64) -> bool {
    side_activity_hash(seed, date, salt) % 100 < percent
}

fn side_activity_index(seed: u64, date: GameDate, salt: u64, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        (side_activity_hash(seed, date, salt) % len as u64) as usize
    }
}

/// Deterministic hash for deadline-day presentation and panic bids. It never
/// touches the career RNG, so extra deadline activity cannot shift match or
/// transfer randomness elsewhere in the season.
fn deadline_mix(seed: u64, beat: u8, salt: u64) -> u64 {
    let mut z = seed
        ^ u64::from(beat).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9)
        ^ 0xD1B5_4A32_D192_ED03;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Short position-group code used in award details.
fn position_group_code(group: PositionGroup) -> &'static str {
    match group {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "FWD",
    }
}

fn release_bucket(player: &Player) -> u8 {
    // Only clearly finished players leave first. Keeping 32-34 year-olds in the
    // pool prevents the prime cohort from swallowing the whole league as the
    // academy starts feeding the first team.
    if player.age >= 35 {
        0
    } else if player.age <= 21
        && player.hidden.potential < player.hidden.current_ability.saturating_add(15)
    {
        1
    } else {
        2
    }
}

fn retirement_chance(player: &Player, has_club: bool) -> u32 {
    let goalkeeper = player.position == crate::Position::Goalkeeper;
    let age = player.age;
    let mut chance = if goalkeeper {
        if has_club {
            match age {
                33 => 3,
                34 => 10,
                35 => 25,
                36 => 55,
                37 => 85,
                38.. => 100,
                _ => 0,
            }
        } else {
            match age {
                31 => 10,
                32 => 20,
                33 => 35,
                34 => 55,
                35 => 75,
                36.. => 100,
                _ => 0,
            }
        }
    } else if has_club {
        match age {
            31 => 5,
            32 => 15,
            33 => 30,
            34 => 55,
            35 => 75,
            36 => 90,
            37.. => 100,
            _ => 0,
        }
    } else {
        match age {
            29 => 10,
            30 => 20,
            31 => 35,
            32 => 50,
            33 => 65,
            34 => 80,
            35.. => 100,
            _ => 0,
        }
    };
    if age >= 33 && player.attributes.pace <= 10 {
        chance += 10;
    }
    if age >= 33 && player.attributes.stamina <= 9 {
        chance += 5;
    }
    chance.min(100)
}

fn group_label(group: crate::PositionGroup) -> &'static str {
    match group {
        crate::PositionGroup::Goalkeeper => "goalkeeper",
        crate::PositionGroup::Defence => "defence",
        crate::PositionGroup::Midfield => "midfield",
        crate::PositionGroup::Attack => "attack",
    }
}

fn group_index(group: crate::PositionGroup) -> usize {
    match group {
        crate::PositionGroup::Goalkeeper => 0,
        crate::PositionGroup::Defence => 1,
        crate::PositionGroup::Midfield => 2,
        crate::PositionGroup::Attack => 3,
    }
}

fn minimum_for_group_index(index: usize) -> u32 {
    match index {
        0 => 2,
        1 => 6,
        2 => 6,
        _ => 3,
    }
}

fn academy_goals(attack_average: f64, defence_average: f64, rng: &mut SplitMix64) -> u8 {
    let edge = (attack_average - defence_average) / 55.0;
    let expected = (1.30 + edge).clamp(0.25, 3.6);
    let noise = f64::from(rng.range_i32(-55, 55)) / 100.0;
    (expected + noise).round().clamp(0.0, 7.0) as u8
}

fn pick_academy_scorer(
    world: &World,
    players: &[PlayerId],
    rng: &mut SplitMix64,
) -> Option<PlayerId> {
    let weighted: Vec<(PlayerId, u32)> = players
        .iter()
        .filter_map(|player_id| {
            let player = world.player(*player_id)?;
            let weight = match player.position.group() {
                PositionGroup::Goalkeeper => return None,
                PositionGroup::Defence => 1,
                PositionGroup::Midfield => 3,
                PositionGroup::Attack => 6,
            };
            Some((
                *player_id,
                weight + u32::from(player.attributes.finishing) / 4,
            ))
        })
        .collect();
    let total: u32 = weighted.iter().map(|(_, weight)| *weight).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.range_u32(0, total.saturating_sub(1));
    for (player_id, weight) in weighted {
        if roll < weight {
            return Some(player_id);
        }
        roll -= weight;
    }
    None
}

fn attribute_mut(attributes: &mut crate::Attributes, index: usize) -> &mut u8 {
    match index {
        0 => &mut attributes.finishing,
        1 => &mut attributes.passing,
        2 => &mut attributes.dribbling,
        3 => &mut attributes.tackling,
        4 => &mut attributes.marking,
        5 => &mut attributes.crossing,
        6 => &mut attributes.goalkeeping,
        7 => &mut attributes.decisions,
        8 => &mut attributes.vision,
        9 => &mut attributes.composure,
        10 => &mut attributes.work_rate,
        11 => &mut attributes.leadership,
        12 => &mut attributes.pace,
        13 => &mut attributes.stamina,
        _ => &mut attributes.strength,
    }
}

fn development_fields(position: crate::Position) -> &'static [usize] {
    match position.group() {
        crate::PositionGroup::Goalkeeper => &[6, 7, 9, 11, 13],
        crate::PositionGroup::Defence => &[3, 4, 14, 7, 12, 13],
        crate::PositionGroup::Midfield => &[1, 8, 13, 10, 7, 2],
        crate::PositionGroup::Attack => &[0, 2, 12, 9, 1],
    }
}

fn grow_towards(player: &mut Player, target: u8, rng: &mut SplitMix64) {
    let fields = development_fields(player.position);
    let mut guard = 0;
    while player.hidden.current_ability < target && guard < 64 {
        guard += 1;
        let index = fields[rng.range_usize(0, fields.len() - 1)];
        let value = attribute_mut(&mut player.attributes, index);
        if *value < 20 {
            *value += 1;
        }
        player.hidden.current_ability = player.attributes.position_ability(player.position);
    }
    player.hidden.current_ability = player
        .hidden
        .current_ability
        .min(player.hidden.potential)
        .max(1);
}

fn decline_physical(player: &mut Player, amount: u8) {
    if amount == 0 {
        return;
    }
    let target = player.hidden.current_ability.saturating_sub(amount);
    let fields = [12usize, 13, 14];
    let mut guard = 0;
    while player.hidden.current_ability > target && guard < 48 {
        guard += 1;
        let index = fields[guard % fields.len()];
        let value = attribute_mut(&mut player.attributes, index);
        if *value > 1 {
            *value -= 1;
        }
        player.hidden.current_ability = player.attributes.position_ability(player.position);
    }
    player.hidden.potential = player.hidden.potential.max(player.hidden.current_ability);
}

struct CommitOutcome {
    ratings: Vec<PlayerMatchRating>,
    milestones: Vec<PlayerMilestone>,
    record_changes: Vec<ClubRecordChange>,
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
    use crate::Formation;

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn a_fresh_world_triggers_no_attribute_drift_backfill() {
        let mut game = game();
        for player in &game.world.players {
            assert_eq!(
                u32::from(player.hidden.current_ability),
                u32::from(crate::implied_ca_from_attributes(player)),
                "{} starts with CA/attribute drift",
                player.name
            );
        }
        assert_eq!(game.backfill_player_attribute_drift(), 0);
        assert_eq!(game.ensure_support_data(), 0);
    }

    #[test]
    fn a_hand_edited_player_is_rescaled_by_support_data_backfill() {
        let mut game = game();
        let club_id = game.user_club_id;
        let player_id = game
            .world
            .players_of_club(club_id)
            .find(|player| player.position.group() == PositionGroup::Attack)
            .expect("an attacking player")
            .id;
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .expect("player");
            player.attributes = Attributes {
                finishing: 13,
                passing: 13,
                dribbling: 13,
                tackling: 13,
                marking: 13,
                crossing: 13,
                goalkeeping: 4,
                decisions: 13,
                vision: 13,
                composure: 13,
                work_rate: 13,
                leadership: 13,
                pace: 13,
                stamina: 13,
                strength: 13,
            };
            player.hidden.current_ability = 190;
            player.hidden.potential = 190;
        }
        let player = game.world.player(player_id).expect("player");
        assert_eq!(crate::implied_ca_from_attributes(player), 130);
        let drift = player
            .hidden
            .current_ability
            .abs_diff(crate::implied_ca_from_attributes(player));
        assert!(drift >= crate::CA_ATTRIBUTE_DRIFT_THRESHOLD);

        assert_eq!(game.ensure_support_data(), 1);

        let player = game.world.player(player_id).expect("repaired player");
        assert_eq!(crate::implied_ca_from_attributes(player), 190);
        assert_eq!(player.hidden.current_ability, 190);
        // The outfield silhouette holds: role attributes land in the 17-20
        // band while goalkeeping, which carries no outfield weight, is kept.
        assert_eq!(player.attributes.goalkeeping, 4);
        assert!((17..=20).contains(&player.attributes.finishing));
        assert!((17..=20).contains(&player.attributes.dribbling));
        assert!((17..=20).contains(&player.attributes.pace));
        assert!((17..=20).contains(&player.attributes.composure));
        // The repair is idempotent, so loading the same save twice is quiet.
        assert_eq!(game.ensure_support_data(), 0);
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
        assert!(game
            .inbox
            .iter()
            .any(|item| item.kind == InboxKind::SponsorOffer));
        game.validate().expect("new game is valid");
    }

    #[test]
    fn continue_stops_at_the_month_end_then_the_user_match() {
        let mut game = game();

        // The summer market can interrupt July with a bid. Reject any bid so the
        // test still reaches the month-end stop it is meant to exercise.
        let mut days = 0u32;
        loop {
            let report = game.advance_day().expect("continue");
            days = days.saturating_add(report.days_advanced);
            if report.stop == Some(StopReason::TransferOffer) {
                let offers: Vec<u64> = game
                    .active_transfer_offers()
                    .into_iter()
                    .map(|offer| offer.id)
                    .collect();
                for offer_id in offers {
                    game.respond_to_transfer_offer(offer_id, false)
                        .expect("reject bid");
                }
                continue;
            }
            if report.stop == Some(StopReason::InjuryToStarter) {
                continue;
            }
            assert_eq!(report.stop, Some(StopReason::MonthEnd));
            assert_eq!(report.to.to_iso(), "2025-08-01");
            break;
        }
        assert_eq!(days, 31);
        // The board update always lands, and the summer market may also send
        // bids or scouting news during July.
        assert!(game
            .inbox
            .iter()
            .any(|item| item.kind == InboxKind::BoardUpdate));
        assert!(!game.inbox.is_empty());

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
    fn ai_matchday_tactics_use_seeded_identity_and_opponent_context() {
        let game = game();
        let ai_clubs: Vec<ClubId> = game
            .world
            .clubs
            .iter()
            .filter(|club| club.id != game.user_club_id)
            .map(|club| club.id)
            .collect();
        let home_id = ai_clubs[0];
        let away_id = ai_clubs
            .iter()
            .copied()
            .find(|club_id| *club_id != home_id && *club_id != game.user_club_id)
            .expect("a second AI club");
        let tactics = game.tactics_for_club(home_id, Some(away_id));
        assert_eq!(tactics, game.tactics_for_club(home_id, Some(away_id)));
        let identity = game.club_identity(home_id);
        let own_reputation = game.world.club(home_id).expect("club").reputation;
        let opponent_reputation = game.world.club(away_id).expect("club").reputation;
        let edge = i16::from(own_reputation).saturating_sub(i16::from(opponent_reputation)) as i8;
        assert_eq!(
            tactics,
            ai_tactics_for_identity(&identity, default_formation_for_club(home_id), edge)
        );
        let team = game
            .build_team_against(home_id, Some(away_id))
            .expect("AI team sheet");
        assert_eq!(team.tactics, tactics);
        assert!(ai_clubs.iter().any(|club_id| {
            let club_tactics = game.tactics_for_club(*club_id, None);
            club_tactics != Tactics::with_formation(club_tactics.formation)
        }));
    }

    #[test]
    fn live_and_instant_matches_produce_the_same_result() {
        let mut live = game();
        let mut instant = game();

        let instant_report = advance_until_user_match(&mut instant);
        let _pending = advance_to_pending_match(&mut live);
        let fixture_id = live.pending_user_fixture().expect("pending fixture").id;
        let setup = live.live_match_setup(fixture_id).expect("live match setup");
        let report = crate::simulate_match(setup.config.clone()).expect("live match simulates");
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
    fn instant_result_substitutes_fatigued_user_starters_under_high_pressing() {
        let mut game = game();
        let tactics = Tactics::new(
            crate::Formation::ThreeFiveTwo,
            crate::Mentality::Attacking,
            crate::PassingStyle::Short,
            crate::Pressing::High,
        )
        .marking(crate::Marking::Mixed);
        game.set_user_tactics(tactics, None)
            .expect("high-press tactics accepted");
        let report = advance_until_user_match(&mut game);
        let summary = report.user_match.expect("user match summary");
        let user_side = if summary.home_club_id == game.user_club_id {
            TeamSide::Home
        } else {
            TeamSide::Away
        };
        let detail = game
            .match_details
            .get(&summary.fixture_id)
            .expect("match detail persisted");
        let user_subs = detail
            .events
            .iter()
            .filter(|event| event.kind == "substitution" && event.side == Some(user_side))
            .count();
        assert!(
            user_subs >= 1,
            "instant result should rotate tired high-press starters, made {user_subs} subs"
        );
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
    #[ignore = "slow full-season simulation; runs in the nightly workflow"]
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
    #[ignore = "slow full-season simulation; runs in the nightly workflow"]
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
                Some(StopReason::TransferDeadline) => {}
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
        )
        .marking(crate::Marking::ManMarking);
        let bench_player = game
            .world
            .senior_players_of_club(game.user_club_id)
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
    fn legacy_save_without_marking_defaults_to_mixed() {
        let game = game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        value
            .get_mut("user_tactics")
            .and_then(|tactics| tactics.as_object_mut())
            .expect("user tactics object")
            .remove("marking");
        let restored: Game = serde_json::from_value(value).expect("legacy save loads");
        assert_eq!(restored.user_tactics.marking, crate::Marking::Mixed);
        assert_eq!(restored.user_tactics, game.user_tactics);
        restored.validate().expect("legacy tactics state is valid");
    }

    #[test]
    fn scouting_reveals_attributes_after_three_to_seven_days() {
        let mut game = game();
        let target = game
            .world
            .players
            .iter()
            .find(|player| {
                player
                    .club_id
                    .and_then(|club_id| game.world.club(club_id))
                    .is_some_and(|club| club.league_id != game.user_league_id())
            })
            .map(|player| player.id)
            .expect("a player outside the user league");
        let before = game.player_knowledge(target).expect("knowledge");
        assert!(!before.fully_scouted);
        assert!(before.ability_low < before.ability_high);

        let days = game.start_scouting(target).expect("scouting brief");
        assert!((3..=7).contains(&days));
        game.advance_days(u32::from(days)).expect("scout completes");

        let after = game.player_knowledge(target).expect("knowledge");
        assert!(game.scouted_players.contains(&target));
        assert!(after.fully_scouted);
        assert_eq!(after.ability_low, after.ability_high);
        game.validate().expect("scouting state is valid");
    }

    #[test]
    fn scout_cap_is_enforced_and_tied_to_scouting_level() {
        let mut game = game();
        let club_id = game.user_club_id;
        let facilities_index = game
            .world
            .facilities
            .iter()
            .position(|facilities| facilities.club_id == club_id)
            .expect("user facilities exist");
        // Keep at most the level-1 cap of two scouts before testing.
        let mut seen = 0usize;
        for member in &mut game.world.staff {
            if member.club_id == Some(club_id) && member.role == StaffRole::Scout {
                seen += 1;
                if seen > 2 {
                    member.club_id = None;
                }
            }
        }
        game.world.facilities[facilities_index].scouting_level = 1;
        assert_eq!(game.scout_cap(club_id), 2);
        assert_eq!(game.scout_count(club_id), 2);
        let free_scout = game
            .world
            .staff
            .iter()
            .find(|member| member.role == StaffRole::Scout && member.club_id.is_none())
            .map(|member| member.id)
            .expect("a free-agent scout exists");
        let error = game
            .hire_staff(free_scout, club_id)
            .expect_err("cap must reject another scout");
        assert!(error.to_string().contains("scouting network"), "{error}");
        assert_eq!(game.scout_count(club_id), 2);

        let project = game
            .start_facility_upgrade(club_id, FacilityTrack::ScoutingNetwork)
            .expect("scouting network upgrade starts");
        let days = game.date.days_until(project.completion_date);
        game.advance_days(days).expect("upgrade completes");
        assert_eq!(game.club_facilities(club_id).scouting_level, 2);
        assert_eq!(game.scout_cap(club_id), 3);
        game.hire_staff(free_scout, club_id)
            .expect("level 2 unlocks a third scout");
        assert_eq!(game.scout_count(club_id), 3);
        game.validate().expect("scout cap state is valid");
    }

    #[test]
    fn scouting_assignment_produces_narrowed_graded_reports() {
        let mut game = game();
        let club_id = game.user_club_id;
        let scout = game
            .best_scout(club_id)
            .cloned()
            .expect("user club has a scout");
        let target_nation = game
            .world
            .nations
            .iter()
            .map(|nation| nation.id)
            .find(|nation_id| {
                game.world
                    .nation(*nation_id)
                    .is_some_and(|nation| nation.id != game.user_club().nation_id)
            })
            .expect("a foreign nation exists");
        let mut focus = ScoutingAssignment::new(scout.id);
        focus.target_nation = Some(target_nation);
        focus.position_group = crate::ScoutingPositionGroup::Any;
        focus.age_bracket = crate::ScoutingAgeBracket::Any;
        let assigned = game
            .set_scouting_assignment(scout.id, focus)
            .expect("assignment accepted");
        assert!(!assigned.paused);
        assert!(assigned.days_until_evaluation <= 3);

        game.advance_days(7).expect("a week of scouting runs");
        assert!(
            !game.scouting_reports.is_empty(),
            "assignment should file reports"
        );
        let report = game.scouting_reports.last().expect("report").clone();
        let player = game
            .world
            .player(report.player_id)
            .expect("report references a live player");
        assert_eq!(player.nation_id, target_nation);
        assert!((2..=3).contains(&report.bullets()), "{:?}", report);
        assert!(!report.pros.is_empty() && !report.cons.is_empty());
        assert!(!report.potential_band.label().is_empty());
        assert!(report.estimated_fee >= 0 && report.estimated_wage > 0);
        let baseline_spread = 15 + (report.player_id % 5) as u8;
        assert!(
            report.ability_spread < baseline_spread,
            "report must narrow the CA band"
        );
        assert!(report.ability_high - report.ability_low < baseline_spread * 2);
        assert!(report.attribute_spread < 5 + (report.player_id % 2) as u8);
        let knowledge = game
            .player_knowledge(report.player_id)
            .expect("player knowledge");
        assert!(!knowledge.fully_scouted);
        assert_eq!(knowledge.ability_low, report.ability_low);
        assert_eq!(knowledge.ability_high, report.ability_high);
        assert_eq!(knowledge.attributes_low, report.attributes_low);

        let assignment = game
            .scouting_assignments
            .get(&scout.id)
            .expect("assignment persists");
        assert!(assignment.reports_filed >= 1);
        // Weekly digests summarize A/B discoveries; assignments never spam
        // individual player emails.
        for _ in 0..6 {
            if game
                .inbox
                .iter()
                .any(|item| item.headline.starts_with("Scouting digest:"))
            {
                break;
            }
            game.advance_days(7).expect("another scouting week");
        }
        let found_digest = game
            .inbox
            .iter()
            .any(|item| item.headline.starts_with("Scouting digest:"));
        let has_grade_ab = game
            .scouting_reports
            .iter()
            .any(|entry| matches!(entry.grade, ScoutGrade::A | ScoutGrade::B));
        assert!(found_digest || !has_grade_ab);
        assert!(!game
            .inbox
            .iter()
            .any(|item| item.headline.starts_with("Scout report:")));
        game.validate().expect("scouting report state is valid");
        let json = serde_json::to_string(&game).expect("serialize");
        let restored: Game = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(restored.scouting_reports, game.scouting_reports);
        assert_eq!(restored.scouting_assignments, game.scouting_assignments);
    }

    #[test]
    fn legacy_save_receives_deterministic_scouting_defaults() {
        let game = game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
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
            if let Some(facilities) = world.get_mut("facilities").and_then(|v| v.as_array_mut()) {
                for facility in facilities {
                    if let Some(facility) = facility.as_object_mut() {
                        facility.remove("scouting_level");
                    }
                }
            }
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let mut legacy: Game = serde_json::from_str(&legacy_json).expect("legacy parses");
        legacy.ensure_support_data();
        legacy
            .validate()
            .expect("legacy save is valid after seeding");
        for club in &legacy.world.clubs {
            let facilities = legacy.club_facilities(club.id);
            assert_eq!(
                facilities.scouting_level,
                crate::default_scouting_level(club.reputation)
            );
            let scouts: Vec<_> = legacy
                .world
                .staff_of_club(club.id)
                .filter(|member| member.role == StaffRole::Scout)
                .collect();
            assert!(
                (1..=2).contains(&scouts.len()),
                "{} has {} scouts",
                club.name,
                scouts.len()
            );
            assert!(scouts.len() <= legacy.scout_cap(club.id));
            assert!(scouts.iter().all(|scout| scout.region_specialty.is_some()));
        }
        assert!(legacy.next_scouting_report_id >= 1);
        let staff_snapshot: Vec<(u32, String, Option<u32>)> = legacy
            .world
            .staff
            .iter()
            .filter(|member| member.role == StaffRole::Scout)
            .map(|member| (member.id, member.name.clone(), member.region_specialty))
            .collect();
        legacy.ensure_support_data();
        let again: Vec<(u32, String, Option<u32>)> = legacy
            .world
            .staff
            .iter()
            .filter(|member| member.role == StaffRole::Scout)
            .map(|member| (member.id, member.name.clone(), member.region_specialty))
            .collect();
        assert_eq!(staff_snapshot, again, "seeding must be idempotent");
    }

    #[test]
    fn free_agent_contract_screen_completes_in_one_bid() {
        let mut game = game();
        let free_agent = game
            .world
            .free_agents()
            .find(|player| player.age < 30)
            .cloned()
            .expect("a free agent");
        let demand =
            crate::market::contract_demand(&free_agent, game.user_club(), SquadRole::FirstTeam);
        let id = game
            .submit_transfer_bid(free_agent.id, 0, demand, 3, SquadRole::FirstTeam)
            .expect("free-agent approach");
        game.date = game.date.add_days(2);
        let mut report = DayReport::new(game.date, game.date);
        assert!(game.process_pending_transfer_negotiations(&mut report));
        let negotiation = game
            .transfer_negotiations
            .iter()
            .find(|negotiation| negotiation.id == id)
            .expect("negotiation");
        assert_eq!(negotiation.status, TransferNegotiationStatus::Accepted);
        assert_eq!(
            game.world
                .player(free_agent.id)
                .and_then(|player| player.club_id),
            Some(game.user_club_id)
        );
        assert_eq!(
            game.transfer_history.last().expect("record").kind,
            crate::market::TransferKind::Free
        );
        game.validate().expect("free-agent signing is valid");
    }

    #[test]
    fn ai_transfer_market_moves_players_and_keeps_every_squad_playable() {
        let mut game = game();
        game.advance_days(60).expect("pre-season market");
        assert!(!game.transfer_history.is_empty(), "AI made no transfers");
        assert!(game
            .transfer_history
            .iter()
            .any(|record| record.kind == crate::market::TransferKind::Paid));
        assert!(game
            .transfer_history
            .iter()
            .any(|record| record.kind == crate::market::TransferKind::Free));
        for club in &game.world.clubs {
            let shape = SquadShape::from_world(&game.world, club.id);
            assert!(
                shape.size >= 16,
                "{} has only {} players",
                club.name,
                shape.size
            );
            assert!(
                shape.goalkeepers >= 2,
                "{} has only {} goalkeepers",
                club.name,
                shape.goalkeepers
            );
        }
        for record in &game.transfer_history {
            if record.kind == crate::market::TransferKind::Paid {
                let academy_factory_sale = record.from_club_id.is_some_and(|seller_id| {
                    game.world.club(seller_id).is_some_and(|seller| {
                        seller.charter == Some(crate::charter::ClubCharter::AcademyFactory)
                    })
                }) && record.age <= 23;
                let max_ratio = if academy_factory_sale { 2.2 } else { 1.6 };
                let min_ratio = if academy_factory_sale { 1.75 } else { 0.5 };
                assert!(
                    (min_ratio..=max_ratio).contains(&record.fee_value_ratio()),
                    "{} moved for {:.2}x value",
                    record.player_name,
                    record.fee_value_ratio()
                );
            }
        }
        game.validate().expect("market state is valid");
    }

    fn group_players(game: &Game, group: PositionGroup, count: usize) -> Vec<PlayerId> {
        game.world
            .players
            .iter()
            .filter(|player| player.club_id.is_some() && player.position.group() == group)
            .take(count)
            .map(|player| player.id)
            .collect()
    }

    fn seed_season_line(
        game: &mut Game,
        player_id: PlayerId,
        apps: u16,
        rating: f64,
        goals: u16,
        assists: u16,
        clean_sheets: u16,
    ) {
        let club_id = game
            .world
            .player(player_id)
            .and_then(|player| player.club_id);
        let mut line = PlayerSeasonStats::new(player_id, club_id);
        line.apps = apps;
        line.starts = apps;
        line.minutes = apps.saturating_mul(90);
        line.goals = goals;
        line.assists = assists;
        line.rating_count = apps;
        line.rating_total = rating * f64::from(apps);
        line.clean_sheets = clean_sheets;
        game.player_stats.insert(player_id, line);
    }

    #[test]
    fn player_of_the_season_compares_players_with_positional_peers() {
        let mut game = game();
        game.player_stats.clear();
        let keepers = group_players(&game, PositionGroup::Goalkeeper, 5);
        assert_eq!(keepers.len(), 5);
        for (index, player_id) in keepers.iter().enumerate() {
            let rating = if index == 0 { 7.10 } else { 6.60 };
            let sheets = if index == 0 { 22 } else { 8 };
            seed_season_line(&mut game, *player_id, 34, rating, 0, 1, sheets);
        }
        let strikers = group_players(&game, PositionGroup::Attack, 6);
        assert_eq!(strikers.len(), 6);
        for (index, player_id) in strikers.iter().enumerate() {
            // Striker ratings spread widely, so even the top scorer sits close
            // to his peers in standard deviations.
            let rating = 7.0 + f64::from(u8::try_from(index).expect("index")) * 0.1;
            let goals = if index == 5 { 30 } else { 12 };
            seed_season_line(&mut game, *player_id, 34, rating, goals, 4, 0);
        }

        let winner = game.player_of_season_award().expect("a winner");
        assert_eq!(
            winner.id, keepers[0],
            "the dominant keeper should beat a crowded striker leaderboard"
        );
        assert!(winner.detail.contains("GK"), "{}", winner.detail);
        assert_eq!(winner.goals, 0);
    }

    #[test]
    fn player_of_the_season_ignores_cameos() {
        let mut game = game();
        game.player_stats.clear();
        let keepers = group_players(&game, PositionGroup::Goalkeeper, 4);
        assert_eq!(keepers.len(), 4);
        for (index, player_id) in keepers.iter().enumerate() {
            let apps = if index == 0 { 24 } else { 34 };
            let rating = if index == 0 { 9.5 } else { 6.60 };
            seed_season_line(&mut game, *player_id, apps, rating, 0, 0, 0);
        }
        let midfielders = group_players(&game, PositionGroup::Midfield, 4);
        assert_eq!(midfielders.len(), 4);
        for player_id in &midfielders {
            seed_season_line(&mut game, *player_id, 32, 6.90, 4, 6, 0);
        }

        let winner = game.player_of_season_award().expect("a winner");
        assert_ne!(
            winner.id, keepers[0],
            "a 24-appearance cameo must not be eligible"
        );
        assert!(midfielders.contains(&winner.id));
    }

    #[test]
    fn monthly_awards_use_positional_fairness_and_report_shortlist() {
        let mut game = game();
        let league_id = game.user_league_id();
        let user_club_id = game.user_club_id;
        for fixture in &mut game.world.fixtures {
            if fixture.league_id == league_id
                && fixture.competition == crate::FixtureCompetition::League
                && fixture.date.year() == 2025
                && fixture.date.month() == 8
            {
                fixture.result = Some(if fixture.home_club_id == user_club_id {
                    MatchResult {
                        home_goals: 3,
                        away_goals: 0,
                    }
                } else if fixture.away_club_id == user_club_id {
                    MatchResult {
                        home_goals: 0,
                        away_goals: 3,
                    }
                } else {
                    MatchResult {
                        home_goals: 1,
                        away_goals: 1,
                    }
                });
            }
        }

        let mut keepers: Vec<PlayerId> = game
            .world
            .players
            .iter()
            .filter(|player| {
                player
                    .club_id
                    .and_then(|club_id| game.world.club(club_id))
                    .is_some_and(|club| club.league_id == league_id)
                    && player.position.group() == PositionGroup::Goalkeeper
            })
            .map(|player| player.id)
            .collect();
        assert!(keepers.len() >= 4);
        if let Some(index) = keepers.iter().position(|player_id| {
            game.world
                .player(*player_id)
                .and_then(|player| player.club_id)
                == Some(user_club_id)
        }) {
            keepers.swap(0, index);
        }
        keepers.truncate(5);
        let mut month_stats = BTreeMap::new();
        for (index, player_id) in keepers.iter().enumerate() {
            let club_id = game
                .world
                .player(*player_id)
                .and_then(|player| player.club_id);
            let mut line = PlayerSeasonStats::new(*player_id, club_id);
            line.apps = 4;
            line.starts = 4;
            line.minutes = 360;
            line.rating_count = 4;
            line.rating_total = if index == 0 { 7.10 } else { 6.60 } * 4.0;
            line.clean_sheets = if index == 0 { 4 } else { 1 };
            month_stats.insert(*player_id, line);
        }
        let mut attackers: Vec<PlayerId> = game
            .world
            .players
            .iter()
            .filter(|player| {
                player
                    .club_id
                    .and_then(|club_id| game.world.club(club_id))
                    .is_some_and(|club| club.league_id == league_id)
                    && player.position.group() == PositionGroup::Attack
            })
            .map(|player| player.id)
            .take(6)
            .collect();
        attackers.sort_unstable();
        for (index, player_id) in attackers.iter().enumerate() {
            let club_id = game
                .world
                .player(*player_id)
                .and_then(|player| player.club_id);
            let mut line = PlayerSeasonStats::new(*player_id, club_id);
            line.apps = 4;
            line.starts = 4;
            line.minutes = 360;
            line.rating_count = 4;
            line.rating_total = (7.0 + index as f64 * 0.1) * 4.0;
            line.goals = if index == 5 { 6 } else { 2 };
            line.assists = 1;
            month_stats.insert(*player_id, line);
        }
        game.monthly_player_stats
            .insert("2025-08".to_string(), month_stats);

        let winner_id = keepers[0];
        let morale_before = game.world.player(winner_id).expect("keeper").morale;
        if let Some(player) = game.world.players.iter_mut().find(|p| p.id == winner_id) {
            player.morale = 10.min(morale_before);
        }
        let mut report = DayReport::new(game.date, game.date);
        let announced = game
            .maybe_award_month_end(GameDate::new(2025, 8, 31).expect("valid date"), &mut report);
        assert!(announced, "August had enough league fixtures for awards");
        let awards = game.monthly_awards.last().expect("award record");
        assert_eq!(awards.month_label, "Aug 2025");
        assert_eq!(
            awards.player_of_month.as_ref().map(|p| p.player_id),
            Some(winner_id)
        );
        assert_eq!(awards.player_shortlist.len(), 3);
        assert_eq!(awards.player_shortlist[0].player_id, winner_id);
        assert!(awards
            .player_of_month
            .as_ref()
            .unwrap()
            .detail
            .contains("GK"));
        let manager = awards.manager_of_month.as_ref().expect("manager winner");
        assert_eq!(manager.club_id, user_club_id);
        assert!(manager.detail.contains("PPG"));
        assert!(awards.manager_runner_up.is_some());
        assert!(game.inbox.iter().any(|item| {
            item.kind == InboxKind::MonthlyAwards
                && item.entities.iter().any(|entity| {
                    entity.kind == crate::EntityKind::Player && entity.id == winner_id
                })
                && item
                    .entities
                    .iter()
                    .any(|entity| entity.kind == crate::EntityKind::Club)
        }));
        assert!(game
            .player_honors_for(winner_id)
            .iter()
            .any(|honor| { honor.kind == "player_of_month" && honor.label.contains("Aug 2025") }));
        let winner_club = game
            .world
            .player(winner_id)
            .and_then(|player| player.club_id);
        if winner_club == Some(user_club_id) {
            assert!(game.world.player(winner_id).unwrap().morale > 10);
        }

        let mut sparse_report = DayReport::new(game.date, game.date);
        assert!(!game.maybe_award_month_end(
            GameDate::new(2025, 7, 31).expect("valid date"),
            &mut sparse_report,
        ));
    }

    #[test]
    fn attribute_deltas_are_exact_and_legacy_saves_initialize_lazily() {
        let mut game = game();
        let player_id = game
            .world
            .senior_players_of_club(game.user_club_id)
            .next()
            .expect("user player")
            .id;
        assert!(game.season_attribute_baselines.contains_key(&player_id));
        assert_eq!(game.attribute_deltas_for_player(player_id).total(), 0);

        let baseline = *game.season_attribute_baselines.get(&player_id).unwrap();
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .expect("player exists");
            player.attributes.finishing = if baseline.finishing <= 18 {
                baseline.finishing + 2
            } else {
                baseline.finishing - 2
            };
            player.attributes.pace = if baseline.pace >= 3 {
                baseline.pace - 1
            } else {
                baseline.pace + 1
            };
        }
        let deltas = game.attribute_deltas_for_player(player_id);
        let current = game.world.player(player_id).unwrap().attributes;
        assert_eq!(
            i16::from(deltas.finishing),
            i16::from(current.finishing) - i16::from(baseline.finishing)
        );
        assert_eq!(
            i16::from(deltas.pace),
            i16::from(current.pace) - i16::from(baseline.pace)
        );

        let base = current;
        let mut gain = base;
        gain.finishing = (base.finishing + 1).min(20);
        gain.passing = (base.passing + 1).min(20);
        let gain_deltas = gain.deltas_from(&base);
        assert!(gain_deltas.total() >= 1);
        let mut loss = base;
        loss.pace = base.pace.saturating_sub(2).max(1);
        loss.strength = base.strength.saturating_sub(2).max(1);
        let loss_deltas = loss.deltas_from(&base);
        assert!(loss_deltas.physical_total() < 0);
        assert_eq!(loss_deltas.trend(), -1);

        // A legacy payload with none of the new fields still parses and is
        // lazily backfilled from current attributes on load.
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
        let mut legacy: Game = serde_json::from_value(value).expect("legacy game parses");
        assert!(legacy.season_attribute_baselines.is_empty());
        assert_eq!(legacy.attribute_deltas_for_player(player_id).total(), 0);
        legacy.ensure_support_data();
        assert_eq!(
            legacy.season_attribute_baselines.len(),
            legacy.world.players.len()
        );
        assert_eq!(
            legacy.season_attribute_baselines.get(&player_id).copied(),
            legacy
                .world
                .player(player_id)
                .map(|player| player.attributes)
        );
        legacy.validate().expect("backfilled legacy game is valid");

        // Development notes distinguish growth, peak, and age decline.
        if let Some(player) = legacy.world.players.iter_mut().find(|p| p.id == player_id) {
            player.age = 22;
            player.squad_tier = SquadTier::Senior;
            player.hidden.current_ability = 100;
            player.hidden.potential = 170;
        }
        let young_note = legacy
            .development_note_for_player(legacy.world.player(player_id).unwrap())
            .expect("managed player note");
        assert!(young_note.contains("Training Ground Lv."), "{young_note}");
        if let Some(player) = legacy.world.players.iter_mut().find(|p| p.id == player_id) {
            player.age = 34;
        }
        let veteran_note = legacy
            .development_note_for_player(legacy.world.player(player_id).unwrap())
            .expect("managed player note");
        assert!(
            veteran_note.contains("Age-related physical decline"),
            "{veteran_note}"
        );
    }

    #[test]
    fn deadline_day_advances_beats_and_skips_to_window_close() {
        let mut first = game();
        first.advance_days(61).expect("reach 31 August");
        assert_eq!(first.date.to_iso(), "2025-08-31");
        let state = first.deadline_day.clone().expect("deadline day state");
        assert_eq!(state.beat, 0);
        assert_eq!(state.time_label(), "09:00");
        assert!(!state.feed.is_empty());

        for (expected_beat, expected_time) in [(1u8, "14:00"), (2, "19:00"), (3, "22:00")] {
            let next = first.advance_deadline_beat().expect("advance beat");
            assert_eq!(next.beat, expected_beat);
            assert_eq!(next.time_label(), expected_time);
            assert!(!next.is_closed());
        }
        let closed = first.advance_deadline_beat().expect("close window");
        assert_eq!(closed.beat, 4);
        assert_eq!(closed.time_label(), "23:00");
        assert!(closed.is_closed());
        assert!(closed
            .feed
            .iter()
            .any(|entry| entry.kind == DeadlineFeedKind::WindowClosed));
        assert!(!first.transfer_window_open());
        let idempotent = first.advance_deadline_beat().expect("already closed");
        assert!(idempotent.is_closed());
        first.advance_days(1).expect("leave deadline day");
        assert_eq!(first.date.to_iso(), "2025-09-01");
        assert!(first.deadline_day.is_none());
        first.validate().expect("closed deadline state is valid");

        let mut skipped = game();
        skipped.advance_days(61).expect("reach 31 August");
        let transfers_before = skipped.transfer_history.len();
        let after_skip = skipped.skip_transfer_deadline().expect("skip deadline day");
        assert_eq!(after_skip.beat, 4);
        assert!(after_skip.is_closed());
        assert!(after_skip
            .feed
            .iter()
            .any(|entry| entry.kind == DeadlineFeedKind::WindowClosed));
        assert_eq!(skipped.transfer_history.len(), transfers_before);
        assert!(!skipped.transfer_window_open());
        skipped.validate().expect("skipped deadline state is valid");
    }

    #[test]
    fn manager_of_the_season_rewards_league_overperformance() {
        let mut game = game();
        let league = game.world.leagues[0].id;
        let mut ranking: Vec<(u32, ClubId)> = game
            .world
            .clubs_in_league(league)
            .map(|club| (club.wage_budget, club.id))
            .collect();
        ranking.sort_unstable();
        let underdog = ranking[0].1;
        let champion = ranking[ranking.len() - 1].1;

        let mut table = game.league_table(league).expect("league table").clone();
        for row in &mut table.rows {
            if row.club_id == underdog {
                row.position = 3;
                row.points = 70;
            } else if row.club_id == champion {
                row.position = 1;
                row.points = 80;
            } else {
                row.position = 10;
                row.points = 20;
            }
        }
        game.tables.clear();
        game.tables.insert(league, table);

        let winner = game.manager_of_season_award().expect("a winner");
        assert_eq!(
            winner.id, underdog,
            "the overachieving underdog should beat the champion"
        );
        assert!(winner.detail.contains("expected"), "{}", winner.detail);
        assert!(winner.detail.contains("+"), "{}", winner.detail);
    }

    #[test]
    #[ignore = "slow full-season simulation; runs in the nightly workflow"]
    fn season_rollover_awards_promotes_and_reports_economy() {
        let mut game = game();
        let before: HashMap<ClubId, LeagueId> = game
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.league_id))
            .collect();
        let players_before = game.world.players.len();
        game.advance_days(365).expect("one full season");

        assert_eq!(game.season_start_year, 2026);
        assert_eq!(game.season_summaries.len(), 1);
        assert_eq!(game.economy_reports.len(), 1);
        let summary = &game.season_summaries[0];
        assert!(summary.awards.golden_boot.is_some());
        assert!(summary.awards.player_of_season.is_some());
        assert!(summary.awards.manager_of_season.is_some());
        let economy = &game.economy_reports[0];
        assert!(economy.transfers > 0, "no transfers in the first season");
        assert!((0.85..=1.35).contains(&economy.median_fee_value_ratio));
        assert!(game.world.players.len() > players_before, "no youth intake");
        let moved = game
            .world
            .clubs
            .iter()
            .filter(|club| before.get(&club.id) != Some(&club.league_id))
            .count();
        assert!(moved >= 2, "promotion/relegation did not move any clubs");
        for league in &game.world.leagues {
            assert_eq!(game.world.clubs_in_league(league.id).count(), 20);
            assert_eq!(
                game.league_table(league.id).expect("new table").rows.len(),
                20
            );
        }
        game.validate().expect("rollover state is valid");
    }

    #[test]
    fn retirement_curve_rises_with_age_and_gives_keepers_a_year_or_two_more() {
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        let mut player = world.players[0].clone();
        player.position = crate::Position::CentreBack;
        let chances: Vec<u32> = (30..=38)
            .map(|age| {
                player.age = age;
                retirement_chance(&player, true)
            })
            .collect();
        assert!(chances.windows(2).all(|pair| pair[0] <= pair[1]));
        assert!(
            chances[4] > chances[0],
            "retirement must accelerate after 34"
        );

        player.position = crate::Position::Goalkeeper;
        player.age = 34;
        let keeper = retirement_chance(&player, true);
        player.position = crate::Position::Striker;
        let striker = retirement_chance(&player, true);
        assert!(
            keeper < striker,
            "keepers should retire later than outfield players"
        );

        player.age = 33;
        let attached = retirement_chance(&player, true);
        let unsigned = retirement_chance(&player, false);
        assert!(
            unsigned > attached,
            "unsigned veterans should retire sooner"
        );
    }

    #[test]
    fn young_players_grow_and_veterans_lose_physical_attributes_only() {
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        let mut prospect = world.players[0].clone();
        prospect.hidden.current_ability = prospect.attributes.position_ability(prospect.position);
        prospect.hidden.potential = 180;
        let current = prospect.hidden.current_ability;
        let mut rng = crate::rng::SplitMix64::new(7);
        grow_towards(&mut prospect, current.saturating_add(12), &mut rng);
        assert!(prospect.hidden.current_ability > current);

        let mut veteran = world.players[1].clone();
        veteran.hidden.current_ability = veteran.attributes.position_ability(veteran.position);
        let mental = (
            veteran.attributes.decisions,
            veteran.attributes.vision,
            veteran.attributes.composure,
            veteran.attributes.leadership,
            veteran.attributes.work_rate,
        );
        let physical_before = (
            veteran.attributes.pace,
            veteran.attributes.stamina,
            veteran.attributes.strength,
        );
        let ability_before = veteran.hidden.current_ability;
        decline_physical(&mut veteran, 5);
        let physical_after = (
            veteran.attributes.pace,
            veteran.attributes.stamina,
            veteran.attributes.strength,
        );
        assert!(
            physical_after.0 < physical_before.0
                || physical_after.1 < physical_before.1
                || physical_after.2 < physical_before.2
                || veteran.hidden.current_ability < ability_before
        );
        assert_eq!(
            mental,
            (
                veteran.attributes.decisions,
                veteran.attributes.vision,
                veteran.attributes.composure,
                veteran.attributes.leadership,
                veteran.attributes.work_rate,
            )
        );
    }

    fn set_development_tier(game: &mut Game, training: u8, coach: u8) {
        if let Some(facilities) = game
            .world
            .facilities
            .iter_mut()
            .find(|facilities| facilities.club_id == game.user_club_id)
        {
            facilities.training_level = training;
            facilities.youth_level = training;
        }
        for member in &mut game.world.staff {
            if member.club_id == Some(game.user_club_id)
                && matches!(
                    member.role,
                    StaffRole::FirstTeamCoach | StaffRole::GoalkeepingCoach
                )
            {
                member.rating = coach;
            }
        }
    }

    fn user_young_growth_before(game: &Game) -> (u32, u64) {
        let players: Vec<&Player> = game
            .world
            .senior_players_of_club(game.user_club_id)
            .filter(|player| player.age <= 21)
            .collect();
        (
            players.len() as u32,
            players
                .iter()
                .map(|player| u64::from(player.hidden.current_ability))
                .sum(),
        )
    }

    #[test]
    fn elite_training_and_coaches_accelerate_young_player_growth() {
        let mut low = game();
        let mut high = game();
        let club_id = low.user_club_id;
        for game in [&mut low, &mut high] {
            for player in game.world.players.iter_mut().filter(|player| {
                player.club_id == Some(club_id) && player.squad_tier == SquadTier::Senior
            }) {
                player.age = 18;
                player.hidden.potential = player.hidden.current_ability.saturating_add(18).min(200);
            }
        }
        set_development_tier(&mut low, 1, 1);
        set_development_tier(&mut high, 10, 20);
        let (count, low_before) = user_young_growth_before(&low);
        let (_, high_before) = user_young_growth_before(&high);
        assert!(count > 0, "test needs a young senior player");
        assert_eq!(low_before, high_before);
        low.age_and_develop_players();
        high.age_and_develop_players();
        let (_, low_after) = user_young_growth_before(&low);
        let (_, high_after) = user_young_growth_before(&high);
        let low_growth = low_after.saturating_sub(low_before);
        let high_growth = high_after.saturating_sub(high_before);
        assert!(
            high_growth > low_growth,
            "elite setup should outgrow bare facilities: high {high_growth} vs low {low_growth}"
        );
    }

    #[test]
    fn academy_promotion_release_and_ai_graduate_caps_are_clean() {
        let mut game = game();
        let mut academy: Vec<PlayerId> = game
            .world
            .academy_players_of_club(game.user_club_id)
            .map(|player| player.id)
            .collect();
        academy.sort_unstable();
        let promote = academy[0];
        let release = academy[1];
        let seniors_before = game.world.senior_players_of_club(game.user_club_id).count();
        game.promote_academy_player(promote)
            .expect("promote academy player");
        let promoted = game.world.player(promote).expect("promoted player");
        assert_eq!(promoted.squad_tier, SquadTier::Senior);
        assert!(promoted.squad_number.is_some());
        assert_eq!(
            game.world.senior_players_of_club(game.user_club_id).count(),
            seniors_before + 1
        );

        game.release_academy_player(release)
            .expect("release academy player");
        let released = game.world.player(release).expect("released player");
        assert!(released.club_id.is_none());
        assert_eq!(released.squad_tier, SquadTier::Senior);

        let ai_club = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != game.user_club_id)
            .expect("AI club")
            .id;
        let ai_academy: Vec<PlayerId> = game
            .world
            .academy_players_of_club(ai_club)
            .map(|player| player.id)
            .collect();
        for player_id in ai_academy.into_iter().take(3) {
            if let Some(player) = game.world.players.iter_mut().find(|p| p.id == player_id) {
                player.age = 20;
            }
        }
        let mut report = DayReport::new(game.date, game.date);
        game.process_academy_graduates(&mut report);
        game.trim_squads(&mut report);
        assert!(
            game.world.senior_players_of_club(ai_club).count() <= 28,
            "AI senior squad exceeded the soft cap"
        );
        assert!(game.world.validate().is_ok());
    }

    #[test]
    fn facility_upgrade_deducts_cash_and_completes_on_schedule() {
        let mut game = game();
        let club_id = game.user_club_id;
        let before = game.club_facilities(club_id);
        let balance_before = game.user_club().balance;
        let project = game
            .start_facility_upgrade(club_id, FacilityTrack::TrainingGround)
            .expect("start training upgrade");
        assert!(project.cost > 0);
        assert!(project.is_complete_on(project.completion_date));
        assert_eq!(game.user_club().balance, balance_before - project.cost);
        assert!(game
            .club_facilities(club_id)
            .has_project(FacilityTrack::TrainingGround));
        let days = game.date.days_until(project.completion_date);
        game.advance_days(days)
            .expect("advance through construction");
        let after = game.club_facilities(club_id);
        assert_eq!(after.training_level, project.target_level);
        assert!(!after.has_project(FacilityTrack::TrainingGround));
        assert!(before.training_level < after.training_level);
        assert!(game
            .inbox
            .iter()
            .any(|item| item.kind == InboxKind::FacilityUpdate));
    }

    #[test]
    fn completed_matches_record_identity_pulses_and_rolling_style() {
        let mut game = game();
        let report = advance_until_user_match(&mut game);
        let user_match = report.user_match.expect("user match summary");
        assert!(game
            .match_identity_pulses
            .contains_key(&user_match.fixture_id));
        let pulse = game
            .match_identity_pulse(user_match.fixture_id, game.user_club_id)
            .expect("user match pulse");
        assert!(pulse.alignment_score <= 100);
        assert!(pulse.intent_score <= 100);
        assert!(pulse.outcome_score <= 100);
        assert!(!pulse.verdict_detail.is_empty());
        assert_eq!(pulse.tactics, game.user_tactics);
        assert!(!pulse.axes.values().is_empty());
        assert!((2..=3).contains(&pulse.tags.len()));
        let profile = game.club_style_profile(game.user_club_id);
        assert!(profile.matches >= 1);
        assert!(profile.average_xi_age > 16.0);
        assert!(profile.u23_minutes_percent >= 0.0);
    }

    #[test]
    fn season_rollover_archives_identity_history_and_review() {
        let mut game = game();
        advance_until_user_match(&mut game);
        let mut report = DayReport::new(game.date, game.date);
        game.rollover_season(&mut report).expect("rollover");
        assert_eq!(game.identity_history.len(), 1);
        let entry = &game.identity_history[0];
        assert_eq!(entry.season_start_year, 2025);
        assert_eq!(entry.season_label, "2025/26");
        assert!(entry.alignment_score <= 100);
        assert!(entry.league_position.is_some());
        assert!(report
            .new_inbox
            .iter()
            .any(|item| item.kind == InboxKind::IdentityReview));
        assert!(game.match_identity_pulses.is_empty());
        assert!(game.season_style.is_empty());
        game.validate().expect("rolled game remains valid");
    }

    #[test]
    fn tactical_contagion_and_directive_rollover_are_deterministic() {
        let mut first = game();
        advance_until_user_match(&mut first);
        let mut second = first.clone();
        let mut first_report = DayReport::new(first.date, first.date);
        let mut second_report = DayReport::new(second.date, second.date);
        first.rollover_season(&mut first_report).expect("rollover");
        second
            .rollover_season(&mut second_report)
            .expect("rollover");
        assert_eq!(first.league_meta_history, second.league_meta_history);
        assert_eq!(first.league_tactical_shifts, second.league_tactical_shifts);
        assert_eq!(first.active_directive, second.active_directive);
        assert_eq!(first.directive_history, second.directive_history);
        assert_eq!(first.world.clubs, second.world.clubs);
        assert!(!first.league_meta_history.is_empty());
        for snapshot in &first.league_meta_history {
            assert_eq!(snapshot.season, 2025);
            assert_eq!(snapshot.preset_counts.values().sum::<u32>(), 20);
            assert_eq!(
                snapshot
                    .preset_counts
                    .get(&snapshot.champion_preset)
                    .copied(),
                Some(
                    snapshot
                        .preset_counts
                        .get(&snapshot.champion_preset)
                        .copied()
                        .unwrap_or(0)
                )
            );
        }
        assert!(first.active_directive.is_none(), "season 2 stays neutral");
        for league in first.world.leagues.iter().filter(|league| league.tier == 1) {
            let shifts = first
                .league_tactical_shifts
                .iter()
                .filter(|shift| shift.league_id == league.id)
                .count();
            assert!(shifts <= crate::MAX_SHIFTS_PER_LEAGUE_PER_SUMMER);
            let counts = first.current_preset_counts(league.id);
            for (preset, count) in counts {
                assert!(
                    count <= 8,
                    "preset {preset:?} exceeded 40% in league {}: {:?}",
                    league.id,
                    first.current_preset_counts(league.id)
                );
            }
        }
        first.validate().expect("rolled game valid");
    }

    #[test]
    fn identity_perk_activates_after_five_matches_and_midseason_drift_sends_a_note() {
        let mut game = game();
        let user_club_id = game.user_club_id;
        let identity = game.club_identity(user_club_id);
        let mut accumulator = SeasonStyleAccumulator::default();
        for _ in 0..4 {
            accumulator.record(identity.axes, 25.5, 200, 990);
        }
        game.season_style.insert(user_club_id, accumulator);
        assert!(!game.identity_perk_active(user_club_id));
        let entry = game.season_style.get_mut(&user_club_id).expect("style");
        entry.record(identity.axes, 25.5, 200, 990);
        assert_eq!(game.club_style_profile(user_club_id).matches, 5);
        assert!(game.identity_perk_active(user_club_id));

        // Now drift completely away from the target and reach Matchday 19.
        let clashing = TacticalAxes::new(
            100 - identity.axes.possession,
            100 - identity.axes.pressing,
            100 - identity.axes.tempo,
            100 - identity.axes.attacking_risk,
        );
        let mut accumulator = SeasonStyleAccumulator::default();
        for _ in 0..19 {
            accumulator.record(clashing, 33.0, 0, 990);
        }
        game.season_style.insert(user_club_id, accumulator);
        let league_id = game.user_league_id();
        if let Some(row) = game.tables.get_mut(&league_id).and_then(|table| {
            table
                .rows
                .iter_mut()
                .find(|row| row.club_id == user_club_id)
        }) {
            row.played = 19;
        }
        let mut report = DayReport::new(game.date, game.date);
        game.maybe_identity_midseason_note(&mut report);
        let note = report
            .new_inbox
            .iter()
            .find(|item| item.kind == InboxKind::IdentityReview)
            .expect("mid-season identity note");
        assert_eq!(note.body.len(), 2);
        assert!(note.headline.contains("Matchday 19"));
    }

    #[test]
    fn identity_presets_and_custom_axes_are_editable_and_validated() {
        let mut game = game();
        let before = game.club_identity(game.user_club_id);
        let updated = game
            .set_user_identity(
                IdentityPreset::ControlledPossession,
                None,
                SquadEthos::YouthFirst,
            )
            .expect("preset update");
        assert_eq!(updated.preset, IdentityPreset::ControlledPossession);
        assert_eq!(updated.axes, IdentityPreset::ControlledPossession.axes());
        assert_ne!(updated.axes, before.axes);
        let custom = game
            .set_user_identity(
                IdentityPreset::Custom,
                Some(TacticalAxes::new(11, 22, 33, 44)),
                SquadEthos::WinNow,
            )
            .expect("custom update");
        assert_eq!(custom.preset, IdentityPreset::Custom);
        assert_eq!(custom.axes, TacticalAxes::new(11, 22, 33, 44));
        assert_eq!(custom.squad_ethos, SquadEthos::WinNow);
        let fit = game.identity_fit_for_player(&game.world.players[0]);
        assert!(!fit.reasons.is_empty());
        assert!(fit.reasons.len() <= 2);
        game.validate().expect("identity edits stay valid");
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

    #[test]
    fn inbox_match_report_keeps_braces_and_hat_tricks_with_every_minute() {
        use crate::match_engine::{EventContext, Zone};

        let mut game = game();
        let club = game.user_club().clone();
        let opponent = game
            .world
            .clubs_in_league(club.league_id)
            .find(|candidate| candidate.id != club.id)
            .expect("another club in the division")
            .clone();
        let players: Vec<(PlayerId, String)> = game
            .world
            .senior_players_of_club(club.id)
            .take(2)
            .map(|player| (player.id, player.name.clone()))
            .collect();
        let goal = |minute: u8, scorer: PlayerId| MatchEvent::Goal {
            ctx: EventContext::new(minute, Zone::new(4, 1).expect("zone"), Some(TeamSide::Home)),
            scorer,
            assist: None,
            score: (1, 0),
            xg: 0.2,
        };
        let report = MatchReport {
            seed: 1,
            home_club_id: club.id,
            away_club_id: opponent.id,
            home_name: club.name.clone(),
            away_name: opponent.name.clone(),
            home_goals: 5,
            away_goals: 0,
            minute: 90,
            finished: true,
            events: vec![
                goal(12, players[1].0),
                goal(45, players[0].0),
                goal(55, players[1].0),
                goal(74, players[0].0),
                goal(88, players[1].0),
            ],
            stats: Default::default(),
            extra_time: false,
            shootout: None,
        };
        let summary = MatchSummary {
            fixture_id: 99,
            date: game.date,
            league_id: club.league_id,
            league_name: "Test League".to_string(),
            matchday: 1,
            home_club_id: club.id,
            home_name: club.name.clone(),
            away_club_id: opponent.id,
            away_name: opponent.name.clone(),
            home_goals: 5,
            away_goals: 0,
        };
        let mut day = DayReport::new(game.date, game.date);
        game.add_user_match_report(99, &report, &[], &summary, &mut day);
        let item = day
            .new_inbox
            .iter()
            .find(|item| item.kind == InboxKind::MatchReport)
            .expect("inbox match report");
        let scorers = &item.body[0];
        assert!(
            scorers.contains(&format!("{} 45', 74'", players[0].1)),
            "{scorers}"
        );
        assert!(
            scorers.contains(&format!("{} 12', 55', 88'", players[1].1)),
            "{scorers}"
        );
    }

    #[test]
    fn club_season_stats_accumulate_on_matchday() {
        let mut game = game();
        advance_until_user_match(&mut game);
        let user_stats = game
            .club_season_stats
            .get(&game.user_club_id)
            .expect("user club stats");
        assert!(user_stats.matches >= 1);
        assert!((0.0..=100.0).contains(&user_stats.average_possession()));
        assert!(user_stats.shots_per_game() >= 0.0);
        assert!(user_stats.identity_matches >= 1);
        assert!(user_stats.identity_alignment() > 0.0);
        assert!(game
            .club_season_stats
            .values()
            .all(|stats| stats.capacity_fill_percent() <= 100.0));
        assert!(game
            .club_season_stats
            .values()
            .any(|stats| stats.average_attendance() > 0.0));
    }

    #[test]
    fn career_history_and_honors_archive_on_rollover() {
        let mut game = game();
        game.advance_days(365).expect("one full season");
        assert_eq!(game.season_start_year, 2026);
        assert!(!game.player_career_history.is_empty());
        let (player_id, rows) = game
            .player_career_history
            .iter()
            .find(|(_, rows)| rows.iter().any(|row| row.season_start_year == 2025))
            .expect("archived player season");
        assert!(*player_id > 0);
        let row = rows
            .iter()
            .find(|row| row.season_start_year == 2025)
            .expect("2025/26 row");
        assert_eq!(row.season, "2025/26");
        assert!(row.apps > 0);
        assert!(row.avg_rating >= 1.0 && row.avg_rating <= 10.0);
        assert!(!row.club_name.is_empty() && !row.league_name.is_empty());
        assert!(!game.player_honors.is_empty());
        assert!(game
            .player_honors
            .values()
            .flatten()
            .any(|honor| honor.kind == "league_title"));
        let summary = game.season_summaries.last().expect("season summary");
        if let Some(winner) = &summary.awards.golden_boot {
            assert!(game
                .player_honors_for(winner.id)
                .iter()
                .any(|honor| honor.kind == "golden_boot"));
        }
        if let Some(winner) = &summary.awards.player_of_season {
            assert!(game
                .player_honors_for(winner.id)
                .iter()
                .any(|honor| honor.kind == "player_of_season"));
        }
        game.validate().expect("rolled game valid");
    }

    #[test]
    fn legacy_save_synthesizes_active_history_and_midseason_transfer_splits_stints() {
        let mut game = game();
        advance_until_user_match(&mut game);
        let (player_id, old_club_id, stats) = game
            .player_stats
            .iter()
            .find_map(|(player_id, stats)| {
                stats
                    .club_id
                    .map(|club_id| (*player_id, club_id, stats.clone()))
            })
            .expect("a player with stats");
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "player_career_history",
            "player_season_stints",
            "player_honors",
            "club_season_stats",
        ] {
            object.remove(key);
        }
        let legacy: Game = serde_json::from_value(value).expect("legacy game loads");
        assert!(legacy.player_career_history.is_empty());
        let active = legacy.player_career_history_for(player_id);
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].season_start_year, 2025);
        assert_eq!(active[0].apps, stats.apps);

        let league_id = game.world.club(old_club_id).expect("club").league_id;
        let target_club_id = game
            .world
            .clubs_in_league(league_id)
            .find(|club| club.id != old_club_id)
            .expect("target club")
            .id;
        let wage = game.world.player(player_id).expect("player").wage;
        game.complete_transfer(
            player_id,
            target_club_id,
            250_000,
            wage.max(1_000),
            3,
            SquadRole::Rotation,
        )
        .expect("transfer completes");
        let stints = game
            .player_season_stints
            .get(&player_id)
            .expect("active stints");
        let season_stints: Vec<_> = stints
            .iter()
            .filter(|row| row.season_start_year == 2025)
            .collect();
        assert!(season_stints.len() >= 2);
        assert!(season_stints
            .iter()
            .any(|row| row.club_id == Some(old_club_id) && row.apps > 0));
        assert!(season_stints.iter().any(|row| {
            row.club_id == Some(target_club_id) && row.transfer_fee == Some(250_000)
        }));
    }

    #[test]
    fn appearance_milestone_honor_triggers_when_crossing_fifty_apps() {
        let mut game = game();
        let club_id = game.user_club_id;
        let league_id = game.user_league_id();
        let player_id = game
            .world
            .senior_players_of_club(club_id)
            .next()
            .expect("senior player")
            .id;
        let club_name = game.user_club().name.clone();
        let league_name = game.user_league().name.clone();
        let mut prior = PlayerCareerSeason::new(
            "2024/25".to_string(),
            2024,
            Some(club_id),
            club_name.clone(),
            Some(league_id),
            league_name.clone(),
            None,
        );
        prior.apps = 45;
        prior.starts = 45;
        prior.minutes = 4_050;
        prior.avg_rating = 6.8;
        game.player_career_history.insert(player_id, vec![prior]);
        let mut current = PlayerCareerSeason::new(
            "2025/26".to_string(),
            2025,
            Some(club_id),
            club_name,
            Some(league_id),
            league_name,
            None,
        );
        current.apps = 8;
        current.starts = 8;
        current.minutes = 720;
        current.avg_rating = 7.0;
        game.player_season_stints.insert(player_id, vec![current]);
        let summary = game.build_season_summary();
        game.finalize_player_career_history(&summary);
        let honors = game.player_honors_for(player_id);
        assert!(honors.iter().any(|honor| {
            honor.kind == "appearance_milestone" && honor.label.contains("50 appearances")
        }));
    }
    #[test]
    fn sponsor_deal_payouts_follow_the_contract_shape() {
        use crate::finance::{SponsorBonusResult, SponsorDealKind};
        let mut guaranteed = game();
        guaranteed
            .choose_sponsor_deal(SponsorDealKind::GuaranteedFlat)
            .expect("choose guaranteed");
        let mut performance = game();
        performance
            .choose_sponsor_deal(SponsorDealKind::Performance)
            .expect("choose performance");
        assert!(
            guaranteed.active_sponsor_contract().base_seasonal
                > performance.active_sponsor_contract().base_seasonal,
            "guaranteed deal must pay the highest fixed cash"
        );
        assert!(performance.active_sponsor_contract().performance_bonus > 0);

        // Put the user top of the table and pay end-of-season revenue.
        let league_id = performance.user_league_id();
        let user_id = performance.user_club_id;
        {
            let table = performance.tables.get_mut(&league_id).expect("table");
            if let Some(index) = table.rows.iter().position(|row| row.club_id == user_id) {
                let row = table.rows.remove(index);
                table.rows.insert(0, row);
                table.sort();
                // Force the user to first regardless of alphabetical tie-breaks.
                if let Some(index) = table.rows.iter().position(|row| row.club_id == user_id) {
                    let row = table.rows.remove(index);
                    let mut row = row;
                    row.points = 99;
                    row.played = 38;
                    row.won = 33;
                    row.drawn = 0;
                    row.lost = 5;
                    table.rows.insert(0, row);
                    table.sort();
                }
            }
        }
        let before = performance
            .finance
            .ledgers
            .get(&user_id)
            .map_or(0, |ledger| ledger.commercial);
        let mut day = DayReport::new(performance.date, performance.date);
        performance.pay_season_revenue(&mut day);
        let after = performance
            .finance
            .ledgers
            .get(&user_id)
            .expect("ledger")
            .commercial;
        let bonus = performance.active_sponsor_contract().performance_bonus;
        assert!(after - before >= bonus, "performance bonus should be paid");
        let guaranteed_before = guaranteed
            .finance
            .ledgers
            .get(&guaranteed.user_club_id)
            .map_or(0, |ledger| ledger.commercial);
        let mut day = DayReport::new(guaranteed.date, guaranteed.date);
        guaranteed.pay_season_revenue(&mut day);
        let guaranteed_after = guaranteed
            .finance
            .ledgers
            .get(&guaranteed.user_club_id)
            .expect("ledger")
            .commercial;
        assert_eq!(
            guaranteed_after, guaranteed_before,
            "flat deal pays no bonus"
        );
        let _ = SponsorBonusResult::default();
    }

    #[test]
    fn ticket_pricing_changes_projected_gate_and_attendance() {
        use crate::finance::TicketPricingPolicy;
        let mut game = game();
        game.set_ticket_pricing(TicketPricingPolicy::Low)
            .expect("low");
        let low = crate::finance::club_finance_snapshot(&game, game.user_club_id).expect("snap");
        game.set_ticket_pricing(TicketPricingPolicy::Premium)
            .expect("premium");
        let premium =
            crate::finance::club_finance_snapshot(&game, game.user_club_id).expect("snap");
        assert!(
            low.projected.matchday < premium.projected.matchday
                || low.ticket_pricing != premium.ticket_pricing
        );
        assert_eq!(low.ticket_pricing, TicketPricingPolicy::Low);
        assert_eq!(premium.ticket_pricing, TicketPricingPolicy::Premium);

        let home = game.user_club().clone();
        let away = game.world.club(21).expect("away").clone();
        let low_gate =
            crate::finance::gate_income_for_fixture(&home, &away, 7, TicketPricingPolicy::Low);
        let premium_gate =
            crate::finance::gate_income_for_fixture(&home, &away, 7, TicketPricingPolicy::Premium);
        assert!(low_gate.0 > premium_gate.0, "low price fills more seats");
        assert!(
            premium_gate.1 > low_gate.1,
            "premium price yields more per match"
        );
    }

    #[test]
    fn matchday_records_and_milestones_emit_club_memory_news() {
        let mut game = game();
        let user = game.user_club_id;
        let starter = game.user_starting_xi()[0];
        let name = game.world.player(starter).expect("starter").name.clone();
        game.player_club_totals.entry(user).or_default().insert(
            starter,
            PlayerClubTotal {
                player_id: starter,
                player_name: name.clone(),
                apps: 49,
                goals: 0,
            },
        );
        game.club_records.entry(user).or_default().appearance_leader =
            Some(crate::club_memory::ClubAppearanceRecord {
                player_id: u32::MAX,
                player_name: "Ghost".to_string(),
                apps: 0,
            });
        let _ = advance_until_user_match(&mut game);
        assert!(game
            .player_club_totals
            .get(&user)
            .and_then(|players| players.get(&starter))
            .is_some_and(|total| total.apps >= 50));
        let milestone_item = game
            .inbox
            .iter()
            .rev()
            .find(|item| item.kind == InboxKind::MatchMilestones)
            .expect("milestone inbox item");
        assert!(
            milestone_item
                .body
                .iter()
                .any(|line| line.contains(&name) && line.contains("50 appearances")),
            "{:?}",
            milestone_item.body
        );
        let record_item = game
            .inbox
            .iter()
            .rev()
            .find(|item| item.kind == InboxKind::ClubRecord)
            .expect("record inbox item");
        assert_eq!(record_item.body.len(), 2);
        assert!(!record_item.entities.is_empty());
        game.validate().expect("game with club memory is valid");
    }

    #[test]
    fn legacy_save_without_club_memory_backfills_rivalries_and_records() {
        let mut game = game();
        let _ = advance_until_user_match(&mut game);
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
        let mut legacy: Game = serde_json::from_value(value).expect("legacy game loads");
        assert!(legacy.club_records.is_empty());
        assert!(legacy.world.rivalries.is_empty());
        legacy.ensure_support_data();
        assert!(!legacy.world.rivalries.is_empty());
        assert_eq!(legacy.club_records.len(), legacy.world.clubs.len());
        assert!(legacy
            .club_records
            .get(&legacy.user_club_id)
            .and_then(|records| records.appearance_leader.as_ref())
            .is_some());
        assert!(legacy
            .club_records
            .values()
            .any(|records| records.top_scorer.is_some()));
        assert!(legacy.world.rivalries.iter().all(|rivalry| {
            legacy
                .world
                .club(rivalry.club_a)
                .zip(legacy.world.club(rivalry.club_b))
                .is_some_and(|(first, second)| first.nation_id == second.nation_id)
        }));
        legacy.validate().expect("backfilled legacy game is valid");
    }

    fn eligible_retraining_player(game: &Game) -> (PlayerId, crate::Position) {
        game.world
            .senior_players_of_club(game.user_club_id)
            .find_map(|player| {
                crate::adjacent_positions(player.position)
                    .iter()
                    .copied()
                    .find(|target| {
                        *target != player.position && !player.secondary_positions.contains(target)
                    })
                    .map(|target| (player.id, target))
            })
            .expect("a user player with an adjacent retraining target")
    }

    #[test]
    fn positional_retraining_progresses_weekly_and_completes_with_inbox_news() {
        let mut game = game();
        let (player_id, target) = eligible_retraining_player(&game);
        let natural = game.world.player(player_id).expect("player").position;
        let secondary = game
            .world
            .player(player_id)
            .expect("player")
            .secondary_positions
            .first()
            .copied();

        assert!(game
            .set_player_retraining(player_id, Some(natural))
            .is_err());
        if let Some(secondary) = secondary {
            assert!(game
                .set_player_retraining(player_id, Some(secondary))
                .is_err());
        }
        assert!(game
            .set_player_retraining(player_id, Some(crate::Position::Goalkeeper))
            .is_err());
        let other_club_player = game
            .world
            .players
            .iter()
            .find(|player| {
                player
                    .club_id
                    .is_some_and(|club_id| club_id != game.user_club_id)
                    && player.position != crate::Position::Goalkeeper
            })
            .expect("other club player")
            .id;
        assert!(game
            .set_player_retraining(other_club_player, Some(target))
            .is_err());

        game.set_player_retraining(player_id, Some(target))
            .expect("start retraining");
        let mut report = DayReport::new(game.date, game.date);
        game.advance_player_retraining(&mut report);
        let base_progress = game
            .world
            .player(player_id)
            .expect("player")
            .retraining_progress;
        assert!(base_progress > 0);

        game.world
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            .expect("player")
            .retraining_progress = 0;
        game.retraining_week_minutes.insert(player_id, 90);
        let mut report = DayReport::new(game.date, game.date);
        game.advance_player_retraining(&mut report);
        let boosted_progress = game
            .world
            .player(player_id)
            .expect("player")
            .retraining_progress;
        assert!(
            boosted_progress > base_progress,
            "match minutes in the retraining slot should add bonus progress"
        );
        assert!(game.retraining_week_minutes.is_empty());

        game.world
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            .expect("player")
            .retraining_progress = 98;
        let mut report = DayReport::new(game.date, game.date);
        game.advance_player_retraining(&mut report);
        let completed = game.world.player(player_id).expect("player");
        assert!(completed.secondary_positions.contains(&target));
        assert_eq!(completed.retraining_position, None);
        assert_eq!(completed.retraining_progress, 0);
        let item = game
            .inbox
            .iter()
            .rev()
            .find(|item| item.kind == InboxKind::PlayerDevelopment)
            .expect("retraining completion inbox item");
        assert!(item.headline.contains("Retraining complete"));
        assert!(item.body.iter().any(|line| {
            line.contains("has completed positional retraining") && line.contains(target.code())
        }));

        assert!(game.set_player_retraining(player_id, Some(target)).is_err());
    }

    #[test]
    fn match_minutes_in_the_retraining_slot_are_tracked() {
        let mut game = game();
        let formation = crate::Formation::FourFourTwo;
        let tactics = Tactics::with_formation(formation);
        let left_back_slot = formation
            .slots()
            .iter()
            .position(|slot| slot.position == crate::Position::LeftBack)
            .expect("4-4-2 has a left-back slot");
        let player_id = game
            .world
            .senior_players_of_club(game.user_club_id)
            .find(|player| {
                player.position == crate::Position::CentreBack
                    && !game.injuries.contains_key(&player.id)
            })
            .expect("fit centre-back")
            .id;
        game.set_player_retraining(player_id, Some(crate::Position::LeftBack))
            .expect("start retraining");
        let mut lineup = game.user_starting_xi();
        let existing = lineup
            .iter()
            .position(|id| *id == player_id)
            .unwrap_or(left_back_slot);
        lineup.swap(existing, left_back_slot);
        game.set_user_tactics(tactics, Some(lineup))
            .expect("explicit lineup");
        let home_team = game.build_team(game.user_club_id).expect("home team");
        let away_team = MatchTeam::uniform(999, "Opponent", 10, tactics);
        let report = crate::simulate_match(crate::MatchConfig::new(
            17,
            home_team.clone(),
            away_team.clone(),
        ))
        .expect("match");
        let ratings = crate::stats::rate_match(&report, &home_team, &away_team);
        let played = PlayedFixture {
            fixture_index: 0,
            fixture_id: 1,
            league_id: game.user_league_id(),
            home_club_id: game.user_club_id,
            away_club_id: 999,
            report,
            home_team,
            away_team,
        };
        game.track_retraining_minutes(&played, &ratings);
        assert!(
            game.retraining_week_minutes
                .get(&player_id)
                .copied()
                .unwrap_or(0)
                > 0,
            "a starter playing in the retraining slot should bank match minutes"
        );
    }

    #[test]
    fn retraining_save_round_trip_and_legacy_payload_defaults() {
        let mut game = game();
        let (player_id, target) = eligible_retraining_player(&game);
        game.set_player_retraining(player_id, Some(target))
            .expect("start retraining");

        let serialized = serde_json::to_string(&game).expect("serialize game");
        let restored: Game = serde_json::from_str(&serialized).expect("restore game");
        let restored_player = restored.world.player(player_id).expect("player");
        assert_eq!(restored_player.retraining_position, Some(target));
        assert_eq!(
            restored_player.retraining_progress,
            game.world
                .player(player_id)
                .expect("player")
                .retraining_progress
        );

        let mut legacy_value = serde_json::to_value(&game).expect("serialize game value");
        legacy_value
            .as_object_mut()
            .expect("game object")
            .remove("retraining_week_minutes");
        if let Some(players) = legacy_value
            .get_mut("world")
            .and_then(|world| world.get_mut("players"))
            .and_then(|players| players.as_array_mut())
        {
            for player in players {
                let object = player.as_object_mut().expect("player object");
                object.remove("secondary_positions");
                object.remove("retraining_position");
                object.remove("retraining_progress");
            }
        }
        let legacy: Game = serde_json::from_value(legacy_value).expect("legacy save loads");
        let legacy_player = legacy.world.player(player_id).expect("player");
        assert_eq!(legacy_player.retraining_position, None);
        assert_eq!(legacy_player.retraining_progress, 0);
        assert!(legacy_player.secondary_positions.is_empty());
        legacy.validate().expect("legacy save validates");
    }

    #[test]
    fn captaincy_changes_emit_two_line_news_and_transfer_reassigns() {
        let mut game = game();
        let club_id = game.user_club_id;
        let old_captain = game.user_club().captain_id.expect("initial captain");
        let senior_ids: Vec<PlayerId> = game
            .world
            .senior_players_of_club(club_id)
            .map(|player| player.id)
            .collect();
        let young_id = senior_ids
            .iter()
            .copied()
            .find(|id| *id != old_captain)
            .expect("second senior player");
        let vice_id = senior_ids
            .iter()
            .copied()
            .find(|id| *id != old_captain && *id != young_id)
            .expect("third senior player");
        if let Some(young) = game
            .world
            .players
            .iter_mut()
            .find(|player| player.id == young_id)
        {
            young.age = 21;
            young.squad_tier = SquadTier::Senior;
            young.archetype = PlayerArchetype::AcademyGraduate;
        }
        let inbox_before = game.inbox.len();
        game.set_club_captains(Some(young_id), Some(vice_id))
            .expect("set young captain");
        assert_eq!(game.user_club().captain_id, Some(young_id));
        assert_eq!(game.user_club().vice_captain_id, Some(vice_id));
        let item = game
            .inbox
            .iter()
            .skip(inbox_before)
            .find(|item| item.kind == InboxKind::BoardUpdate)
            .expect("captaincy inbox item");
        assert_eq!(item.body.len(), 2);
        assert!(item.headline.contains("New captain"), "{}", item.headline);

        // Make the current captain a long-serving veteran, then strip him.
        if let Some(old) = game
            .world
            .players
            .iter_mut()
            .find(|player| player.id == young_id)
        {
            old.age = 32;
        }
        let new_captain = senior_ids
            .iter()
            .copied()
            .find(|id| *id != young_id && *id != vice_id)
            .expect("another senior player");
        let new_vice = senior_ids
            .iter()
            .copied()
            .find(|id| *id != young_id && *id != new_captain)
            .expect("another vice");
        if let Some(player) = game
            .world
            .players
            .iter_mut()
            .find(|player| player.id == new_captain)
        {
            player.age = 29;
        }
        let inbox_before = game.inbox.len();
        game.set_club_captains(Some(new_captain), Some(new_vice))
            .expect("strip long-serving captain");
        let item = game
            .inbox
            .iter()
            .skip(inbox_before)
            .find(|item| item.kind == InboxKind::BoardUpdate)
            .expect("captaincy strip item");
        assert_eq!(item.body.len(), 2);
        assert!(
            item.headline.contains("Captaincy change"),
            "{}",
            item.headline
        );

        // Selling the captain reassigns cleanly.
        let captain = game.user_club().captain_id.expect("captain");
        let other_club = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != club_id)
            .expect("other club")
            .id;
        game.complete_transfer(captain, other_club, 0, 1_500, 2, SquadRole::Rotation)
            .expect("sell captain");
        let new_captain = game.user_club().captain_id.expect("reassigned captain");
        assert_ne!(new_captain, captain);
        let assigned = game.world.player(new_captain).expect("new captain exists");
        assert_eq!(assigned.club_id, Some(club_id));
        assert_ne!(
            game.user_club().captain_id,
            game.user_club().vice_captain_id
        );
        game.validate().expect("captains valid after sale");
    }

    #[test]
    fn zero_click_mentoring_progresses_a_youngster_and_notes_it() {
        let mut game = game();
        let club_id = game.user_club_id;
        let senior_ids: Vec<PlayerId> = game
            .world
            .senior_players_of_club(club_id)
            .map(|player| player.id)
            .collect();
        let (mentee_id, mentor_id, other_id) = (senior_ids[0], senior_ids[1], senior_ids[2]);
        let mentee_position = game.world.player(mentee_id).unwrap().position;
        {
            let mentee = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == mentee_id)
                .unwrap();
            mentee.position = mentee_position;
            mentee.age = 18;
            mentee.squad_tier = SquadTier::Senior;
            mentee.traits = Vec::new();
            mentee.attributes = Attributes {
                finishing: 10,
                passing: 10,
                dribbling: 10,
                tackling: 10,
                marking: 10,
                crossing: 10,
                goalkeeping: if mentee.position == crate::Position::Goalkeeper {
                    12
                } else {
                    1
                },
                decisions: 10,
                vision: 10,
                composure: 10,
                work_rate: 10,
                leadership: 8,
                pace: 10,
                stamina: 10,
                strength: 10,
            };
            mentee.hidden.current_ability = mentee.attributes.position_ability(mentee.position);
            mentee.hidden.potential = mentee.hidden.current_ability.saturating_add(30).min(200);
        }
        let mentor_club_position = game.world.player(mentor_id).unwrap().position;
        if mentor_club_position.group() != mentee_position.group() {
            let mentor = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == mentor_id)
                .unwrap();
            mentor.position = mentee_position;
        }
        {
            let mentor = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == mentor_id)
                .unwrap();
            mentor.age = 32;
            mentor.squad_tier = SquadTier::Senior;
            mentor.attributes.leadership = 16;
            mentor.traits = vec![PlayerTrait::ModelPro];
        }
        // Make the mentor club captain so the note includes (C).
        {
            let club = game
                .world
                .clubs
                .iter_mut()
                .find(|club| club.id == club_id)
                .unwrap();
            club.captain_id = Some(mentor_id);
            club.vice_captain_id = Some(other_id);
        }
        let mut mentor_stats = crate::stats::PlayerSeasonStats::new(mentor_id, Some(club_id));
        mentor_stats.apps = 5;
        mentor_stats.starts = 5;
        mentor_stats.minutes = 450;
        game.player_stats.insert(mentor_id, mentor_stats);
        let before_ca = game.world.player(mentee_id).unwrap().hidden.current_ability;
        let potential = game.world.player(mentee_id).unwrap().hidden.potential;
        for _ in 0..4 {
            game.run_weekly_mentoring();
        }
        assert_eq!(
            game.mentor_assignments.get(&mentee_id).copied(),
            Some(mentor_id)
        );
        let after_ca = game.world.player(mentee_id).unwrap().hidden.current_ability;
        assert!(
            after_ca > before_ca,
            "mentored youth should make a bounded CA nudge"
        );
        let mentee = game.world.player(mentee_id).unwrap();
        let note = game
            .development_note_for_player(mentee)
            .expect("managed development note");
        let mentor_name = game.world.player(mentor_id).unwrap().name.clone();
        assert!(
            note.contains(&format!("Mentored by {mentor_name} (C)")),
            "note was {note}"
        );
        for _ in 0..24 {
            game.run_weekly_mentoring();
        }
        let mentee = game.world.player(mentee_id).unwrap();
        assert!(mentee.hidden.current_ability <= potential);
        assert!(
            game.mentoring_season_gains
                .get(&mentee_id)
                .copied()
                .unwrap_or(0)
                <= 1,
            "mentoring growth must stay bounded per season"
        );
        game.validate().expect("mentoring state valid");
    }

    #[test]
    fn legacy_save_without_personality_fields_backfills_deterministically() {
        let game = game();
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
        let mut legacy: Game = serde_json::from_str(&legacy_json).expect("legacy save parses");
        assert!(legacy.pair_starts.is_empty());
        assert!(legacy.mentor_assignments.is_empty());
        assert!(legacy
            .world
            .players
            .iter()
            .all(|player| player.traits.is_empty()));
        assert!(legacy
            .world
            .clubs
            .iter()
            .all(|club| club.captain_id.is_none()));
        legacy.ensure_support_data();
        let traits_snapshot: Vec<(PlayerId, Vec<PlayerTrait>)> = legacy
            .world
            .players
            .iter()
            .map(|player| (player.id, player.traits.clone()))
            .collect();
        let captions_snapshot: Vec<(ClubId, Option<PlayerId>, Option<PlayerId>)> = legacy
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.captain_id, club.vice_captain_id))
            .collect();
        assert!(legacy
            .world
            .players
            .iter()
            .any(|player| !player.traits.is_empty()));
        assert!(legacy
            .world
            .clubs
            .iter()
            .all(|club| club.captain_id.is_some() && club.vice_captain_id.is_some()));
        legacy.validate().expect("legacy save backfilled");
        legacy.ensure_support_data();
        let traits_again: Vec<(PlayerId, Vec<PlayerTrait>)> = legacy
            .world
            .players
            .iter()
            .map(|player| (player.id, player.traits.clone()))
            .collect();
        let captions_again: Vec<(ClubId, Option<PlayerId>, Option<PlayerId>)> = legacy
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.captain_id, club.vice_captain_id))
            .collect();
        assert_eq!(traits_snapshot, traits_again);
        assert_eq!(captions_snapshot, captions_again);
    }

    fn cheap_young_ai_player(game: &Game, exclude: &HashSet<PlayerId>) -> PlayerId {
        let user_club = game.user_club_id;
        game.world
            .players
            .iter()
            .filter(|player| {
                player.squad_tier == SquadTier::Senior
                    && player.club_id.is_some_and(|club_id| club_id != user_club)
                    && (18..=21).contains(&player.age)
                    && player.hidden.potential >= player.hidden.current_ability.saturating_add(8)
                    && !exclude.contains(&player.id)
            })
            .min_by_key(|player| (player.wage, player.id))
            .expect("a cheap young AI player")
            .id
    }

    #[test]
    fn loan_lifecycle_splits_wages_enforces_cap_and_triggers_option() {
        let mut game = game();
        let user_club = game.user_club_id;
        if let Some(club) = game
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == user_club)
        {
            club.wage_budget = 2_000_000;
            club.balance = 50_000_000;
        }
        let mut used = HashSet::new();
        let player_id = cheap_young_ai_player(&game, &used);
        used.insert(player_id);
        game.loan_list.insert(player_id);
        let player = game.world.player(player_id).cloned().expect("player");
        let parent_club = player.club_id.expect("parent club");
        let wage = player.wage;
        let agreement = game
            .submit_loan_offer(player_id, 50, Some(250_000), true, SquadRole::FirstTeam)
            .expect("loan accepted");
        assert_eq!(agreement.parent_club_id, parent_club);
        assert_eq!(agreement.borrowing_club_id, user_club);
        assert_eq!(agreement.wage_share_pct, 50);
        assert_eq!(agreement.optional_buy_fee, Some(250_000));
        assert_eq!(game.incoming_loan_count(user_club), 1);
        assert_eq!(
            game.world.player(player_id).and_then(|p| p.club_id),
            Some(user_club)
        );
        assert_eq!(game.player_owner_club_id(player_id), Some(parent_club));

        // Parent pays (100 - share)%, borrowing club pays share% in the ledger.
        let (share, parent_share) = crate::finance::loan_wage_shares(wage, 50);
        assert_eq!(share + parent_share, wage);
        let user_other: u32 = game
            .world
            .players
            .iter()
            .filter(|p| p.club_id == Some(user_club) && p.id != player_id)
            .map(|p| p.wage)
            .sum();
        let parent_other: u32 = game
            .world
            .players
            .iter()
            .filter(|p| p.club_id == Some(parent_club))
            .map(|p| p.wage)
            .sum();
        let user_senior_other: u32 = game
            .world
            .senior_players_of_club(user_club)
            .filter(|p| p.id != player_id)
            .map(|p| p.wage)
            .sum();
        let parent_senior_other: u32 = game
            .world
            .senior_players_of_club(parent_club)
            .map(|p| p.wage)
            .sum();
        assert_eq!(
            game.senior_player_wage_bill(user_club),
            user_senior_other + share
        );
        assert_eq!(
            game.senior_player_wage_bill(parent_club),
            parent_senior_other + parent_share
        );
        game.days_simulated = 7;
        let mut report = DayReport::new(game.date, game.date);
        game.pay_weekly_wages(&mut report);
        let user_ledger = game.finance.ledgers.get(&user_club).expect("user ledger");
        let parent_ledger = game
            .finance
            .ledgers
            .get(&parent_club)
            .expect("parent ledger");
        assert_eq!(user_ledger.player_wages, i64::from(user_other + share));
        assert_eq!(
            parent_ledger.player_wages,
            i64::from(parent_other + parent_share)
        );

        // Triggering the option converts the loan into a permanent transfer.
        let parent_before = game.world.club(parent_club).expect("club").balance;
        game.resolve_loan_option(player_id, true)
            .expect("option triggers");
        assert!(game.active_loan(player_id).is_none());
        assert_eq!(
            game.world.player(player_id).and_then(|p| p.club_id),
            Some(user_club)
        );
        assert_eq!(
            game.world.club(parent_club).expect("club").balance,
            parent_before + 250_000
        );
        assert!(game.transfer_history.iter().any(|record| {
            record.player_id == player_id && record.to_club_id == user_club && record.fee == 250_000
        }));
        game.validate().expect("loan option state valid");

        // Cap: four incoming loans are allowed, a fifth is rejected.
        for _ in 0..4 {
            let next_id = cheap_young_ai_player(&game, &used);
            used.insert(next_id);
            game.loan_list.insert(next_id);
            game.submit_loan_offer(next_id, 50, None, false, SquadRole::FirstTeam)
                .expect("loan within cap");
        }
        assert_eq!(game.incoming_loan_count(user_club), 4);
        let fifth = cheap_young_ai_player(&game, &used);
        game.loan_list.insert(fifth);
        let error = game
            .submit_loan_offer(fifth, 50, None, false, SquadRole::FirstTeam)
            .expect_err("fifth loan rejected");
        assert!(error.to_string().contains("cap"), "{error}");
        game.validate().expect("loan cap state valid");
    }

    #[test]
    fn expired_loans_return_to_parent_club_on_rollover() {
        let mut game = game();
        let user_club = game.user_club_id;
        let player_id = cheap_young_ai_player(&game, &HashSet::new());
        game.loan_list.insert(player_id);
        let parent_club = game
            .world
            .player(player_id)
            .and_then(|p| p.club_id)
            .expect("parent");
        let potential = game
            .world
            .player(player_id)
            .expect("player")
            .hidden
            .potential;
        game.submit_loan_offer(player_id, 50, None, false, SquadRole::FirstTeam)
            .expect("loan");
        assert_eq!(
            game.world.player(player_id).and_then(|p| p.club_id),
            Some(user_club)
        );
        game.advance_days(365).expect("season rollover");
        let returned = game.world.player(player_id).expect("player preserved");
        assert_eq!(returned.club_id, Some(parent_club));
        assert_eq!(returned.hidden.potential, potential);
        assert!(game.active_loan(player_id).is_none());
        game.validate().expect("post-rollover state valid");
    }

    #[test]
    fn release_clause_auto_accepts_and_sell_on_pays_windfall() {
        let mut game = game();
        let user_club = game.user_club_id;
        if let Some(club) = game
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == user_club)
        {
            club.balance = 100_000_000;
            club.wage_budget = 2_000_000;
        }
        let (player_id, parent_club) = game
            .world
            .players
            .iter()
            .filter(|player| {
                player.squad_tier == SquadTier::Senior
                    && player.club_id.is_some_and(|club_id| club_id != user_club)
                    && player.age >= 26
                    && player.hidden.potential < player.hidden.current_ability.saturating_add(10)
            })
            .find(|player| !game.should_demand_release_clause(player))
            .map(|player| (player.id, player.club_id.expect("club")))
            .expect("low-profile target");
        let clause = 100_000;
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .expect("player");
            player.release_clause = Some(clause);
        }
        let demand = contract_demand(
            game.world.player(player_id).expect("player"),
            game.user_club(),
            SquadRole::Rotation,
        );
        let negotiation_id = game
            .submit_transfer_bid_with_options(
                player_id,
                clause,
                demand,
                3,
                SquadRole::Rotation,
                0,
                None,
            )
            .expect("bid submitted");
        if let Some(negotiation) = game
            .transfer_negotiations
            .iter_mut()
            .find(|item| item.id == negotiation_id)
        {
            negotiation.decision_on = game.date;
        }
        let mut report = DayReport::new(game.date, game.date);
        game.process_pending_transfer_negotiations(&mut report);
        let negotiation = game
            .transfer_negotiations
            .iter()
            .find(|item| item.id == negotiation_id)
            .expect("negotiation");
        assert_eq!(
            negotiation.status,
            TransferNegotiationStatus::Accepted,
            "{}",
            negotiation.message
        );
        assert_eq!(
            game.world.player(player_id).and_then(|p| p.club_id),
            Some(user_club)
        );
        assert!(game.world.club(parent_club).expect("seller").balance > 0);

        // Sell-on clause: user is beneficiary, then the player is sold on.
        let (sold_player_id, seller_club) = game
            .world
            .players
            .iter()
            .filter(|player| {
                player.squad_tier == SquadTier::Senior
                    && player
                        .club_id
                        .is_some_and(|club_id| club_id != user_club && club_id != parent_club)
                    && player.age >= 24
            })
            .map(|player| (player.id, player.club_id.expect("club")))
            .next()
            .expect("second player");
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == sold_player_id)
                .expect("player");
            player.sell_on_clause = Some(crate::SellOnClause {
                beneficiary_club_id: user_club,
                percentage: 20,
            });
        }
        let fee = 1_000_000;
        let payout = fee * 20 / 100;
        let seller_before = game.world.club(seller_club).expect("seller").balance;
        let buyer_before = game.world.club(user_club).expect("buyer").balance;
        let user_income_before = game
            .finance
            .ledgers
            .get(&user_club)
            .map_or(0, |ledger| ledger.transfer_income);
        let seller_income_before = game
            .finance
            .ledgers
            .get(&seller_club)
            .map_or(0, |ledger| ledger.transfer_income);
        let wage = 5_000;
        game.complete_transfer_with_terms(
            sold_player_id,
            user_club,
            fee,
            wage,
            3,
            SquadRole::Rotation,
            None,
            0,
        )
        .expect("paid transfer");
        assert_eq!(
            game.world.club(seller_club).expect("seller").balance,
            seller_before + fee - payout
        );
        assert_eq!(
            game.world.club(user_club).expect("buyer").balance,
            buyer_before - fee + payout
        );
        assert_eq!(
            game.finance
                .ledgers
                .get(&user_club)
                .map_or(0, |ledger| ledger.transfer_income),
            user_income_before + payout
        );
        assert_eq!(
            game.finance
                .ledgers
                .get(&seller_club)
                .map_or(0, |ledger| ledger.transfer_income),
            seller_income_before + fee - payout
        );
        assert!(game
            .world
            .player(sold_player_id)
            .is_some_and(|player| player.sell_on_clause.is_none()));
        assert!(game
            .inbox
            .iter()
            .any(|item| item.headline.starts_with("Sell-on windfall")));
        game.validate().expect("clause state valid");
    }

    #[test]
    fn bosman_pre_contract_window_rollover_and_duplicate_guard() {
        let mut game = game();
        let user_club = game.user_club_id;
        if let Some(club) = game
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == user_club)
        {
            club.balance = 100_000_000;
            club.wage_budget = 2_000_000;
        }
        let (player_id, old_club) = game
            .world
            .players
            .iter()
            .filter(|player| {
                player.squad_tier == SquadTier::Senior
                    && player.club_id.is_some_and(|club_id| club_id != user_club)
                    && player.age >= 25
                    && player.hidden.potential < player.hidden.current_ability.saturating_add(10)
            })
            .find(|player| !game.should_demand_release_clause(player))
            .map(|player| (player.id, player.club_id.expect("club")))
            .expect("target");
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .expect("player");
            player.contract_expires = GameDate::new(2026, 6, 30).expect("date");
        }
        game.date = GameDate::new(2025, 12, 15).expect("date");
        assert!(!game.is_pre_contract_eligible(player_id));
        let wage = contract_demand(
            game.world.player(player_id).expect("player"),
            game.user_club(),
            SquadRole::Rotation,
        );
        assert!(game
            .submit_pre_contract_offer(player_id, wage, 3, SquadRole::Rotation, None)
            .is_err());
        game.date = GameDate::new(2026, 1, 1).expect("date");
        assert!(game.is_pre_contract_eligible(player_id));
        let negotiation_id = game
            .submit_pre_contract_offer(player_id, wage, 3, SquadRole::Rotation, None)
            .expect("pre-contract offer");
        let duplicate = game
            .submit_pre_contract_offer(player_id, wage, 3, SquadRole::Rotation, None)
            .expect_err("duplicate approach blocked");
        assert!(duplicate.to_string().contains("already"), "{duplicate}");
        if let Some(negotiation) = game
            .transfer_negotiations
            .iter_mut()
            .find(|item| item.id == negotiation_id)
        {
            negotiation.decision_on = game.date;
        }
        let mut report = DayReport::new(game.date, game.date);
        game.process_pending_transfer_negotiations(&mut report);
        let negotiation = game
            .transfer_negotiations
            .iter()
            .find(|item| item.id == negotiation_id)
            .expect("negotiation");
        assert_eq!(
            negotiation.status,
            TransferNegotiationStatus::Accepted,
            "{}",
            negotiation.message
        );
        assert_eq!(game.pending_transfers.len(), 1);
        let pending = &game.pending_transfers[0];
        assert_eq!(pending.player_id, player_id);
        assert_eq!(pending.from_club_id, old_club);
        assert_eq!(pending.to_club_id, user_club);
        assert_eq!(
            pending.effective_date,
            GameDate::new(2026, 7, 1).expect("date")
        );
        assert_eq!(
            game.world.player(player_id).and_then(|p| p.club_id),
            Some(old_club)
        );
        let duplicate_pending = game
            .submit_pre_contract_offer(player_id, wage, 3, SquadRole::Rotation, None)
            .expect_err("pending move blocks another approach");
        assert!(
            duplicate_pending.to_string().contains("already"),
            "{duplicate_pending}"
        );

        // Rollover executes the agreed move for no fee.
        game.date = GameDate::new(2026, 6, 30).expect("date");
        game.advance_days(1).expect("rollover");
        assert_eq!(
            game.world.player(player_id).and_then(|p| p.club_id),
            Some(user_club)
        );
        assert!(game.pending_transfers.is_empty());
        assert!(game.transfer_history.iter().any(|record| {
            record.player_id == player_id && record.to_club_id == user_club && record.fee == 0
        }));
        game.validate().expect("bosman state valid");
    }

    #[test]
    fn reject_all_offers_auto_rejects_incoming_bids_and_clears_transfer_list() {
        let mut game = game();
        let user_club = game.user_club_id;
        let player_id = game
            .world
            .senior_players_of_club(user_club)
            .next()
            .expect("a user player")
            .id;
        let bidder_id = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != user_club)
            .expect("an AI club")
            .id;

        game.set_transfer_listed(player_id, true)
            .expect("transfer list player");
        assert!(game.transfer_list.contains(&player_id));
        game.set_reject_all_offers(player_id, true)
            .expect("reject all offers");
        assert!(
            game.world
                .player(player_id)
                .expect("player")
                .reject_all_offers
        );
        assert!(!game.transfer_list.contains(&player_id));
        assert!(!game.is_transfer_listed(player_id));

        // The statuses are mutually exclusive in the other direction too.
        game.set_transfer_listed(player_id, true)
            .expect("re-list player");
        assert!(
            !game
                .world
                .player(player_id)
                .expect("player")
                .reject_all_offers
        );

        // Enabling the policy clears any pending incoming offers for him.
        let mut report = DayReport::new(game.date, game.date);
        assert!(game.create_incoming_offer(bidder_id, player_id, 1_000_000, &mut report));
        assert_eq!(game.active_transfer_offers().len(), 1);
        game.set_reject_all_offers(player_id, true)
            .expect("reject all offers");
        assert!(game.active_transfer_offers().is_empty());

        // A fresh AI bid is rejected silently: no offer and no inbox interrupt.
        let inbox_before = game.inbox.len();
        let mut report = DayReport::new(game.date, game.date);
        assert!(!game.create_incoming_offer(bidder_id, player_id, 2_000_000, &mut report));
        assert!(game.active_transfer_offers().is_empty());
        assert_eq!(game.inbox.len(), inbox_before);
        assert!(!report.transfer_offer_received);

        // Incoming loan offers are rejected by the same policy, even when the
        // player is still on the loan list.
        game.set_loan_listed(player_id, true)
            .expect("loan list player");
        assert!(!game.try_ai_loan_offer_for_user(&mut report));
        assert!(game.loan_offers.is_empty());

        // Protect the whole senior squad: Continue must never stop for a bid.
        let protected: Vec<PlayerId> = game
            .world
            .players
            .iter()
            .filter(|player| player.club_id == Some(user_club))
            .map(|player| player.id)
            .collect();
        for id in protected {
            game.set_reject_all_offers(id, true)
                .expect("protect player");
        }
        let stop_date = GameDate::new(2025, 8, 2).expect("valid date");
        for _ in 0..40 {
            if game.date >= stop_date {
                break;
            }
            let report = game.advance_day().expect("continue");
            assert_ne!(
                report.stop,
                Some(StopReason::TransferOffer),
                "protected players must not pause Continue"
            );
        }
        assert!(game.date >= stop_date);
        assert!(game.active_transfer_offers().is_empty());
        assert!(game.loan_offers.is_empty());
        game.validate().expect("protected squad state is valid");
    }

    #[test]
    fn reject_all_offers_still_allows_release_clause_transfers() {
        let mut game = game();
        let user_club = game.user_club_id;
        let buyer_id = game
            .world
            .clubs
            .iter()
            .filter(|club| club.id != user_club)
            .max_by_key(|club| club.balance)
            .expect("an AI club")
            .id;

        // Pick a player/date pair where the AI release-clause roll fires.
        let mut selection = None;
        'search: for day in 1..=28u8 {
            for player in game.world.senior_players_of_club(user_club) {
                let roll = (player.id.wrapping_mul(17) + u32::from(day) + u32::from(7u8) * 7) % 100;
                if roll < 35 {
                    selection = Some((player.id, day, player.position.group()));
                    break 'search;
                }
            }
        }
        let (player_id, day, group) = selection.expect("a release clause roll candidate");
        game.date = GameDate::new(2025, 7, day).expect("valid date");
        let buyer_nation = game.world.club(buyer_id).expect("buyer").nation_id;
        {
            let buyer = game
                .world
                .clubs
                .iter_mut()
                .find(|club| club.id == buyer_id)
                .expect("buyer");
            buyer.balance = 1_000_000_000;
            buyer.wage_budget = 10_000_000;
        }

        // Create an emergency need in the target's position group so the AI
        // attempts the signing without the discretionary RNG gate.
        let minimum = SquadShape::minimum_for_group(group);
        let buyer_group: Vec<PlayerId> = game
            .world
            .senior_players_of_club(buyer_id)
            .filter(|player| player.position.group() == group)
            .map(|player| player.id)
            .collect();
        let mut group_count = buyer_group.len() as u32;
        for other_id in buyer_group {
            if group_count < minimum {
                break;
            }
            let other = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == other_id)
                .expect("buyer player");
            other.club_id = None;
            other.squad_number = None;
            other.hidden.current_ability = 40;
            other.hidden.potential = 40;
            group_count = group_count.saturating_sub(1);
        }

        // Make the protected user player the clear best target and set a
        // mandatory release clause.
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .expect("target player");
            player.nation_id = buyer_nation;
            player.age = 24;
            player.wage = 1_000;
            player.hidden.current_ability = 200;
            player.hidden.potential = 200;
            player.release_clause = Some(50_000);
            player.traits.clear();
            player.squad_tier = SquadTier::Senior;
        }
        for player in &mut game.world.players {
            if player.id != player_id && player.position.group() == group {
                player.hidden.current_ability = player.hidden.current_ability.min(140);
                player.hidden.potential = player.hidden.potential.min(140);
            }
        }
        game.set_reject_all_offers(player_id, true)
            .expect("reject all offers");
        assert!(
            game.world
                .player(player_id)
                .expect("target")
                .reject_all_offers
        );

        let inbox_before = game.inbox.len();
        let mut report = DayReport::new(game.date, game.date);
        let signed = game.ai_try_signing(buyer_id, &mut report, &HashSet::new());
        assert_eq!(signed, Some(player_id));
        assert_eq!(
            game.world
                .player(player_id)
                .and_then(|player| player.club_id),
            Some(buyer_id)
        );
        assert!(
            !game
                .world
                .player(player_id)
                .expect("target")
                .reject_all_offers
        );
        assert!(game.active_transfer_offers().is_empty());
        assert!(game
            .inbox
            .iter()
            .skip(inbox_before)
            .any(|item| item.headline.starts_with("Release clause triggered")));
        game.validate().expect("release clause state is valid");
    }

    #[test]
    fn reject_all_incoming_offers_clears_transfer_and_loan_bids() {
        let mut game = game();
        let user_club = game.user_club_id;
        let players: Vec<PlayerId> = game
            .world
            .senior_players_of_club(user_club)
            .take(2)
            .map(|player| player.id)
            .collect();
        assert_eq!(players.len(), 2);
        let bidder_id = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != user_club)
            .expect("AI club")
            .id;
        let mut report = DayReport::new(game.date, game.date);
        for (index, player_id) in players.iter().enumerate() {
            assert!(game.create_incoming_offer(
                bidder_id,
                *player_id,
                500_000 + index as i64 * 50_000,
                &mut report
            ));
        }
        game.loan_offers.push(LoanOffer {
            id: 1,
            player_id: players[0],
            from_club_id: user_club,
            to_club_id: bidder_id,
            wage_share_pct: 50,
            optional_buy_fee: None,
            can_recall: false,
            playing_time: SquadRole::Rotation,
            received_on: game.date,
            expires_on: game.date.add_days(7),
        });
        assert_eq!(game.active_transfer_offers().len(), 2);
        assert_eq!(game.loan_offers.len(), 1);

        assert_eq!(game.reject_all_incoming_offers(), 3);
        assert!(game.transfer_offers.is_empty());
        assert!(game.loan_offers.is_empty());
        game.validate().expect("bulk rejected state is valid");
    }

    #[test]
    fn legacy_save_without_reject_all_offers_defaults_to_false() {
        let game = game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let players = value
            .get_mut("world")
            .and_then(|world| world.get_mut("players"))
            .and_then(|players| players.as_array_mut())
            .expect("players array");
        for player in players {
            player
                .as_object_mut()
                .expect("player object")
                .remove("reject_all_offers");
        }
        let legacy_json = serde_json::to_string(&value).expect("legacy json");
        let legacy: Game = serde_json::from_str(&legacy_json).expect("legacy save parses");
        assert!(legacy
            .world
            .players
            .iter()
            .all(|player| !player.reject_all_offers));
        legacy.validate().expect("legacy save is valid");
    }

    #[test]
    fn legacy_save_without_transfer_mechanics_fields_loads_with_defaults() {
        let game = game();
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
        let mut legacy: Game = serde_json::from_str(&legacy_json).expect("legacy game parses");
        assert!(legacy.loans.is_empty());
        assert!(legacy.loan_list.is_empty());
        assert!(legacy.pending_transfers.is_empty());
        assert!(legacy
            .world
            .players
            .iter()
            .all(|player| player.release_clause.is_none() && player.sell_on_clause.is_none()));
        legacy.ensure_support_data();
        legacy.validate().expect("legacy game valid");
        let old_terms: TransferTerms =
            serde_json::from_str(r#"{"fee":1000,"wage":500,"contract_years":3,"role":"rotation"}"#)
                .expect("old terms parse");
        assert_eq!(old_terms.sell_on_pct, 0);
        assert_eq!(old_terms.release_clause, None);
    }

    #[test]
    fn next_user_fixture_resolves_cup_ties_and_advance_day_stops_there() {
        let mut checked = 0;
        for competition in [
            crate::FixtureCompetition::DomesticCup,
            crate::FixtureCompetition::ContinentalCup,
        ] {
            let mut game = game();
            let Some(target) = game
                .world
                .fixtures
                .iter()
                .filter(|fixture| {
                    fixture.season_start_year == game.season_start_year
                        && fixture.competition == competition
                        && fixture.result.is_none()
                        && (fixture.home_club_id == game.user_club_id
                            || fixture.away_club_id == game.user_club_id)
                })
                .min_by_key(|fixture| (fixture.date, fixture.id))
                .cloned()
            else {
                continue;
            };
            let next_league_date = game
                .world
                .fixtures
                .iter()
                .filter(|fixture| {
                    fixture.season_start_year == game.season_start_year
                        && fixture.competition == crate::FixtureCompetition::League
                        && fixture.date > target.date
                        && (fixture.home_club_id == game.user_club_id
                            || fixture.away_club_id == game.user_club_id)
                })
                .map(|fixture| fixture.date)
                .min()
                .expect("a league fixture follows the cup tie");
            assert!(target.date < next_league_date);

            let wait = game.date.days_until(target.date).saturating_sub(1);
            game.advance_days(wait).expect("advance to eve of cup tie");
            let next = game.next_user_fixture().expect("next user fixture");
            assert_eq!(next.fixture_id, target.id);
            assert_eq!(next.competition, competition);
            assert!(next.is_cup);
            assert!(!next.competition_label.is_empty());
            assert!(next.stage_label.is_some());
            assert_eq!(next.is_home, target.home_club_id == game.user_club_id);

            let report = game.advance_day().expect("continue stops on cup day");
            assert_eq!(report.stop, Some(StopReason::UserMatch));
            assert_eq!(report.to, target.date);
            assert_eq!(
                report.user_match.expect("cup match summary").fixture_id,
                target.id
            );
            assert!(
                game.pending_user_fixture().is_none(),
                "the cup tie was simulated, not left pending"
            );
            checked += 1;
        }
        assert!(checked >= 1, "expected at least one user cup competition");
    }
}
