//! Read and write DTOs for the desktop management screens.
//!
//! These mirrors keep `sim-core` free of Specta. All dates are ISO strings when
//! the frontend needs to sort them, with a display string alongside. Values are
//! estimated from ability and age because the simulation does not store a
//! transfer market yet.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sim_core::{
    contract_expiry_status, positional_familiarity, retraining_estimated_weeks,
    scout_status_for_player, Attributes, Club, ContractExpiryFilter, ContractExpiryStatus, Fixture,
    Formation, FormationLine, Game, GameDate, League, Marking, MatchResult, Mentality,
    PassingStyle, Player, PlayerTrait, Position, PositionGroup, Pressing, ScoutStatusFilter,
    StaffRole, Tactics, TransferInterest, TransferInterestAssessment, TransferInterestModel,
};
use specta::Type;

use crate::game_dto::MatchSummaryView;
use crate::identity_dto::{self, ClubIdentitySummaryView, IdentityFitView, MatchIdentityPulseView};
use crate::visual_dto::{
    BadgeMotifView, BadgePatternView, BadgeShapeView, ClubVisualView, KitPatternView,
};
use sim_core::IdentityFitBaseline;

/// Serializable transfer-interest tier for Player Search rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TransferInterestView {
    Keen,
    Open,
    Doubtful,
    Uninterested,
}

impl From<TransferInterest> for TransferInterestView {
    fn from(tier: TransferInterest) -> Self {
        match tier {
            TransferInterest::Keen => Self::Keen,
            TransferInterest::Open => Self::Open,
            TransferInterest::Doubtful => Self::Doubtful,
            TransferInterest::Uninterested => Self::Uninterested,
        }
    }
}

/// Serializable contract-expiry bucket for a Player Search row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ContractExpiryStatusView {
    FreeAgent,
    #[serde(rename = "within_6_months")]
    Within6Months,
    #[serde(rename = "within_1_year")]
    Within1Year,
    Beyond,
}

impl From<ContractExpiryStatus> for ContractExpiryStatusView {
    fn from(status: ContractExpiryStatus) -> Self {
        match status {
            ContractExpiryStatus::FreeAgent => Self::FreeAgent,
            ContractExpiryStatus::Within6Months => Self::Within6Months,
            ContractExpiryStatus::Within1Year => Self::Within1Year,
            ContractExpiryStatus::Beyond => Self::Beyond,
        }
    }
}

/// Contract-expiry filter option for Player Search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ContractExpiryFilterView {
    Any,
    #[serde(rename = "within_6_months")]
    Within6Months,
    #[serde(rename = "within_1_year")]
    Within1Year,
}

impl From<ContractExpiryFilterView> for ContractExpiryFilter {
    fn from(filter: ContractExpiryFilterView) -> Self {
        match filter {
            ContractExpiryFilterView::Any => Self::Any,
            ContractExpiryFilterView::Within6Months => Self::Within6Months,
            ContractExpiryFilterView::Within1Year => Self::Within1Year,
        }
    }
}

/// Scout-status filter option for Player Search.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum ScoutStatusFilterView {
    All,
    Scouted,
    Unscouted,
}

impl From<ScoutStatusFilterView> for ScoutStatusFilter {
    fn from(filter: ScoutStatusFilterView) -> Self {
        match filter {
            ScoutStatusFilterView::All => Self::All,
            ScoutStatusFilterView::Scouted => Self::Scouted,
            ScoutStatusFilterView::Unscouted => Self::Unscouted,
        }
    }
}

/// Full Player Search filter payload shared with the Tauri command.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerSearchFilter {
    pub query: String,
    pub position: Option<String>,
    pub min_age: u8,
    pub max_age: u8,
    pub max_value: Option<i64>,
    pub min_ability: u8,
    pub min_finishing: u8,
    pub min_passing: u8,
    pub min_tackling: u8,
    pub min_pace: u8,
    pub min_goalkeeping: u8,
    pub free_agents_only: bool,
    pub transfer_listed_only: bool,
    pub fits_identity_only: bool,
    pub realistic_only: bool,
    pub contract_expiry: ContractExpiryFilterView,
    pub nation_id: Option<u32>,
    pub league_id: Option<u32>,
    pub scout_status: ScoutStatusFilterView,
}

impl Default for PlayerSearchFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            position: None,
            min_age: 15,
            max_age: 50,
            max_value: None,
            min_ability: 0,
            min_finishing: 0,
            min_passing: 0,
            min_tackling: 0,
            min_pace: 0,
            min_goalkeeping: 0,
            free_agents_only: false,
            transfer_listed_only: false,
            fits_identity_only: false,
            realistic_only: false,
            contract_expiry: ContractExpiryFilterView::Any,
            nation_id: None,
            league_id: None,
            scout_status: ScoutStatusFilterView::All,
        }
    }
}

impl PlayerSearchFilter {
    pub fn to_core(&self) -> sim_core::PlayerSearchFilter {
        sim_core::PlayerSearchFilter {
            query: self.query.clone(),
            position: self.position.clone(),
            min_age: self.min_age,
            max_age: self.max_age,
            max_value: self.max_value,
            min_ability: self.min_ability,
            min_finishing: self.min_finishing,
            min_passing: self.min_passing,
            min_tackling: self.min_tackling,
            min_pace: self.min_pace,
            min_goalkeeping: self.min_goalkeeping,
            free_agents_only: self.free_agents_only,
            transfer_listed_only: self.transfer_listed_only,
            fits_identity_only: self.fits_identity_only,
            realistic_only: self.realistic_only,
            contract_expiry: self.contract_expiry.into(),
            nation_id: self.nation_id,
            league_id: self.league_id,
            scout_status: self.scout_status.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AttributeView {
    pub finishing: u8,
    pub passing: u8,
    pub dribbling: u8,
    pub tackling: u8,
    pub marking: u8,
    pub crossing: u8,
    pub goalkeeping: u8,
    pub decisions: u8,
    pub vision: u8,
    pub composure: u8,
    pub work_rate: u8,
    pub leadership: u8,
    pub pace: u8,
    pub stamina: u8,
    pub strength: u8,
}

impl From<Attributes> for AttributeView {
    fn from(attributes: Attributes) -> Self {
        Self {
            finishing: attributes.finishing,
            passing: attributes.passing,
            dribbling: attributes.dribbling,
            tackling: attributes.tackling,
            marking: attributes.marking,
            crossing: attributes.crossing,
            goalkeeping: attributes.goalkeeping,
            decisions: attributes.decisions,
            vision: attributes.vision,
            composure: attributes.composure,
            work_rate: attributes.work_rate,
            leadership: attributes.leadership,
            pace: attributes.pace,
            stamina: attributes.stamina,
            strength: attributes.strength,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AttributeDeltaView {
    pub finishing: i8,
    pub passing: i8,
    pub dribbling: i8,
    pub tackling: i8,
    pub marking: i8,
    pub crossing: i8,
    pub goalkeeping: i8,
    pub decisions: i8,
    pub vision: i8,
    pub composure: i8,
    pub work_rate: i8,
    pub leadership: i8,
    pub pace: i8,
    pub stamina: i8,
    pub strength: i8,
}

impl From<sim_core::AttributeDeltas> for AttributeDeltaView {
    fn from(deltas: sim_core::AttributeDeltas) -> Self {
        Self {
            finishing: deltas.finishing,
            passing: deltas.passing,
            dribbling: deltas.dribbling,
            tackling: deltas.tackling,
            marking: deltas.marking,
            crossing: deltas.crossing,
            goalkeeping: deltas.goalkeeping,
            decisions: deltas.decisions,
            vision: deltas.vision,
            composure: deltas.composure,
            work_rate: deltas.work_rate,
            leadership: deltas.leadership,
            pace: deltas.pace,
            stamina: deltas.stamina,
            strength: deltas.strength,
        }
    }
}

impl From<AttributeView> for Attributes {
    fn from(attributes: AttributeView) -> Self {
        Self {
            finishing: attributes.finishing,
            passing: attributes.passing,
            dribbling: attributes.dribbling,
            tackling: attributes.tackling,
            marking: attributes.marking,
            crossing: attributes.crossing,
            goalkeeping: attributes.goalkeeping,
            decisions: attributes.decisions,
            vision: attributes.vision,
            composure: attributes.composure,
            work_rate: attributes.work_rate,
            leadership: attributes.leadership,
            pace: attributes.pace,
            stamina: attributes.stamina,
            strength: attributes.strength,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum PositionView {
    #[serde(rename = "GK")]
    Goalkeeper,
    #[serde(rename = "DC")]
    CentreBack,
    #[serde(rename = "DL")]
    LeftBack,
    #[serde(rename = "DR")]
    RightBack,
    #[serde(rename = "DM")]
    DefensiveMidfielder,
    #[serde(rename = "MC")]
    CentreMidfielder,
    #[serde(rename = "AM")]
    AttackingMidfielder,
    #[serde(rename = "AML")]
    LeftWing,
    #[serde(rename = "AMR")]
    RightWing,
    #[serde(rename = "ST")]
    Striker,
}

impl PositionView {
    pub fn to_position(self) -> Position {
        match self {
            Self::Goalkeeper => Position::Goalkeeper,
            Self::CentreBack => Position::CentreBack,
            Self::LeftBack => Position::LeftBack,
            Self::RightBack => Position::RightBack,
            Self::DefensiveMidfielder => Position::DefensiveMidfielder,
            Self::CentreMidfielder => Position::CentreMidfielder,
            Self::AttackingMidfielder => Position::AttackingMidfielder,
            Self::LeftWing => Position::LeftWing,
            Self::RightWing => Position::RightWing,
            Self::Striker => Position::Striker,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PositionFamiliarityView {
    pub slot: String,
    pub tier: String,
    pub tier_label: String,
    pub multiplier: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRetrainingOptionView {
    pub position: String,
    pub position_label: String,
    pub tier: String,
    pub tier_label: String,
    pub multiplier: f32,
    pub estimated_weeks: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRetrainingView {
    pub target_position: Option<String>,
    pub target_position_label: Option<String>,
    pub progress: u8,
    pub estimated_weeks_remaining: Option<u8>,
    pub options: Vec<PlayerRetrainingOptionView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerTraitView {
    pub code: String,
    pub label: String,
    pub description: String,
}

impl From<PlayerTrait> for PlayerTraitView {
    fn from(trait_kind: PlayerTrait) -> Self {
        Self {
            code: trait_kind.code().to_string(),
            label: trait_kind.label().to_string(),
            description: trait_kind.description().to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LineupSynergyView {
    pub kind: String,
    pub name: String,
    pub effect: String,
    pub tier: String,
    pub tier_label: String,
    pub bonus_percent: f32,
    pub starts_together: u16,
    pub slot_a: u16,
    pub slot_b: u16,
    pub player_a: u32,
    pub player_b: u32,
    pub player_a_name: String,
    pub player_b_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NearSynergyView {
    pub kind: String,
    pub name: String,
    pub effect: String,
    pub tier: String,
    pub tier_label: String,
    pub bonus_percent: f32,
    pub starts_together: u16,
    pub starts_remaining: u16,
    pub slot_a: u16,
    pub slot_b: u16,
    pub player_a: u32,
    pub player_b: u32,
    pub player_a_name: String,
    pub player_b_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummaryView {
    pub id: u32,
    pub name: String,
    pub club_id: Option<u32>,
    pub club_name: String,
    pub club_short: String,
    pub nation: String,
    pub nation_id: u32,
    pub position: String,
    pub natural_position: String,
    pub position_label: String,
    pub position_group: String,
    pub secondary_positions: Vec<String>,
    /// Shared familiarity lookup for every position, so the UI never re-implements rules.
    pub familiarity_profile: Vec<PositionFamiliarityView>,
    pub retraining_position: Option<String>,
    pub retraining_progress: u8,
    pub age: u8,
    pub squad_number: Option<u8>,
    pub morale: u8,
    pub form: u8,
    pub fitness: u8,
    pub current_ability: u8,
    pub potential: u8,
    /// Assistant-manager star rating (1.0–5.0, half-star steps) relative to the
    /// player's own senior squad.
    pub star_rating: f32,
    /// Exact (true) or a deterministic estimate (false).
    pub scouted: bool,
    /// `known`, `scouted`, `in_progress`, or `unscouted`.
    pub scout_status: String,
    pub scouting_days_remaining: Option<u16>,
    pub league_id: Option<u32>,
    pub league_name: String,
    pub ability_low: u8,
    pub ability_high: u8,
    /// Attribute bands. They collapse to the same value once scouted.
    pub attributes_low: AttributeView,
    pub attributes_high: AttributeView,
    pub transfer_listed: bool,
    pub reject_all_offers: bool,
    pub value: i64,
    pub wage: u32,
    pub contract_expires: String,
    pub apps: u16,
    pub starts: u16,
    pub goals: u16,
    pub assists: u16,
    pub minutes: u16,
    pub average_rating: f64,
    pub injured: bool,
    pub injury_days: Option<u16>,
    pub starter: bool,
    pub attributes: AttributeView,
    /// Sum of all visible attribute changes since the stored snapshot.
    pub attribute_change_total: i16,
    /// `senior` or `academy`.
    pub squad_tier: String,
    pub youth_apps: u16,
    pub youth_starts: u16,
    pub youth_goals: u16,
    pub youth_assists: u16,
    pub youth_average_rating: f64,
    pub youth_clean_sheets: u16,
    /// Transparent, explainable fit against the managed club's identity.
    pub identity_fit: IdentityFitView,
    /// Shared transfer-interest tier for the managed club.
    pub interest_tier: TransferInterestView,
    pub interest_reason: String,
    /// Contract expiry bucket relative to the current game date.
    pub contract_expiry: ContractExpiryStatusView,
    /// Visible personality traits.
    pub traits: Vec<PlayerTraitView>,
    pub is_captain: bool,
    pub is_vice_captain: bool,
    /// Contract release clause, if one is written into the deal.
    pub release_clause: Option<i64>,
    pub sell_on_percentage: Option<u8>,
    pub sell_on_beneficiary_club_name: Option<String>,
    pub loan_info: Option<PlayerLoanView>,
    pub pending_transfer: Option<PlayerPendingTransferView>,
    pub pre_contract_eligible: bool,
    pub on_loan_list: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerLoanView {
    pub parent_club_id: u32,
    pub parent_club_name: String,
    pub borrowing_club_id: u32,
    pub borrowing_club_name: String,
    pub wage_share_pct: u8,
    pub optional_buy_fee: Option<i64>,
    pub end_date: String,
    pub can_recall: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerPendingTransferView {
    pub from_club_id: u32,
    pub from_club_name: String,
    pub to_club_id: u32,
    pub to_club_name: String,
    pub effective_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCareerSeasonView {
    pub season: String,
    pub season_start_year: u16,
    pub club_id: Option<u32>,
    pub club_name: String,
    pub league_id: Option<u32>,
    pub league_name: String,
    pub apps: u16,
    pub starts: u16,
    pub minutes: u16,
    pub goals: u16,
    pub assists: u16,
    pub clean_sheets: u16,
    pub avg_rating: f64,
    pub transfer_fee: Option<i64>,
    pub is_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCareerHonorView {
    pub season: String,
    pub season_start_year: u16,
    pub kind: String,
    pub label: String,
    pub club_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerIconicNumberView {
    pub number: u8,
    pub legend_name: String,
    pub retired_season: u32,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerProfileView {
    pub player: PlayerSummaryView,
    #[serde(default)]
    pub iconic_number: Option<PlayerIconicNumberView>,
    pub archetype: String,
    pub consistency: u8,
    pub injury_proneness: u8,
    pub club: Option<ClubRefView>,
    pub injury: Option<InjuryView>,
    pub contract: ContractView,
    /// Same transparent fit as the player summary, lifted for profile badges.
    pub identity_fit: IdentityFitView,
    pub history: Vec<PlayerCareerSeasonView>,
    pub honors: Vec<PlayerCareerHonorView>,
    /// Exact per-attribute change against the season snapshot.
    pub attribute_deltas: AttributeDeltaView,
    /// Development explanation for managed players.
    pub development_note: Option<String>,
    pub monthly_award_count: u32,
    pub latest_monthly_award: Option<String>,
    pub retraining: PlayerRetrainingView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubRefView {
    pub id: u32,
    pub name: String,
    pub short_name: String,
    pub league_id: u32,
    pub league_name: String,
    pub position: Option<u16>,
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub home_kit_pattern: KitPatternView,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_kit_pattern: KitPatternView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InjuryView {
    pub severity: String,
    pub label: String,
    pub days_remaining: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ContractView {
    pub wage: u32,
    pub expires: String,
    pub expires_iso: String,
    pub squad_number: Option<u8>,
    pub release_clause: Option<i64>,
    pub sell_on_percentage: Option<u8>,
    pub sell_on_beneficiary_club_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SquadView {
    pub club_id: u32,
    pub club_name: String,
    pub club_short: String,
    pub league_id: u32,
    pub league_name: String,
    pub league_position: Option<u16>,
    pub balance: i64,
    pub wage_budget: u32,
    pub weekly_wage_spend: u32,
    pub squad_value: i64,
    pub average_age: f64,
    pub formation: String,
    pub mentality: String,
    pub passing: String,
    pub pressing: String,
    pub marking: String,
    pub starters: Vec<u32>,
    pub captain_id: Option<u32>,
    pub vice_captain_id: Option<u32>,
    /// Assistant manager rating (0–20) backing the star-rating column.
    pub assistant_rating: u8,
    pub players: Vec<PlayerSummaryView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TacticsSlotView {
    /// Slot order matches the starting-XI array.
    pub index: u16,
    pub position: String,
    pub position_label: String,
    /// `gk`, `def`, `mid`, or `att`.
    pub line: String,
    /// `0` left, `1` centre, `2` right.
    pub lane: u8,
    pub player_id: Option<u32>,
    /// Natural position of the assigned player, if any.
    pub player_position: Option<String>,
    pub secondary_positions: Vec<String>,
    /// Shared familiarity tier/multiplier for this player in this slot.
    pub familiarity_tier: Option<String>,
    pub familiarity_tier_label: Option<String>,
    pub familiarity_multiplier: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TacticsView {
    pub formation: String,
    pub mentality: String,
    pub passing: String,
    pub pressing: String,
    pub marking: String,
    pub starters: Vec<u32>,
    pub slots: Vec<TacticsSlotView>,
    pub bench: Vec<u32>,
    pub identity_preset_label: String,
    pub tactical_fit_score: u8,
    pub tactical_fit_label: String,
    pub captain_id: Option<u32>,
    pub vice_captain_id: Option<u32>,
    pub synergies: Vec<LineupSynergyView>,
    /// Qualifying pairs within five starts of unlocking their Active tier.
    #[serde(default)]
    pub near_synergies: Vec<NearSynergyView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TacticsRequest {
    pub formation: String,
    pub mentality: String,
    pub passing: String,
    pub pressing: String,
    #[serde(default = "default_marking_code")]
    pub marking: String,
    pub lineup: Option<Vec<u32>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueSummaryView {
    pub id: u32,
    pub name: String,
    pub nation: String,
    pub tier: u8,
    pub reputation: u8,
    pub promotion_spots: u8,
    pub relegation_spots: u8,
    pub is_user_league: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FixtureView {
    pub id: u32,
    pub league_id: u32,
    pub league_name: String,
    pub matchday: u16,
    pub date: String,
    pub date_iso: String,
    pub home_club_id: u32,
    pub home_name: String,
    pub home_short: String,
    pub home_primary_color: String,
    pub home_secondary_color: String,
    pub home_badge_shape: BadgeShapeView,
    pub home_badge_pattern: BadgePatternView,
    pub home_badge_motif: BadgeMotifView,
    pub home_home_kit_pattern: KitPatternView,
    pub home_away_primary_color: String,
    pub home_away_secondary_color: String,
    pub home_away_kit_pattern: KitPatternView,
    pub home_badge_established: Option<u16>,
    pub home_badge_text: Option<String>,
    pub away_club_id: u32,
    pub away_name: String,
    pub away_short: String,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_badge_shape: BadgeShapeView,
    pub away_badge_pattern: BadgePatternView,
    pub away_badge_motif: BadgeMotifView,
    pub away_home_kit_pattern: KitPatternView,
    pub away_away_primary_color: String,
    pub away_away_secondary_color: String,
    pub away_away_kit_pattern: KitPatternView,
    pub away_badge_established: Option<u16>,
    pub away_badge_text: Option<String>,
    pub home_goals: Option<u8>,
    pub away_goals: Option<u8>,
    /// Current league position of both clubs, across all competitions.
    pub home_league_position: Option<u16>,
    pub away_league_position: Option<u16>,
    pub played: bool,
    pub is_user_fixture: bool,
    /// `league`, `domestic_cup`, or `continental_cup`.
    pub competition: String,
    pub competition_name: String,
    pub is_cup: bool,
    pub cup_id: Option<u32>,
    pub stage: Option<String>,
    pub stage_label: Option<String>,
    pub home_penalties: Option<u8>,
    pub away_penalties: Option<u8>,
    /// `derby` or `rivalry` when the two clubs are seeded rivals.
    #[serde(default)]
    pub rivalry_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchSideView {
    pub club_id: u32,
    pub club_name: String,
    pub club_short: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub home_kit_pattern: KitPatternView,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_kit_pattern: KitPatternView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
    pub position: Option<u16>,
    pub form: Vec<String>,
    pub top_scorer: Option<TopScorerView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TopScorerView {
    pub player_id: u32,
    pub player_name: String,
    pub goals: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchTeamStatsView {
    pub shots: u16,
    pub shots_on_target: u16,
    pub fouls: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchStatsView {
    pub possession_home: f32,
    pub possession_away: f32,
    pub home: MatchTeamStatsView,
    pub away: MatchTeamStatsView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchReportEventView {
    pub minute: u8,
    /// `home` or `away`; absent for match-wide events.
    pub side: Option<String>,
    /// `goal`, `yellow_card`, `red_card`, `substitution`, or `injury`.
    pub kind: String,
    pub player_id: Option<u32>,
    pub player_name: Option<String>,
    /// Assist for a goal, or the incoming player for a substitution.
    pub partner_id: Option<u32>,
    pub partner_name: Option<String>,
    /// Card reason or injury severity label.
    pub reason: Option<String>,
    pub score_home: Option<u8>,
    pub score_away: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchReportView {
    pub fixture: FixtureView,
    pub league_name: String,
    pub venue: String,
    pub home: MatchSideView,
    pub away: MatchSideView,
    pub recent_meetings: Vec<FixtureView>,
    pub user_fixture: bool,
    /// The user can start an interactive session for this fixture right now.
    pub live_available: bool,
    /// Detailed comparison stats. `None` for saves created before match
    /// details were persisted.
    pub stats: Option<MatchStatsView>,
    /// Chronological goals, cards, substitutions, and injuries.
    pub events: Vec<MatchReportEventView>,
    /// Single-match identity pulse for the home side, when measured.
    pub home_identity_pulse: Option<MatchIdentityPulseView>,
    /// Single-match identity pulse for the away side, when measured.
    pub away_identity_pulse: Option<MatchIdentityPulseView>,
    pub extra_time: bool,
    pub shootout: Option<ShootoutView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShootoutKickView {
    pub side: String,
    pub player_name: String,
    pub scored: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ShootoutView {
    pub home_penalties: u8,
    pub away_penalties: u8,
    pub winner: String,
    pub sudden_death: bool,
    pub kicks: Vec<ShootoutKickView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CupRoundView {
    pub stage: String,
    pub label: String,
    pub date_iso: String,
    pub drawn: bool,
    pub completed: bool,
    pub fixtures: Vec<FixtureView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DomesticCupView {
    pub id: u32,
    pub nation_id: u32,
    pub nation_name: String,
    pub name: String,
    pub winner_club_id: Option<u32>,
    pub winner_name: Option<String>,
    pub runner_up_club_id: Option<u32>,
    pub runner_up_name: Option<String>,
    pub rounds: Vec<CupRoundView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GroupStandingView {
    pub club_id: u32,
    pub club_name: String,
    pub club_short: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub goal_difference: i16,
    pub points: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ContinentalGroupView {
    pub name: String,
    pub club_ids: Vec<u32>,
    pub standings: Vec<GroupStandingView>,
    pub fixtures: Vec<FixtureView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ContinentalCupView {
    pub id: u32,
    pub name: String,
    pub winner_club_id: Option<u32>,
    pub winner_name: Option<String>,
    pub runner_up_club_id: Option<u32>,
    pub runner_up_name: Option<String>,
    pub groups: Vec<ContinentalGroupView>,
    pub knockout: Vec<CupRoundView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CupsView {
    pub season_label: String,
    pub domestic: Vec<DomesticCupView>,
    pub continental: Option<ContinentalCupView>,
    pub nation_coefficients: Vec<crate::dynamism_dto::NationCoefficientRowView>,
    pub active_economic_weather: Option<crate::dynamism_dto::EconomicWeatherView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubScorerRecordView {
    pub player_id: Option<u32>,
    pub player_name: String,
    pub goals: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubAppearanceRecordView {
    pub player_id: Option<u32>,
    pub player_name: String,
    pub apps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubSeasonGoalRecordView {
    pub player_id: Option<u32>,
    pub player_name: String,
    pub goals: u32,
    pub season: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubTransferRecordView {
    pub player_id: Option<u32>,
    pub player_name: String,
    pub fee: i64,
    pub season: String,
    pub counterparty_club_id: Option<u32>,
    pub counterparty_club_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubMatchRecordView {
    pub scoreline: String,
    pub goals_for: u8,
    pub goals_against: u8,
    pub opponent_club_id: u32,
    pub opponent_name: String,
    pub competition: String,
    pub date: String,
    pub date_iso: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubLeagueFinishView {
    pub tier: u8,
    pub position: u16,
    pub season: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubTrophyCountView {
    pub league_titles: u32,
    pub domestic_cups: u32,
    pub continental_cups: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubRecordsView {
    pub top_scorer: Option<ClubScorerRecordView>,
    pub appearance_leader: Option<ClubAppearanceRecordView>,
    pub most_goals_in_season: Option<ClubSeasonGoalRecordView>,
    pub record_transfer_paid: Option<ClubTransferRecordView>,
    pub record_transfer_received: Option<ClubTransferRecordView>,
    pub biggest_win: Option<ClubMatchRecordView>,
    pub heaviest_defeat: Option<ClubMatchRecordView>,
    pub highest_league_finish: Option<ClubLeagueFinishView>,
    pub trophies: ClubTrophyCountView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubRivalView {
    pub club_id: u32,
    pub name: String,
    pub short_name: String,
    /// `derby` or `rivalry`.
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubView {
    pub id: u32,
    pub name: String,
    pub short_name: String,
    pub nation: String,
    pub league_id: u32,
    pub league_name: String,
    pub league_tier: u8,
    pub league_position: Option<u16>,
    pub reputation: u8,
    pub balance: i64,
    pub wage_budget: u32,
    pub weekly_wage_spend: u32,
    pub squad_value: i64,
    pub average_age: f64,
    pub stadium_name: String,
    pub stadium_capacity: u32,
    pub fanbase_size: u32,
    pub fan_loyalty: u8,
    pub average_attendance: f64,
    pub capacity_fill_percent: f64,
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub home_kit_pattern: KitPatternView,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_kit_pattern: KitPatternView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
    pub is_user_club: bool,
    pub identity: ClubIdentitySummaryView,
    pub charter: Option<crate::dynamism_dto::ClubCharterView>,
    pub chapter_readout: Option<String>,
    pub manager: Option<crate::living_dto::ManagerBriefView>,
    pub records: ClubRecordsView,
    pub rivals: Vec<ClubRivalView>,
    pub players: Vec<PlayerSummaryView>,
}

fn starter_set(game: &Game) -> HashSet<u32> {
    game.user_starting_xi().into_iter().collect()
}

fn club_name(game: &Game, club_id: Option<u32>) -> String {
    club_id
        .and_then(|id| game.world.club(id))
        .map_or_else(|| "Free agent".to_string(), |club| club.name.clone())
}

fn club_short(game: &Game, club_id: Option<u32>) -> String {
    club_id
        .and_then(|id| game.world.club(id))
        .map_or_else(|| "FA".to_string(), |club| club.short_name.clone())
}

fn nation_name(game: &Game, nation_id: u32) -> String {
    game.world
        .nation(nation_id)
        .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone())
}

fn position_group(position: Position) -> &'static str {
    match position.group() {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    }
}

const FAMILIARITY_POSITIONS: [Position; 10] = [
    Position::Goalkeeper,
    Position::CentreBack,
    Position::LeftBack,
    Position::RightBack,
    Position::DefensiveMidfielder,
    Position::CentreMidfielder,
    Position::AttackingMidfielder,
    Position::LeftWing,
    Position::RightWing,
    Position::Striker,
];

fn familiarity_profile(player: &Player) -> Vec<PositionFamiliarityView> {
    FAMILIARITY_POSITIONS
        .into_iter()
        .map(|slot| {
            let familiarity = positional_familiarity(player, slot);
            PositionFamiliarityView {
                slot: slot.code().to_string(),
                tier: familiarity.tier.code().to_string(),
                tier_label: familiarity.tier.label().to_string(),
                multiplier: familiarity.multiplier,
            }
        })
        .collect()
}

fn position_code_list(positions: &[Position]) -> Vec<String> {
    positions
        .iter()
        .map(|position| position.code().to_string())
        .collect()
}

fn retraining_view(game: &Game, player: &Player) -> PlayerRetrainingView {
    let target = player.retraining_position;
    let is_managed = player.club_id == Some(game.user_club_id);
    let facilities = game.club_facilities(game.user_club_id);
    let coach = game.staff_rating(game.user_club_id, StaffRole::FirstTeamCoach);
    let options = if is_managed {
        FAMILIARITY_POSITIONS
            .into_iter()
            .filter(|target| {
                *target != player.position
                    && !player.secondary_positions.contains(target)
                    && ((player.position == Position::Goalkeeper)
                        == (*target == Position::Goalkeeper))
            })
            .map(|position| {
                let familiarity = positional_familiarity(player, position);
                PlayerRetrainingOptionView {
                    position: position.code().to_string(),
                    position_label: position.label().to_string(),
                    tier: familiarity.tier.code().to_string(),
                    tier_label: familiarity.tier.label().to_string(),
                    multiplier: familiarity.multiplier,
                    estimated_weeks: retraining_estimated_weeks(
                        player,
                        position,
                        facilities.training_level,
                        coach,
                    ),
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    PlayerRetrainingView {
        target_position: target.map(|position| position.code().to_string()),
        target_position_label: target.map(|position| position.label().to_string()),
        progress: player.retraining_progress,
        estimated_weeks_remaining: target.map(|target| {
            retraining_estimated_weeks(player, target, facilities.training_level, coach)
        }),
        options,
    }
}

pub(crate) fn summary(
    game: &Game,
    player: &Player,
    starters: &HashSet<u32>,
    fit_baseline: &IdentityFitBaseline,
) -> PlayerSummaryView {
    let model = TransferInterestModel::for_game(game, game.user_club_id);
    summary_with_model(game, player, starters, fit_baseline, model.as_ref())
}

fn summary_with_model(
    game: &Game,
    player: &Player,
    starters: &HashSet<u32>,
    fit_baseline: &IdentityFitBaseline,
    interest_model: Option<&TransferInterestModel>,
) -> PlayerSummaryView {
    let stats = game.player_stats.get(&player.id);
    let youth = game.academy_stats.get(&player.id);
    let injury = game.injuries.get(&player.id);
    let knowledge = game.player_knowledge_for(player);
    let scouted = knowledge.fully_scouted;
    let scout_status = scout_status_for_player(game, player).code().to_string();
    let scouting_days_remaining = knowledge.days_remaining;
    let ability_low = knowledge.ability_low;
    let ability_high = knowledge.ability_high;
    let attributes_low = AttributeView::from(knowledge.attributes_low);
    let attributes_high = AttributeView::from(knowledge.attributes_high);
    let league = player
        .club_id
        .and_then(|club_id| game.world.club(club_id))
        .and_then(|club| game.world.league(club.league_id));
    let interest = interest_model
        .map(|model| model.evaluate(&game.world, player))
        .unwrap_or_else(|| {
            TransferInterestAssessment::new(TransferInterest::Uninterested, "Unknown buying club")
        });
    let loan_info = game.active_loan(player.id).map(|loan| PlayerLoanView {
        parent_club_id: loan.parent_club_id,
        parent_club_name: club_name(game, Some(loan.parent_club_id)),
        borrowing_club_id: loan.borrowing_club_id,
        borrowing_club_name: club_name(game, Some(loan.borrowing_club_id)),
        wage_share_pct: loan.wage_share_pct,
        optional_buy_fee: loan.optional_buy_fee,
        end_date: loan.end_date.to_iso(),
        can_recall: loan.can_recall,
    });
    let pending_transfer =
        game.pending_transfer_for(player.id)
            .map(|transfer| PlayerPendingTransferView {
                from_club_id: transfer.from_club_id,
                from_club_name: club_name(game, Some(transfer.from_club_id)),
                to_club_id: transfer.to_club_id,
                to_club_name: club_name(game, Some(transfer.to_club_id)),
                effective_date: transfer.effective_date.to_iso(),
            });
    PlayerSummaryView {
        id: player.id,
        name: player.name.clone(),
        club_id: player.club_id,
        club_name: club_name(game, player.club_id),
        club_short: club_short(game, player.club_id),
        nation: nation_name(game, player.nation_id),
        nation_id: player.nation_id,
        position: player.position.code().to_string(),
        natural_position: player.position.code().to_string(),
        position_label: player.position.label().to_string(),
        position_group: position_group(player.position).to_string(),
        secondary_positions: position_code_list(&player.secondary_positions),
        familiarity_profile: Vec::new(),
        retraining_position: player
            .retraining_position
            .map(|position| position.code().to_string()),
        retraining_progress: player.retraining_progress,
        age: player.age,
        squad_number: player.squad_number,
        morale: player.morale,
        form: player.form,
        fitness: player.fitness,
        current_ability: if scouted {
            player.hidden.current_ability
        } else {
            (ability_low / 2).saturating_add(ability_high / 2)
        },
        potential: player.hidden.potential,
        star_rating: star_rating_for_player(game, player),
        scouted,
        scout_status,
        scouting_days_remaining,
        league_id: league.map(|league| league.id),
        league_name: league.map_or_else(|| "Free agent".to_string(), |league| league.name.clone()),
        ability_low,
        ability_high,
        attributes_low,
        attributes_high,
        transfer_listed: game.is_transfer_listed(player.id),
        reject_all_offers: player.reject_all_offers,
        value: sim_core::player_value(player),
        wage: player.wage,
        contract_expires: player.contract_expires.to_iso(),
        apps: stats.map_or(0, |line| line.apps),
        starts: stats.map_or(0, |line| line.starts),
        goals: stats.map_or(0, |line| line.goals),
        assists: stats.map_or(0, |line| line.assists),
        minutes: stats.map_or(0, |line| line.minutes),
        average_rating: stats.map_or(0.0, |line| line.average_rating()),
        injured: injury.is_some(),
        injury_days: injury.map(|injury| injury.days_remaining),
        starter: starters.contains(&player.id),
        attributes: AttributeView::from(player.attributes),
        attribute_change_total: player
            .attributes
            .deltas_from(
                game.season_attribute_baselines
                    .get(&player.id)
                    .unwrap_or(&player.attributes),
            )
            .total(),
        squad_tier: player.squad_tier.code().to_string(),
        youth_apps: youth.map_or(0, |line| line.apps),
        youth_starts: youth.map_or(0, |line| line.starts),
        youth_goals: youth.map_or(0, |line| line.goals),
        youth_assists: youth.map_or(0, |line| line.assists),
        youth_average_rating: youth.map_or(0.0, |line| line.average_rating()),
        youth_clean_sheets: youth.map_or(0, |line| line.clean_sheets),
        identity_fit: identity_dto::identity_fit_view_with_baseline(game, player, fit_baseline),
        interest_tier: interest.tier.into(),
        interest_reason: interest.reason,
        contract_expiry: contract_expiry_status(player, game.date).into(),
        traits: player
            .traits
            .iter()
            .map(|trait_kind| PlayerTraitView::from(*trait_kind))
            .collect(),
        is_captain: player
            .club_id
            .and_then(|club_id| game.world.club(club_id))
            .is_some_and(|club| club.captain_id == Some(player.id)),
        is_vice_captain: player
            .club_id
            .and_then(|club_id| game.world.club(club_id))
            .is_some_and(|club| club.vice_captain_id == Some(player.id)),
        release_clause: player.release_clause,
        sell_on_percentage: player
            .sell_on_clause
            .as_ref()
            .map(|clause| clause.percentage),
        sell_on_beneficiary_club_name: player
            .sell_on_clause
            .as_ref()
            .map(|clause| club_name(game, Some(clause.beneficiary_club_id))),
        loan_info,
        pending_transfer,
        pre_contract_eligible: game.is_pre_contract_eligible(player.id),
        on_loan_list: game.loan_list.contains(&player.id),
    }
}

pub fn squad_view(game: &Game) -> SquadView {
    let starters = starter_set(game);
    let fit_baseline = game.identity_fit_baseline();
    let mut players: Vec<PlayerSummaryView> = game
        .world
        .senior_players_of_club(game.user_club_id)
        .map(|player| summary(game, player, &starters, &fit_baseline))
        .collect();
    for view in &mut players {
        if let Some(player) = game.world.player(view.id) {
            view.familiarity_profile = familiarity_profile(player);
        }
    }
    players.sort_by(|first, second| {
        first
            .squad_number
            .unwrap_or(255)
            .cmp(&second.squad_number.unwrap_or(255))
            .then_with(|| first.name.cmp(&second.name))
    });
    let club = game.user_club();
    let league = game.user_league();
    let total_age: u32 = players.iter().map(|player| u32::from(player.age)).sum();
    let squad_value = players.iter().map(|player| player.value).sum();
    let weekly_wage_spend = players.iter().map(|player| player.wage).sum();
    let tactics = game.user_tactics;
    SquadView {
        club_id: club.id,
        club_name: club.name.clone(),
        club_short: club.short_name.clone(),
        league_id: league.id,
        league_name: league.name.clone(),
        league_position: game.user_position(),
        balance: club.balance,
        wage_budget: club.wage_budget,
        weekly_wage_spend,
        squad_value,
        average_age: if players.is_empty() {
            0.0
        } else {
            f64::from(total_age) / players.len() as f64
        },
        formation: tactics.formation.code().to_string(),
        mentality: mentality_code(tactics.mentality).to_string(),
        passing: passing_code(tactics.passing).to_string(),
        pressing: pressing_code(tactics.pressing).to_string(),
        marking: marking_code(tactics.marking).to_string(),
        starters: starters.into_iter().collect(),
        captain_id: club.captain_id,
        vice_captain_id: club.vice_captain_id,
        assistant_rating: game
            .world
            .staff_rating(game.user_club_id, StaffRole::AssistantManager),
        players,
    }
}

fn round_half_star(stars: f32) -> f32 {
    (stars.clamp(1.0, 5.0) * 2.0).round() / 2.0
}

fn squad_relative_star_rating(ability: u8, peers: &[u8]) -> f32 {
    let Some(minimum) = peers.iter().copied().min() else {
        return 2.5;
    };
    let maximum = peers.iter().copied().max().unwrap_or(minimum);
    if maximum <= minimum {
        return 3.0;
    }
    let percentile =
        f32::from(ability.saturating_sub(minimum)) / f32::from(maximum.saturating_sub(minimum));
    round_half_star(1.0 + percentile.clamp(0.0, 1.0) * 4.0)
}

pub(crate) fn star_rating_for_player(game: &Game, player: &Player) -> f32 {
    if let Some(club_id) = player.club_id {
        let peers: Vec<u8> = game
            .world
            .senior_players_of_club(club_id)
            .map(|peer| peer.hidden.current_ability)
            .collect();
        return squad_relative_star_rating(player.hidden.current_ability, &peers);
    }
    let normalized = (f32::from(player.hidden.current_ability) - 70.0) / 110.0;
    round_half_star(1.0 + normalized.clamp(0.0, 1.0) * 4.0)
}

pub fn player_profile(game: &Game, player_id: u32) -> Result<PlayerProfileView, String> {
    let player = game
        .world
        .player(player_id)
        .ok_or_else(|| format!("player {player_id} does not exist"))?;
    let starters = starter_set(game);
    let fit_baseline = game.identity_fit_baseline();
    let injury = game.injuries.get(&player_id);
    let club = player.club_id.and_then(|club_id| {
        let club = game.world.club(club_id)?;
        let league = game.world.league(club.league_id)?;
        let visual = ClubVisualView::from(club);
        Some(ClubRefView {
            id: club.id,
            name: club.name.clone(),
            short_name: club.short_name.clone(),
            league_id: league.id,
            league_name: league.name.clone(),
            position: game
                .league_table(league.id)
                .and_then(|table| table.position_of(club.id)),
            primary_color: visual.primary_color,
            secondary_color: visual.secondary_color,
            badge_shape: visual.badge_shape,
            badge_pattern: visual.badge_pattern,
            badge_motif: visual.badge_motif,
            home_kit_pattern: visual.home_kit_pattern,
            away_primary_color: visual.away_primary_color,
            away_secondary_color: visual.away_secondary_color,
            away_kit_pattern: visual.away_kit_pattern,
            badge_established: visual.badge_established,
            badge_text: visual.badge_text,
        })
    });
    let mut history: Vec<PlayerCareerSeasonView> = game
        .player_career_history_for(player_id)
        .into_iter()
        .map(|row| PlayerCareerSeasonView {
            is_current: row.season_start_year == game.season_start_year,
            season: row.season,
            season_start_year: row.season_start_year,
            club_id: row.club_id,
            club_name: row.club_name,
            league_id: row.league_id,
            league_name: row.league_name,
            apps: row.apps,
            starts: row.starts,
            minutes: row.minutes,
            goals: row.goals,
            assists: row.assists,
            clean_sheets: row.clean_sheets,
            avg_rating: row.avg_rating,
            transfer_fee: row.transfer_fee,
        })
        .collect();
    history.sort_by(|first, second| second.season_start_year.cmp(&first.season_start_year));
    let honors: Vec<PlayerCareerHonorView> = game
        .player_honors_for(player_id)
        .iter()
        .map(|honor| PlayerCareerHonorView {
            season: honor.season.clone(),
            season_start_year: honor.season_start_year,
            kind: honor.kind.clone(),
            label: honor.label.clone(),
            club_name: honor.club_name.clone(),
        })
        .collect();
    let attribute_deltas = AttributeDeltaView::from(game.attribute_deltas_for_player(player_id));
    let development_note = game.development_note_for_player(player);
    let monthly_award_count = game.monthly_award_count_for_player(player_id);
    let latest_monthly_award = game
        .latest_monthly_award_for_player(player_id)
        .map(|awards| format!("Player of the Month · {}", awards.month_label));
    let mut player_summary = summary(game, player, &starters, &fit_baseline);
    player_summary.familiarity_profile = familiarity_profile(player);
    let iconic_number = game
        .iconic_number_for_player(player_id)
        .filter(|(club_id, _)| player.club_id == Some(*club_id))
        .map(|(_, record)| PlayerIconicNumberView {
            number: record.number,
            legend_name: record.legend_name.clone(),
            retired_season: record.retired_season,
            label: format!("#{} · Inherited from {}", record.number, record.legend_name),
        });
    Ok(PlayerProfileView {
        player: player_summary,
        iconic_number,
        archetype: player.archetype.code().to_string(),
        consistency: player.hidden.consistency,
        injury_proneness: player.hidden.injury_proneness,
        club,
        injury: injury.map(|injury| InjuryView {
            severity: match injury.severity {
                sim_core::InjurySeverity::Knock => "knock",
                sim_core::InjurySeverity::Minor => "minor",
                sim_core::InjurySeverity::Serious => "serious",
            }
            .to_string(),
            label: injury.severity.label().to_string(),
            days_remaining: injury.days_remaining,
        }),
        contract: ContractView {
            wage: player.wage,
            expires: player.contract_expires.to_string(),
            expires_iso: player.contract_expires.to_iso(),
            squad_number: player.squad_number,
            release_clause: player.release_clause,
            sell_on_percentage: player
                .sell_on_clause
                .as_ref()
                .map(|clause| clause.percentage),
            sell_on_beneficiary_club_name: player
                .sell_on_clause
                .as_ref()
                .map(|clause| club_name(game, Some(clause.beneficiary_club_id))),
        },
        identity_fit: identity_dto::identity_fit_view_with_baseline(game, player, &fit_baseline),
        history,
        honors,
        attribute_deltas,
        development_note,
        monthly_award_count,
        latest_monthly_award,
        retraining: retraining_view(game, player),
    })
}

pub fn all_players(game: &Game) -> Vec<PlayerSummaryView> {
    let starters = starter_set(game);
    let fit_baseline = game.identity_fit_baseline();
    let interest_model = TransferInterestModel::for_game(game, game.user_club_id);
    let mut players: Vec<PlayerSummaryView> = game
        .world
        .players
        .iter()
        .map(|player| {
            summary_with_model(
                game,
                player,
                &starters,
                &fit_baseline,
                interest_model.as_ref(),
            )
        })
        .collect();
    players.sort_by(|first, second| {
        second
            .current_ability
            .cmp(&first.current_ability)
            .then_with(|| first.name.cmp(&second.name))
            .then_with(|| first.id.cmp(&second.id))
    });
    players
}

/// Server-side Player Search filtering over the same row DTO the UI renders.
pub fn search_players(game: &Game, filter: &PlayerSearchFilter) -> Vec<PlayerSummaryView> {
    let core_filter = filter.to_core();
    let matching: HashSet<u32> = game.search_players(&core_filter).into_iter().collect();
    all_players(game)
        .into_iter()
        .filter(|row| matching.contains(&row.id))
        .collect()
}

pub fn tactics_view(game: &Game) -> TacticsView {
    let tactics = game.user_tactics;
    let starters = game.user_starting_xi();
    let slots = tactics
        .formation
        .slots()
        .iter()
        .enumerate()
        .map(|(index, slot)| {
            let player_id = starters.get(index).copied();
            let player = player_id.and_then(|player_id| game.world.player(player_id));
            let familiarity = player.map(|player| positional_familiarity(player, slot.position));
            TacticsSlotView {
                index: index as u16,
                position: slot.position.code().to_string(),
                position_label: slot.position.label().to_string(),
                line: formation_line_code(slot.line).to_string(),
                lane: slot.lane,
                player_id,
                player_position: player.map(|player| player.position.code().to_string()),
                secondary_positions: player
                    .map(|player| position_code_list(&player.secondary_positions))
                    .unwrap_or_default(),
                familiarity_tier: familiarity.map(|value| value.tier.code().to_string()),
                familiarity_tier_label: familiarity.map(|value| value.tier.label().to_string()),
                familiarity_multiplier: familiarity.map(|value| value.multiplier),
            }
        })
        .collect();
    let bench = game.user_bench_order();
    let identity = game.club_identity(game.user_club_id);
    let tactical_fit_score = sim_core::tactical_fit_score(&identity, tactics);
    let tactical_fit_label = if tactical_fit_score >= 75 {
        format!("Aligned with {}", identity.preset.label())
    } else if tactical_fit_score >= 58 {
        format!("Partly aligned with {}", identity.preset.label())
    } else {
        format!("Clashes with {}", identity.preset.label())
    };
    let club = game.user_club();
    let evaluated = sim_core::evaluate_lineup_synergies(
        tactics.formation,
        &starters,
        |player_id| game.world.player(player_id).map(|player| player.attributes),
        &game.pair_starts,
    );
    let name_for = |player_id: u32| {
        game.world
            .player(player_id)
            .map_or_else(|| "Player".to_string(), |player| player.name.clone())
    };
    let synergies = evaluated
        .iter()
        .map(|synergy| LineupSynergyView {
            kind: synergy.kind.code().to_string(),
            name: synergy.name().to_string(),
            effect: synergy.effect_sentence(),
            tier: synergy.tier.code().to_string(),
            tier_label: synergy.tier.label().to_string(),
            bonus_percent: synergy.tier.bonus_percent(),
            starts_together: synergy.starts_together,
            slot_a: u16::from(synergy.slot_a),
            slot_b: u16::from(synergy.slot_b),
            player_a: synergy.player_a,
            player_b: synergy.player_b,
            player_a_name: name_for(synergy.player_a),
            player_b_name: name_for(synergy.player_b),
        })
        .collect();
    let near_synergies = evaluated
        .iter()
        .filter_map(|synergy| {
            let starts_remaining = synergy.starts_remaining()?;
            Some(NearSynergyView {
                kind: synergy.kind.code().to_string(),
                name: synergy.name().to_string(),
                effect: synergy.effect_sentence(),
                tier: synergy.tier.code().to_string(),
                tier_label: synergy.tier.label().to_string(),
                bonus_percent: synergy.tier.bonus_percent(),
                starts_together: synergy.starts_together,
                starts_remaining,
                slot_a: u16::from(synergy.slot_a),
                slot_b: u16::from(synergy.slot_b),
                player_a: synergy.player_a,
                player_b: synergy.player_b,
                player_a_name: name_for(synergy.player_a),
                player_b_name: name_for(synergy.player_b),
            })
        })
        .collect();
    TacticsView {
        formation: tactics.formation.code().to_string(),
        mentality: mentality_code(tactics.mentality).to_string(),
        passing: passing_code(tactics.passing).to_string(),
        pressing: pressing_code(tactics.pressing).to_string(),
        marking: marking_code(tactics.marking).to_string(),
        starters,
        slots,
        bench,
        identity_preset_label: identity.preset.label().to_string(),
        tactical_fit_score,
        tactical_fit_label,
        captain_id: club.captain_id,
        vice_captain_id: club.vice_captain_id,
        synergies,
        near_synergies,
    }
}

pub fn parse_tactics(request: &TacticsRequest) -> Result<Tactics, String> {
    let formation = match request.formation.as_str() {
        "4-4-2" => Formation::FourFourTwo,
        "4-3-3" => Formation::FourThreeThree,
        "3-5-2" => Formation::ThreeFiveTwo,
        "4-2-3-1" => Formation::FourTwoThreeOne,
        other => return Err(format!("unsupported formation {other}")),
    };
    let mentality = match request.mentality.as_str() {
        "defensive" => Mentality::Defensive,
        "balanced" => Mentality::Balanced,
        "attacking" => Mentality::Attacking,
        "overload" => Mentality::Overload,
        other => return Err(format!("unsupported mentality {other}")),
    };
    let passing = match request.passing.as_str() {
        "short" => PassingStyle::Short,
        "mixed" => PassingStyle::Mixed,
        "direct" => PassingStyle::Direct,
        other => return Err(format!("unsupported passing style {other}")),
    };
    let pressing = match request.pressing.as_str() {
        "low" => Pressing::Low,
        "normal" => Pressing::Normal,
        "high" => Pressing::High,
        other => return Err(format!("unsupported pressing style {other}")),
    };
    let marking = parse_marking_code(&request.marking)?;
    Ok(Tactics::new(formation, mentality, passing, pressing).marking(marking))
}

fn default_marking_code() -> String {
    "mixed".to_string()
}

fn parse_marking_code(value: &str) -> Result<Marking, String> {
    match value {
        "zonal" => Ok(Marking::Zonal),
        "mixed" => Ok(Marking::Mixed),
        "man_marking" | "man-marking" | "manmarking" => Ok(Marking::ManMarking),
        other => Err(format!("unsupported marking style {other}")),
    }
}

fn marking_code(value: Marking) -> &'static str {
    match value {
        Marking::Zonal => "zonal",
        Marking::Mixed => "mixed",
        Marking::ManMarking => "man_marking",
    }
}

fn mentality_code(value: Mentality) -> &'static str {
    match value {
        Mentality::Defensive => "defensive",
        Mentality::Balanced => "balanced",
        Mentality::Attacking => "attacking",
        Mentality::Overload => "overload",
    }
}

fn passing_code(value: PassingStyle) -> &'static str {
    match value {
        PassingStyle::Short => "short",
        PassingStyle::Mixed => "mixed",
        PassingStyle::Direct => "direct",
    }
}

fn pressing_code(value: Pressing) -> &'static str {
    match value {
        Pressing::Low => "low",
        Pressing::Normal => "normal",
        Pressing::High => "high",
    }
}

fn formation_line_code(line: FormationLine) -> &'static str {
    match line {
        FormationLine::Goalkeeper => "gk",
        FormationLine::Defence => "def",
        FormationLine::Midfield => "mid",
        FormationLine::Attack => "att",
    }
}

pub fn leagues(game: &Game) -> Vec<LeagueSummaryView> {
    let user_league_id = game.user_league_id();
    let mut leagues: Vec<LeagueSummaryView> = game
        .world
        .leagues
        .iter()
        .map(|league| LeagueSummaryView {
            id: league.id,
            name: league.name.clone(),
            nation: game
                .world
                .nation(league.nation_id)
                .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone()),
            tier: league.tier,
            reputation: league.reputation,
            promotion_spots: league.promotion_spots,
            relegation_spots: league.relegation_spots,
            is_user_league: league.id == user_league_id,
        })
        .collect();
    leagues.sort_by_key(|league| (league.nation.clone(), league.tier));
    leagues
}

fn visual_or_fallback(club: Option<&Club>, club_id: u32) -> ClubVisualView {
    match club {
        Some(club) => ClubVisualView::from(club),
        None => {
            let colors = sim_core::ClubColors {
                primary: sim_core::Color::rgb(51, 65, 85),
                secondary: sim_core::Color::rgb(15, 23, 42),
            };
            ClubVisualView::from_parts(
                colors.primary,
                colors.secondary,
                sim_core::derive_club_visual_identity(club_id, colors),
            )
        }
    }
}

fn fixture_view(game: &Game, fixture: &Fixture, league: Option<&League>) -> FixtureView {
    let home = game.world.club(fixture.home_club_id);
    let away = game.world.club(fixture.away_club_id);
    let home_visual = visual_or_fallback(home, fixture.home_club_id);
    let away_visual = visual_or_fallback(away, fixture.away_club_id);
    let score: Option<MatchResult> = fixture.result;
    let (competition_name, stage_label) = if fixture.is_cup() {
        let (name, stage) = game.cup_descriptor(fixture);
        (name, Some(stage))
    } else {
        (
            league.map_or_else(|| "League".to_string(), |league| league.name.clone()),
            None,
        )
    };
    let shootout = game
        .match_details
        .get(&fixture.id)
        .and_then(|detail| detail.shootout.as_ref());
    let home_league_position = home.and_then(|club| {
        game.league_table(club.league_id)
            .and_then(|table| table.position_of(club.id))
    });
    let away_league_position = away.and_then(|club| {
        game.league_table(club.league_id)
            .and_then(|table| table.position_of(club.id))
    });
    FixtureView {
        id: fixture.id,
        league_id: fixture.league_id,
        league_name: competition_name.clone(),
        competition: match fixture.competition {
            sim_core::FixtureCompetition::League => "league",
            sim_core::FixtureCompetition::DomesticCup => "domestic_cup",
            sim_core::FixtureCompetition::ContinentalCup => "continental_cup",
        }
        .to_string(),
        competition_name,
        is_cup: fixture.is_cup(),
        cup_id: fixture.cup_id,
        stage: fixture
            .stage
            .map(|stage| format!("{:?}", stage).to_ascii_lowercase()),
        stage_label,
        home_penalties: shootout.map(|result| result.home_penalties),
        away_penalties: shootout.map(|result| result.away_penalties),
        matchday: fixture.matchday,
        date: fixture.date.to_string(),
        date_iso: fixture.date.to_iso(),
        home_club_id: fixture.home_club_id,
        home_name: home.map_or_else(|| "Home".to_string(), |club| club.name.clone()),
        home_short: home.map_or_else(|| "HOM".to_string(), |club| club.short_name.clone()),
        home_primary_color: home_visual.primary_color,
        home_secondary_color: home_visual.secondary_color,
        home_badge_shape: home_visual.badge_shape,
        home_badge_pattern: home_visual.badge_pattern,
        home_badge_motif: home_visual.badge_motif,
        home_home_kit_pattern: home_visual.home_kit_pattern,
        home_away_primary_color: home_visual.away_primary_color,
        home_away_secondary_color: home_visual.away_secondary_color,
        home_away_kit_pattern: home_visual.away_kit_pattern,
        home_badge_established: home_visual.badge_established,
        home_badge_text: home_visual.badge_text,
        away_club_id: fixture.away_club_id,
        away_name: away.map_or_else(|| "Away".to_string(), |club| club.name.clone()),
        away_short: away.map_or_else(|| "AWY".to_string(), |club| club.short_name.clone()),
        away_primary_color: away_visual.primary_color,
        away_secondary_color: away_visual.secondary_color,
        away_badge_shape: away_visual.badge_shape,
        away_badge_pattern: away_visual.badge_pattern,
        away_badge_motif: away_visual.badge_motif,
        away_home_kit_pattern: away_visual.home_kit_pattern,
        away_away_primary_color: away_visual.away_primary_color,
        away_away_secondary_color: away_visual.away_secondary_color,
        away_away_kit_pattern: away_visual.away_kit_pattern,
        away_badge_established: away_visual.badge_established,
        away_badge_text: away_visual.badge_text,
        home_goals: score.map(|result| result.home_goals),
        away_goals: score.map(|result| result.away_goals),
        home_league_position,
        away_league_position,
        played: score.is_some(),
        is_user_fixture: fixture.home_club_id == game.user_club_id
            || fixture.away_club_id == game.user_club_id,
        rivalry_kind: game
            .world
            .rivalry_between(fixture.home_club_id, fixture.away_club_id)
            .map(|rivalry| rivalry.kind.code().to_string()),
    }
}

pub fn fixtures(game: &Game, league_id: u32) -> Result<Vec<FixtureView>, String> {
    let league = game
        .world
        .league(league_id)
        .ok_or_else(|| format!("league {league_id} is not loaded"))?;
    let mut fixtures: Vec<FixtureView> = game
        .world
        .fixtures
        .iter()
        .filter(|fixture| {
            fixture.league_id == league_id && fixture.season_start_year == game.season_start_year
        })
        .map(|fixture| fixture_view(game, fixture, Some(league)))
        .collect();
    fixtures.sort_by(|first, second| {
        first
            .date_iso
            .cmp(&second.date_iso)
            .then_with(|| first.matchday.cmp(&second.matchday))
            .then_with(|| first.id.cmp(&second.id))
    });
    Ok(fixtures)
}

/// Every current-season fixture involving the user's club across all competitions.
pub fn club_fixtures(game: &Game) -> Vec<FixtureView> {
    let mut fixtures: Vec<FixtureView> = game
        .world
        .fixtures
        .iter()
        .filter(|fixture| {
            fixture.season_start_year == game.season_start_year
                && (fixture.home_club_id == game.user_club_id
                    || fixture.away_club_id == game.user_club_id)
        })
        .map(|fixture| fixture_view(game, fixture, game.world.league(fixture.league_id)))
        .collect();
    fixtures.sort_by(|first, second| {
        first
            .date_iso
            .cmp(&second.date_iso)
            .then_with(|| first.matchday.cmp(&second.matchday))
            .then_with(|| first.id.cmp(&second.id))
    });
    fixtures
}

pub(crate) fn form_for(
    game: &Game,
    club_id: u32,
    league_id: u32,
    through: GameDate,
) -> Vec<String> {
    let mut played: Vec<(&GameDate, MatchResult, bool)> = game
        .world
        .fixtures
        .iter()
        .filter(|fixture| {
            fixture.league_id == league_id
                && fixture.date <= through
                && fixture.result.is_some()
                && (fixture.home_club_id == club_id || fixture.away_club_id == club_id)
        })
        .filter_map(|fixture| {
            let result = fixture.result?;
            Some((&fixture.date, result, fixture.home_club_id == club_id))
        })
        .collect();
    played.sort_by(|first, second| first.0.cmp(second.0));
    played
        .iter()
        .rev()
        .take(5)
        .map(|(_, result, home)| {
            let (for_goals, against_goals) = if *home {
                (result.home_goals, result.away_goals)
            } else {
                (result.away_goals, result.home_goals)
            };
            match for_goals.cmp(&against_goals) {
                std::cmp::Ordering::Greater => "W",
                std::cmp::Ordering::Equal => "D",
                std::cmp::Ordering::Less => "L",
            }
            .to_string()
        })
        .collect()
}

fn top_scorer(game: &Game, club_id: u32) -> Option<TopScorerView> {
    game.player_stats
        .values()
        .filter(|line| line.goals > 0 && line.club_id == Some(club_id))
        .max_by(|first, second| {
            first
                .goals
                .cmp(&second.goals)
                .then_with(|| first.player_id.cmp(&second.player_id))
        })
        .and_then(|line| {
            game.world
                .player(line.player_id)
                .map(|player| TopScorerView {
                    player_id: player.id,
                    player_name: player.name.clone(),
                    goals: line.goals,
                })
        })
}

pub fn match_report(game: &Game, fixture_id: u32) -> Result<MatchReportView, String> {
    let fixture = game
        .world
        .fixtures
        .iter()
        .find(|fixture| fixture.id == fixture_id)
        .ok_or_else(|| format!("fixture {fixture_id} does not exist"))?;
    let league = game.world.league(fixture.league_id);
    let competition_name = if fixture.is_cup() {
        game.cup_descriptor(fixture).0
    } else {
        league
            .map_or("League", |league| league.name.as_str())
            .to_string()
    };
    let league_name = competition_name.as_str();
    let venue = game.world.club(fixture.home_club_id).map_or_else(
        || "Home ground".to_string(),
        |club| club.stadium.name.clone(),
    );
    let home_position = game
        .league_table(fixture.league_id)
        .and_then(|table| table.position_of(fixture.home_club_id));
    let away_position = game
        .league_table(fixture.league_id)
        .and_then(|table| table.position_of(fixture.away_club_id));

    let form_through = fixture.date;
    let (home_form, away_form) = if fixture.is_cup() {
        (Vec::new(), Vec::new())
    } else {
        (
            form_for(game, fixture.home_club_id, fixture.league_id, form_through),
            form_for(game, fixture.away_club_id, fixture.league_id, form_through),
        )
    };

    let mut meetings: Vec<FixtureView> = game
        .world
        .fixtures
        .iter()
        .filter(|other| {
            other.id != fixture.id
                && other.competition == fixture.competition
                && other.cup_id == fixture.cup_id
                && other.league_id == fixture.league_id
                && ((other.home_club_id == fixture.home_club_id
                    && other.away_club_id == fixture.away_club_id)
                    || (other.home_club_id == fixture.away_club_id
                        && other.away_club_id == fixture.home_club_id))
                && other.result.is_some()
        })
        .map(|other| fixture_view(game, other, league))
        .collect();
    meetings.sort_by(|first, second| second.date_iso.cmp(&first.date_iso));
    meetings.truncate(5);

    let home_club = game
        .world
        .club(fixture.home_club_id)
        .ok_or_else(|| "home club is missing".to_string())?;
    let away_club = game
        .world
        .club(fixture.away_club_id)
        .ok_or_else(|| "away club is missing".to_string())?;

    let detail = game.match_details.get(&fixture_id);
    let stats = detail.map(|detail| {
        let possession_home = f32::from(detail.possession_home_tenths) / 10.0;
        let possession_away = (1000u16.saturating_sub(detail.possession_home_tenths)) as f32 / 10.0;
        MatchStatsView {
            possession_home,
            possession_away,
            home: MatchTeamStatsView {
                shots: detail.home.shots,
                shots_on_target: detail.home.shots_on_target,
                fouls: detail.home.fouls,
                yellow_cards: detail.home.yellow_cards,
                red_cards: detail.home.red_cards,
            },
            away: MatchTeamStatsView {
                shots: detail.away.shots,
                shots_on_target: detail.away.shots_on_target,
                fouls: detail.away.fouls,
                yellow_cards: detail.away.yellow_cards,
                red_cards: detail.away.red_cards,
            },
        }
    });
    let events = detail
        .map(|detail| {
            detail
                .events
                .iter()
                .map(|event| MatchReportEventView {
                    minute: event.minute,
                    side: event.side.map(|side| match side {
                        sim_core::TeamSide::Home => "home".to_string(),
                        sim_core::TeamSide::Away => "away".to_string(),
                    }),
                    kind: event.kind.clone(),
                    player_id: event.player_id,
                    player_name: Some(event.player_name.clone()),
                    partner_id: event.partner_id,
                    partner_name: event.partner_name.clone(),
                    reason: event.reason.clone(),
                    score_home: event.score_home,
                    score_away: event.score_away,
                })
                .collect()
        })
        .unwrap_or_default();

    let identity_pulses = game.match_identity_pulses.get(&fixture_id);
    let home_identity_pulse = identity_pulses.map(|pair| identity_dto::pulse_view(&pair.home));
    let away_identity_pulse = identity_pulses.map(|pair| identity_dto::pulse_view(&pair.away));
    Ok(MatchReportView {
        fixture: fixture_view(game, fixture, league),
        venue,
        home: {
            let visual = ClubVisualView::from(home_club);
            MatchSideView {
                club_id: home_club.id,
                club_name: home_club.name.clone(),
                club_short: home_club.short_name.clone(),
                primary_color: visual.primary_color,
                secondary_color: visual.secondary_color,
                badge_shape: visual.badge_shape,
                badge_pattern: visual.badge_pattern,
                badge_motif: visual.badge_motif,
                home_kit_pattern: visual.home_kit_pattern,
                away_primary_color: visual.away_primary_color,
                away_secondary_color: visual.away_secondary_color,
                away_kit_pattern: visual.away_kit_pattern,
                badge_established: visual.badge_established,
                badge_text: visual.badge_text,
                position: home_position,
                form: home_form,
                top_scorer: top_scorer(game, home_club.id),
            }
        },
        away: {
            let visual = ClubVisualView::from(away_club);
            MatchSideView {
                club_id: away_club.id,
                club_name: away_club.name.clone(),
                club_short: away_club.short_name.clone(),
                primary_color: visual.primary_color,
                secondary_color: visual.secondary_color,
                badge_shape: visual.badge_shape,
                badge_pattern: visual.badge_pattern,
                badge_motif: visual.badge_motif,
                home_kit_pattern: visual.home_kit_pattern,
                away_primary_color: visual.away_primary_color,
                away_secondary_color: visual.away_secondary_color,
                away_kit_pattern: visual.away_kit_pattern,
                badge_established: visual.badge_established,
                badge_text: visual.badge_text,
                position: away_position,
                form: away_form,
                top_scorer: top_scorer(game, away_club.id),
            }
        },
        recent_meetings: meetings,
        user_fixture: fixture.home_club_id == game.user_club_id
            || fixture.away_club_id == game.user_club_id,
        live_available: game.live_match_available(fixture.id),
        league_name: league_name.to_string(),
        stats,
        events,
        home_identity_pulse,
        away_identity_pulse,
        extra_time: detail.is_some_and(|detail| detail.extra_time),
        shootout: detail
            .and_then(|detail| detail.shootout.as_ref())
            .map(|shootout| ShootoutView {
                home_penalties: shootout.home_penalties,
                away_penalties: shootout.away_penalties,
                winner: match shootout.winner {
                    sim_core::TeamSide::Home => "home",
                    sim_core::TeamSide::Away => "away",
                }
                .to_string(),
                sudden_death: shootout.sudden_death,
                kicks: shootout
                    .kicks
                    .iter()
                    .map(|kick| ShootoutKickView {
                        side: match kick.side {
                            sim_core::TeamSide::Home => "home",
                            sim_core::TeamSide::Away => "away",
                        }
                        .to_string(),
                        player_name: game
                            .world
                            .player(kick.taker)
                            .map_or_else(|| "Player".to_string(), |player| player.name.clone()),
                        scored: kick.scored,
                    })
                    .collect(),
            }),
    })
}

fn existing_player_id(game: &Game, player_id: u32) -> Option<u32> {
    game.world.player(player_id).map(|player| player.id)
}

fn club_records_view(game: &Game, records: &sim_core::ClubRecords) -> ClubRecordsView {
    ClubRecordsView {
        top_scorer: records
            .top_scorer
            .as_ref()
            .map(|record| ClubScorerRecordView {
                player_id: existing_player_id(game, record.player_id),
                player_name: record.player_name.clone(),
                goals: record.goals,
            }),
        appearance_leader: records.appearance_leader.as_ref().map(|record| {
            ClubAppearanceRecordView {
                player_id: existing_player_id(game, record.player_id),
                player_name: record.player_name.clone(),
                apps: record.apps,
            }
        }),
        most_goals_in_season: records.most_goals_in_season.as_ref().map(|record| {
            ClubSeasonGoalRecordView {
                player_id: existing_player_id(game, record.player_id),
                player_name: record.player_name.clone(),
                goals: record.goals,
                season: record.season.clone(),
            }
        }),
        record_transfer_paid: records.record_transfer_paid.as_ref().map(|record| {
            ClubTransferRecordView {
                player_id: record
                    .player_id
                    .and_then(|player_id| existing_player_id(game, player_id)),
                player_name: record.player_name.clone(),
                fee: record.fee,
                season: record.season.clone(),
                counterparty_club_id: record.counterparty_club_id,
                counterparty_club_name: record.counterparty_club_name.clone(),
            }
        }),
        record_transfer_received: records.record_transfer_received.as_ref().map(|record| {
            ClubTransferRecordView {
                player_id: record
                    .player_id
                    .and_then(|player_id| existing_player_id(game, player_id)),
                player_name: record.player_name.clone(),
                fee: record.fee,
                season: record.season.clone(),
                counterparty_club_id: record.counterparty_club_id,
                counterparty_club_name: record.counterparty_club_name.clone(),
            }
        }),
        biggest_win: records
            .biggest_win
            .as_ref()
            .map(|record| club_match_record_view(record)),
        heaviest_defeat: records
            .heaviest_defeat
            .as_ref()
            .map(|record| club_match_record_view(record)),
        highest_league_finish: records.highest_league_finish.as_ref().map(|record| {
            ClubLeagueFinishView {
                tier: record.tier,
                position: record.position,
                season: record.season.clone(),
            }
        }),
        trophies: ClubTrophyCountView {
            league_titles: records.trophies.league_titles,
            domestic_cups: records.trophies.domestic_cups,
            continental_cups: records.trophies.continental_cups,
        },
    }
}

fn club_match_record_view(record: &sim_core::ClubMatchRecord) -> ClubMatchRecordView {
    ClubMatchRecordView {
        scoreline: record.scoreline.clone(),
        goals_for: record.goals_for,
        goals_against: record.goals_against,
        opponent_club_id: record.opponent_club_id,
        opponent_name: record.opponent_name.clone(),
        competition: record.competition.clone(),
        date: record.date.to_string(),
        date_iso: record.date.to_iso(),
    }
}

pub fn club_view(game: &Game, club_id: u32) -> Result<ClubView, String> {
    let club: &Club = game
        .world
        .club(club_id)
        .ok_or_else(|| format!("club {club_id} does not exist"))?;
    let league: &League = game
        .world
        .league(club.league_id)
        .ok_or_else(|| format!("league {} is not loaded", club.league_id))?;
    let starters = starter_set(game);
    let fit_baseline = game.identity_fit_baseline();
    let mut players: Vec<PlayerSummaryView> = game
        .world
        .senior_players_of_club(club_id)
        .map(|player| summary(game, player, &starters, &fit_baseline))
        .collect();
    players.sort_by(|first, second| {
        first
            .squad_number
            .unwrap_or(255)
            .cmp(&second.squad_number.unwrap_or(255))
            .then_with(|| first.name.cmp(&second.name))
    });
    let total_age: u32 = players.iter().map(|player| u32::from(player.age)).sum();
    let weekly_wage_spend = players.iter().map(|player| player.wage).sum();
    let squad_value = players.iter().map(|player| player.value).sum();
    let attendance_stats = game.club_season_stats.get(&club.id);
    let (average_attendance, capacity_fill_percent) = attendance_stats
        .map_or((0.0, 0.0), |stats| {
            (stats.average_attendance(), stats.capacity_fill_percent())
        });
    Ok(ClubView {
        id: club.id,
        name: club.name.clone(),
        short_name: club.short_name.clone(),
        nation: game
            .world
            .nation(club.nation_id)
            .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone()),
        league_id: league.id,
        league_name: league.name.clone(),
        league_tier: league.tier,
        league_position: game
            .league_table(league.id)
            .and_then(|table| table.position_of(club.id)),
        reputation: club.reputation,
        balance: club.balance,
        wage_budget: club.wage_budget,
        weekly_wage_spend,
        squad_value,
        average_age: if players.is_empty() {
            0.0
        } else {
            f64::from(total_age) / players.len() as f64
        },
        stadium_name: club.stadium.name.clone(),
        stadium_capacity: club.stadium.capacity,
        fanbase_size: club.fanbase_size,
        fan_loyalty: club.fan_loyalty,
        average_attendance,
        capacity_fill_percent,
        primary_color: club.colors.primary.to_hex(),
        secondary_color: club.colors.secondary.to_hex(),
        badge_shape: club.badge_shape.into(),
        badge_pattern: club.badge_pattern.into(),
        badge_motif: club.badge_motif.into(),
        home_kit_pattern: club.home_kit_pattern.into(),
        away_primary_color: club.away_primary_color.to_hex(),
        away_secondary_color: club.away_secondary_color.to_hex(),
        away_kit_pattern: club.away_kit_pattern.into(),
        badge_established: club.badge_established,
        badge_text: club.badge_text.clone(),
        is_user_club: club.id == game.user_club_id,
        identity: identity_dto::club_identity_summary(game, club_id),
        charter: crate::dynamism_dto::club_charter_view(club),
        chapter_readout: (club.id == game.user_club_id)
            .then(|| game.chapter_readout())
            .flatten(),
        manager: game
            .ai_manager_for_club(club_id)
            .map(|manager| crate::living_dto::manager_brief_view(game, manager)),
        records: club_records_view(game, &game.club_records_for(club_id)),
        rivals: game
            .world
            .rivals_of(club_id)
            .into_iter()
            .filter_map(|(other_id, kind)| {
                game.world.club(other_id).map(|other| ClubRivalView {
                    club_id: other.id,
                    name: other.name.clone(),
                    short_name: other.short_name.clone(),
                    kind: kind.code().to_string(),
                })
            })
            .collect(),
        players,
    })
}

fn cup_round_view(game: &Game, round: &sim_core::cup::CupRound) -> CupRoundView {
    let fixtures = round
        .fixture_ids
        .iter()
        .filter_map(|fixture_id| {
            game.world
                .fixtures
                .iter()
                .find(|fixture| fixture.id == *fixture_id)
                .map(|fixture| fixture_view(game, fixture, None))
        })
        .collect();
    CupRoundView {
        stage: format!("{:?}", round.stage).to_ascii_lowercase(),
        label: round.label(),
        date_iso: round.date.to_iso(),
        drawn: round.drawn,
        completed: round.completed,
        fixtures,
    }
}

fn club_label(game: &Game, club_id: Option<u32>) -> Option<String> {
    club_id.and_then(|club_id| game.world.club(club_id).map(|club| club.name.clone()))
}

/// Domestic cup brackets, continental groups, and knockout tree for the UI.
pub fn cups_view(game: &Game) -> CupsView {
    let domestic = game
        .cups
        .domestic
        .iter()
        .map(|cup| DomesticCupView {
            id: cup.id,
            nation_id: cup.nation_id,
            nation_name: game
                .world
                .nation(cup.nation_id)
                .map_or_else(|| "Nation".to_string(), |nation| nation.name.clone()),
            name: cup.name.clone(),
            winner_club_id: cup.winner,
            winner_name: club_label(game, cup.winner),
            runner_up_club_id: cup.runner_up,
            runner_up_name: club_label(game, cup.runner_up),
            rounds: cup
                .rounds
                .iter()
                .map(|round| cup_round_view(game, round))
                .collect(),
        })
        .collect();
    let continental = game.cups.continental.as_ref().map(|cup| {
        let groups = cup
            .groups
            .iter()
            .map(|group| ContinentalGroupView {
                name: group.name.clone(),
                club_ids: group.club_ids.clone(),
                standings: sim_core::cup::continental_group_table(game, cup, group)
                    .into_iter()
                    .map(|row| GroupStandingView {
                        club_id: row.club_id,
                        club_name: row.club_name,
                        club_short: game
                            .world
                            .club(row.club_id)
                            .map_or_else(|| "CLB".to_string(), |club| club.short_name.clone()),
                        played: row.played,
                        won: row.won,
                        drawn: row.drawn,
                        lost: row.lost,
                        goals_for: row.goals_for,
                        goals_against: row.goals_against,
                        goal_difference: row.goal_difference,
                        points: row.points,
                    })
                    .collect(),
                fixtures: {
                    let mut fixtures: Vec<FixtureView> = group
                        .fixture_ids
                        .iter()
                        .filter_map(|fixture_id| {
                            game.world
                                .fixtures
                                .iter()
                                .find(|fixture| fixture.id == *fixture_id)
                                .map(|fixture| fixture_view(game, fixture, None))
                        })
                        .collect();
                    fixtures.sort_by(|first, second| {
                        first
                            .date_iso
                            .cmp(&second.date_iso)
                            .then_with(|| first.matchday.cmp(&second.matchday))
                            .then_with(|| first.id.cmp(&second.id))
                    });
                    fixtures
                },
            })
            .collect();
        ContinentalCupView {
            id: cup.id,
            name: cup.name.clone(),
            winner_club_id: cup.winner,
            winner_name: club_label(game, cup.winner),
            runner_up_club_id: cup.runner_up,
            runner_up_name: club_label(game, cup.runner_up),
            groups,
            knockout: cup
                .knockout
                .iter()
                .map(|round| cup_round_view(game, round))
                .collect(),
        }
    });
    CupsView {
        season_label: game.season_label(),
        domestic,
        continental,
        nation_coefficients: crate::dynamism_dto::nation_coefficient_rows(game),
        active_economic_weather: crate::dynamism_dto::active_economic_weather(game),
    }
}

/// The league table is already a DTO in `game_dto`; this helper just keeps the
/// command layer free of repeated lookup code.
pub fn league_table(game: &Game, league_id: u32) -> Result<sim_core::LeagueTable, String> {
    game.world
        .league(league_id)
        .ok_or_else(|| format!("league {league_id} is not loaded"))?;
    game.league_table(league_id)
        .cloned()
        .ok_or_else(|| format!("league {league_id} has no table"))
}

/// Compact conversion used by tests and a future load-game screen.
pub fn match_summary(game: &Game, fixture_id: u32) -> Option<MatchSummaryView> {
    game.match_summary(fixture_id).map(MatchSummaryView::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{NewGameConfig, StopReason};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn scouting_pool_reaches_ten_thousand_real_players() {
        let game =
            Game::new_with_free_agents(NewGameConfig::default(), 7_400).expect("scouting game");
        assert_eq!(game.world.clubs.len(), 120);
        assert!(game.world.players.len() > 10_040);
        assert_eq!(all_players(&game).len(), game.world.players.len());
        assert_eq!(squad_view(&game).players.len(), 22);
        assert_eq!(
            fixtures(&game, game.user_league_id())
                .expect("fixtures")
                .len(),
            380
        );

        let mut game = game;
        // July can stop for a transfer bid before the month-end board update.
        let _ = game.advance_day().expect("continue");
        let mut reached_match = false;
        for _ in 0..12 {
            let report = game.advance_day().expect("continue");
            if report.stop == Some(StopReason::UserMatch) {
                assert!(report.user_match.is_some());
                reached_match = true;
                break;
            }
        }
        assert!(reached_match, "the deep pool must still reach matchdays");
    }

    #[test]
    fn scouting_ranges_cross_the_ipc_boundary() {
        let game = game();
        let squad = squad_view(&game);
        assert!(squad.players.iter().all(|player| player.scouted));

        let players = all_players(&game);
        let foreign = players
            .iter()
            .find(|player| player.club_id.is_some() && !player.scouted)
            .expect("a player outside the user league");
        assert_eq!(foreign.scout_status, "unscouted");
        assert!(foreign.ability_low < foreign.ability_high);
        assert!(foreign.attributes_low.finishing <= foreign.attributes_high.finishing);
        assert!(!foreign.transfer_listed || foreign.club_id.is_some());
    }

    #[test]
    fn player_search_rows_carry_interest_contract_and_scout_status() {
        let mut game = game();
        let foreign_id = game
            .world
            .players
            .iter()
            .find(|player| {
                player.club_id.is_some()
                    && player
                        .club_id
                        .and_then(|club_id| game.world.club(club_id))
                        .is_some_and(|club| club.league_id != game.user_league_id())
            })
            .map(|player| player.id)
            .expect("foreign player");
        let rows = search_players(&game, &PlayerSearchFilter::default());
        assert_eq!(rows.len(), game.world.players.len());
        assert!(rows.iter().all(|row| !row.interest_reason.is_empty()));
        let foreign = rows
            .iter()
            .find(|row| row.id == foreign_id)
            .expect("foreign row");
        assert_eq!(foreign.scout_status, "unscouted");
        assert!(matches!(
            foreign.contract_expiry,
            ContractExpiryStatusView::Within6Months
                | ContractExpiryStatusView::Within1Year
                | ContractExpiryStatusView::Beyond
        ));

        let realistic = search_players(
            &game,
            &PlayerSearchFilter {
                realistic_only: true,
                ..Default::default()
            },
        );
        assert!(!realistic.is_empty());
        assert!(realistic.len() < rows.len());
        assert!(realistic.iter().all(|row| matches!(
            row.interest_tier,
            TransferInterestView::Keen | TransferInterestView::Open
        )));

        let days = game.start_scouting(foreign_id).expect("scout brief");
        let while_scouting = search_players(
            &game,
            &PlayerSearchFilter {
                scout_status: ScoutStatusFilterView::Unscouted,
                ..Default::default()
            },
        );
        let row = while_scouting
            .iter()
            .find(|row| row.id == foreign_id)
            .expect("in-progress row remains unscouted");
        assert_eq!(row.scout_status, "in_progress");

        game.advance_days(u32::from(days)).expect("scout lands");
        let scouted = search_players(
            &game,
            &PlayerSearchFilter {
                scout_status: ScoutStatusFilterView::Scouted,
                ..Default::default()
            },
        );
        let row = scouted
            .iter()
            .find(|row| row.id == foreign_id)
            .expect("scouted row");
        assert_eq!(row.scout_status, "scouted");
    }

    #[test]
    fn squad_and_player_profiles_carry_the_visual_fields() {
        let game = game();
        let squad = squad_view(&game);
        assert_eq!(squad.players.len(), 22);
        assert_eq!(squad.formation, "4-4-2");
        assert_eq!(squad.starters.len(), 11);
        let profile = player_profile(&game, squad.players[0].id).expect("profile");
        assert_eq!(profile.player.name, squad.players[0].name);
        assert_eq!(
            profile.contract.expires_iso,
            profile.player.contract_expires
        );
        assert!(profile.player.value > 0);
    }

    #[test]
    fn quick_pick_and_tactical_changes_update_the_effective_xi() {
        let mut game = game();
        let before = tactics_view(&game);
        assert_eq!(before.slots.len(), 11);
        assert_eq!(before.bench.len(), 11);
        let bench_id = before.bench[0];
        game.toggle_user_starter(bench_id)
            .expect("promote bench player");
        let after = tactics_view(&game);
        assert!(after.starters.contains(&bench_id));
        assert!(!after.bench.contains(&bench_id));

        let tactics = parse_tactics(&TacticsRequest {
            formation: "3-5-2".to_string(),
            mentality: "attacking".to_string(),
            passing: "direct".to_string(),
            pressing: "high".to_string(),
            marking: "man_marking".to_string(),
            lineup: None,
        })
        .expect("valid tactics");
        game.set_user_tactics(tactics, None).expect("set tactics");
        let changed = tactics_view(&game);
        assert_eq!(changed.formation, "3-5-2");
        assert_eq!(changed.mentality, "attacking");
        assert_eq!(changed.passing, "direct");
        assert_eq!(changed.pressing, "high");
        assert_eq!(changed.marking, "man_marking");
        assert!(changed.slots.iter().all(|slot| slot.player_id.is_some()));
    }

    #[test]
    fn older_reports_without_match_detail_return_graceful_empty_fields() {
        let mut game = game();
        loop {
            let report = game.advance_day().expect("continue");
            if report.stop == Some(StopReason::UserMatch) {
                break;
            }
        }
        let played = game
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.result.is_some())
            .expect("played fixture")
            .clone();
        game.match_details.remove(&played.id);
        let report = match_report(&game, played.id).expect("fallback report");
        assert!(report.stats.is_none());
        assert!(report.events.is_empty());
        assert!(report.fixture.played);
    }

    #[test]
    fn fixtures_and_match_reports_link_played_results() {
        let mut game = game();
        loop {
            let report = game.advance_day().expect("continue");
            if report.stop == Some(StopReason::UserMatch) {
                break;
            }
        }
        let fixtures = fixtures(&game, game.user_league_id()).expect("fixtures");
        assert_eq!(fixtures.len(), 380);
        let played = fixtures
            .iter()
            .find(|fixture| fixture.played)
            .expect("played fixture");
        let report = match_report(&game, played.id).expect("match report");
        assert_eq!(report.fixture.id, played.id);
        let form_len = report.home.form.len().max(report.away.form.len());
        assert!((1..=5).contains(&form_len));
        assert!(!report.venue.is_empty());
        let stats = report.stats.expect("played match carries stats");
        assert!((stats.possession_home + stats.possession_away - 100.0).abs() < 0.05);
        assert!(stats.home.shots >= stats.home.shots_on_target);
        assert!(report
            .events
            .iter()
            .all(|event| event.minute <= 90 && !event.kind.is_empty()));
        let home_pulse = report.home_identity_pulse.expect("home pulse");
        let away_pulse = report.away_identity_pulse.expect("away pulse");
        assert!((2..=3).contains(&home_pulse.tags.len()));
        assert!((2..=3).contains(&away_pulse.tags.len()));
        let club = club_view(&game, game.user_club_id).expect("club view");
        assert_eq!(club.players.len(), 22);
        assert!(club.is_user_club);
        assert!(!club.identity.preset_label.is_empty());
        assert!(club
            .players
            .iter()
            .all(|player| !player.identity_fit.reasons.is_empty()));
    }

    #[test]
    fn club_view_exposes_fanbase_and_club_fixtures_cover_all_competitions() {
        let mut game = Game::new(NewGameConfig::default()).expect("game");
        let view = club_view(&game, game.user_club_id).expect("club view");
        assert!(view.fanbase_size > 0);
        assert!((1..=20).contains(&view.fan_loyalty));
        assert_eq!(view.average_attendance, 0.0);
        game.advance_days(140).expect("advance into cup season");
        let fixtures = club_fixtures(&game);
        assert!(!fixtures.is_empty());
        assert!(fixtures.iter().all(|fixture| fixture.is_user_fixture));
        assert!(fixtures
            .iter()
            .any(|fixture| fixture.competition == "league"));
        assert!(fixtures.iter().any(|fixture| fixture.is_cup));
    }
}
