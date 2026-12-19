//! Club finances: the season ledger, sponsor deals, ticket pricing, and P&L.
//!
//! Every cash movement in the career goes through one ledger category. The
//! finances screen and the soak P&L report read the same numbers, so a wage
//! paid twice or a cost charged once a week and once a match shows up as a
//! discrepancy instead of hiding in a presentation-only estimate.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::world::RivalryKind;
use crate::{Club, ClubId, Game, GameDate, LeagueId, World};

/// Manager-controlled ticket pricing policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TicketPricingPolicy {
    Low,
    #[default]
    Standard,
    Premium,
}

impl TicketPricingPolicy {
    pub const ALL: [Self; 3] = [Self::Low, Self::Standard, Self::Premium];

    pub fn code(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Standard => "standard",
            Self::Premium => "premium",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "low" => Some(Self::Low),
            "standard" => Some(Self::Standard),
            "premium" => Some(Self::Premium),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Standard => "Standard",
            Self::Premium => "Premium",
        }
    }

    /// Price multiplier applied to the base gate price.
    pub fn price_multiplier(self) -> f64 {
        match self {
            Self::Low => 0.80,
            Self::Standard => 1.00,
            Self::Premium => 1.25,
        }
    }

    /// Percentage-point adjustment to the deterministic fill percentage.
    pub fn fill_delta(self) -> i32 {
        match self {
            Self::Low => 8,
            Self::Standard => 0,
            Self::Premium => -12,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Low => "Packed stands, cheaper seats, and a small home morale lift.",
            Self::Standard => "Balanced gate price and attendance.",
            Self::Premium => "Higher yield per seat, emptier stands, fan pushback in poor runs.",
        }
    }
}

/// The three sponsor contract archetypes offered whenever a deal expires.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SponsorDealKind {
    GuaranteedFlat,
    Performance,
    IdentityYouth,
}

impl SponsorDealKind {
    pub const ALL: [Self; 3] = [Self::GuaranteedFlat, Self::Performance, Self::IdentityYouth];

    pub fn code(self) -> &'static str {
        match self {
            Self::GuaranteedFlat => "guaranteed_flat",
            Self::Performance => "performance",
            Self::IdentityYouth => "identity_youth",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "guaranteed_flat" => Some(Self::GuaranteedFlat),
            "performance" => Some(Self::Performance),
            "identity_youth" => Some(Self::IdentityYouth),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::GuaranteedFlat => "Guaranteed Flat",
            Self::Performance => "Performance",
            Self::IdentityYouth => "Identity & Youth",
        }
    }
}

/// One sponsor offer shown on the finances screen and in the inbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SponsorOffer {
    pub kind: SponsorDealKind,
    pub name: String,
    pub base_seasonal: i64,
    pub seasons: u8,
    /// Promotion / Top 4 bonus for the performance deal.
    pub performance_bonus: i64,
    /// Domestic or continental cup quarter-final+ bonus.
    pub cup_bonus: i64,
    /// High identity alignment and U23 minutes bonus.
    pub identity_bonus: i64,
    pub headline: String,
    pub detail: String,
}

impl SponsorOffer {
    pub fn from_club(club: &Club, _tier: u8) -> Vec<Self> {
        let anchor = sponsor_anchor(club);
        vec![
            Self {
                kind: SponsorDealKind::GuaranteedFlat,
                name: format!("{} Main Partnership", club.name),
                base_seasonal: anchor * 135 / 100,
                seasons: 2,
                performance_bonus: 0,
                cup_bonus: 0,
                identity_bonus: 0,
                headline: "Highest fixed cash, no bonuses".to_string(),
                detail: "Two seasons of guaranteed income. The safe choice for a tight budget."
                    .to_string(),
            },
            Self {
                kind: SponsorDealKind::Performance,
                name: format!("{} Performance Pact", club.name),
                base_seasonal: anchor * 95 / 100,
                seasons: 3,
                performance_bonus: anchor * 140 / 100,
                cup_bonus: anchor * 55 / 100,
                identity_bonus: 0,
                headline: "Moderate base + promotion / top-four / cup bonuses".to_string(),
                detail: "Three seasons. Rewards a promotion push, a top-four finish, or a cup quarter-final run."
                    .to_string(),
            },
            Self {
                kind: SponsorDealKind::IdentityYouth,
                name: format!("{} Identity & Academy Fund", club.name),
                base_seasonal: anchor * 105 / 100,
                seasons: 3,
                performance_bonus: 0,
                cup_bonus: 0,
                identity_bonus: anchor * 75 / 100,
                headline: "Moderate base + identity and U23 minutes bonus".to_string(),
                detail: "Three seasons. Pays a bonus when the club ends the season aligned to its identity and giving U23s real minutes."
                    .to_string(),
            },
        ]
    }

    pub fn to_contract(&self, season_start_year: u16) -> SponsorContract {
        SponsorContract {
            kind: self.kind,
            name: self.name.clone(),
            base_seasonal: self.base_seasonal,
            seasons_remaining: self.seasons.clamp(1, 3),
            signed_season: season_start_year,
            performance_bonus: self.performance_bonus,
            cup_bonus: self.cup_bonus,
            identity_bonus: self.identity_bonus,
        }
    }
}

/// The three offers generated together for a club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SponsorOffers {
    pub season_start_year: u16,
    pub offers: Vec<SponsorOffer>,
}

impl SponsorOffers {
    pub fn for_club(club: &Club, tier: u8, season_start_year: u16) -> Self {
        Self {
            season_start_year,
            offers: SponsorOffer::from_club(club, tier),
        }
    }

    pub fn find(&self, kind: SponsorDealKind) -> Option<&SponsorOffer> {
        self.offers.iter().find(|offer| offer.kind == kind)
    }
}

/// An active main sponsor contract.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SponsorContract {
    pub kind: SponsorDealKind,
    pub name: String,
    pub base_seasonal: i64,
    pub seasons_remaining: u8,
    pub signed_season: u16,
    pub performance_bonus: i64,
    pub cup_bonus: i64,
    pub identity_bonus: i64,
}

impl SponsorContract {
    pub fn guaranteed_fallback(club: &Club, season_start_year: u16) -> Self {
        let offer = SponsorOffer::from_club(club, 1)
            .into_iter()
            .find(|offer| offer.kind == SponsorDealKind::GuaranteedFlat)
            .expect("every club receives a guaranteed offer");
        offer.to_contract(season_start_year)
    }

    pub fn auto_for_ai(club: &Club, season_start_year: u16) -> Self {
        let offers = SponsorOffer::from_club(club, 1);
        let index = ((club.id as usize).wrapping_mul(7)
            + (season_start_year as usize).wrapping_mul(3)
            + club.reputation as usize)
            % offers.len();
        offers[index].to_contract(season_start_year)
    }

    pub fn has_bonuses(&self) -> bool {
        self.performance_bonus > 0 || self.cup_bonus > 0 || self.identity_bonus > 0
    }
}

/// Sponsor anchor keeps every club's deals proportional to its wage budget
/// and reputation, so a Tier 2 side is never offered Tier 1 money.
pub fn sponsor_anchor(club: &Club) -> i64 {
    i64::from(club.wage_budget)
        .saturating_mul(5)
        .saturating_add(i64::from(club.reputation).saturating_mul(180_000))
}

/// Split one player's weekly wage between the borrowing club and the parent
/// club. Returns `(borrower_share, parent_share)` so the two always sum to the
/// full wage.
pub fn loan_wage_shares(wage: u32, wage_share_pct: u8) -> (u32, u32) {
    let pct = u32::from(wage_share_pct.min(100));
    let borrower = ((u64::from(wage) * u64::from(pct)) / 100) as u32;
    (borrower, wage.saturating_sub(borrower))
}

/// All actual cash movements for one club in one season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ClubFinanceLedger {
    #[serde(default)]
    pub season_start_year: u16,
    /// True when this ledger was estimated from legacy save state on load.
    #[serde(default)]
    pub backfilled: bool,
    #[serde(default)]
    pub matchday: i64,
    #[serde(default)]
    pub commercial: i64,
    #[serde(default)]
    pub broadcast: i64,
    #[serde(default)]
    pub prize_money: i64,
    #[serde(default)]
    pub cup_gates: i64,
    #[serde(default)]
    pub transfer_income: i64,
    #[serde(default)]
    pub player_wages: i64,
    #[serde(default)]
    pub staff_wages: i64,
    #[serde(default)]
    pub facility_upkeep: i64,
    #[serde(default)]
    pub matchday_costs: i64,
    #[serde(default)]
    pub operations: i64,
    #[serde(default)]
    pub board_dividends: i64,
    #[serde(default)]
    pub transfer_spend: i64,
    #[serde(default)]
    pub facility_investment: i64,
}

impl ClubFinanceLedger {
    pub fn new(season_start_year: u16) -> Self {
        Self {
            season_start_year,
            ..Self::default()
        }
    }

    pub fn is_zero_for_tracking(&self) -> bool {
        [
            self.matchday,
            self.commercial,
            self.broadcast,
            self.prize_money,
            self.cup_gates,
            self.transfer_income,
            self.player_wages,
            self.staff_wages,
            self.facility_upkeep,
            self.matchday_costs,
            self.operations,
            self.board_dividends,
            self.transfer_spend,
            self.facility_investment,
        ]
        .iter()
        .all(|value| *value == 0)
    }

    pub fn total_income(&self) -> i64 {
        self.matchday
            .saturating_add(self.commercial)
            .saturating_add(self.broadcast)
            .saturating_add(self.prize_money)
            .saturating_add(self.cup_gates)
            .saturating_add(self.transfer_income)
    }

    pub fn total_expenditure(&self) -> i64 {
        self.player_wages
            .saturating_add(self.staff_wages)
            .saturating_add(self.facility_upkeep)
            .saturating_add(self.matchday_costs)
            .saturating_add(self.operations)
            .saturating_add(self.board_dividends)
            .saturating_add(self.transfer_spend)
            .saturating_add(self.facility_investment)
    }

    pub fn operating_income(&self) -> i64 {
        self.total_income().saturating_sub(self.transfer_income)
    }

    pub fn operating_expenditure(&self) -> i64 {
        self.player_wages
            .saturating_add(self.staff_wages)
            .saturating_add(self.facility_upkeep)
            .saturating_add(self.matchday_costs)
            .saturating_add(self.operations)
    }

    /// Operating result excluding player transfers and capital projects.
    pub fn operating_margin_ex_transfers(&self) -> i64 {
        self.operating_income()
            .saturating_sub(self.operating_expenditure())
    }

    pub fn net_cash_change(&self) -> i64 {
        self.total_income().saturating_sub(self.total_expenditure())
    }

    pub fn has_negative_category(&self) -> bool {
        [
            self.matchday,
            self.commercial,
            self.broadcast,
            self.prize_money,
            self.cup_gates,
            self.transfer_income,
            self.player_wages,
            self.staff_wages,
            self.facility_upkeep,
            self.matchday_costs,
            self.operations,
            self.board_dividends,
            self.transfer_spend,
            self.facility_investment,
        ]
        .iter()
        .any(|value| *value < 0)
    }
}

/// Persistent finance choices and current-season ledgers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct FinanceState {
    #[serde(default)]
    pub ticket_pricing: TicketPricingPolicy,
    /// Distinguishes a save that has already run the ledger model from a
    /// pre-0016 payload that needs a starting estimate on load.
    #[serde(default)]
    pub ledger_tracking_initialized: bool,
    #[serde(default)]
    pub sponsor_contracts: BTreeMap<ClubId, SponsorContract>,
    #[serde(default)]
    pub sponsor_offers: Option<SponsorOffers>,
    #[serde(default)]
    pub sponsor_offer_prompted: bool,
    #[serde(default)]
    pub ledgers: BTreeMap<ClubId, ClubFinanceLedger>,
}

impl FinanceState {
    pub fn initialize_club_ledgers(&mut self, world: &World, season_start_year: u16) {
        for club in &world.clubs {
            let ledger = self
                .ledgers
                .entry(club.id)
                .or_insert_with(|| ClubFinanceLedger::new(season_start_year));
            if ledger.season_start_year != season_start_year {
                *ledger = ClubFinanceLedger::new(season_start_year);
            }
        }
    }
}

/// Resolve the active sponsor contract for one club, falling back to a
/// guaranteed deal while the manager is still deciding between offers.
pub fn effective_sponsor_contract(game: &Game, club: &Club) -> SponsorContract {
    if let Some(contract) = game.finance.sponsor_contracts.get(&club.id) {
        return contract.clone();
    }
    if club.id == game.user_club_id {
        if let Some(offers) = &game.finance.sponsor_offers {
            if let Some(offer) = offers
                .offers
                .iter()
                .find(|offer| offer.kind == SponsorDealKind::GuaranteedFlat)
            {
                return offer.to_contract(game.season_start_year);
            }
        }
    }
    SponsorContract::guaranteed_fallback(club, game.season_start_year)
}

/// Top-three current ability average drives star-player commercial pull.
pub fn club_star_draw_factor(world: &World, club_id: ClubId) -> f64 {
    let mut abilities: Vec<u8> = world
        .senior_players_of_club(club_id)
        .map(|player| player.hidden.current_ability)
        .collect();
    abilities.sort_unstable_by(|a, b| b.cmp(a));
    if abilities.is_empty() {
        return 0.65;
    }
    let top = &abilities[..abilities.len().min(3)];
    let average = top.iter().map(|value| f64::from(*value)).sum::<f64>() / top.len() as f64;
    (0.55 + average / 260.0).clamp(0.60, 1.45)
}

/// Annual baseline commercial income from reputation, tier, and star-player draw.
pub fn annual_commercial_baseline(world: &World, club: &Club) -> i64 {
    let tier = world.league(club.league_id).map_or(2, |league| league.tier);
    let tier_factor = match tier {
        1 => 1.0,
        2 => 0.50,
        _ => 0.25,
    };
    let star_factor = club_star_draw_factor(world, club.id);
    let reputation = i64::from(club.reputation.max(1));
    let charter_multiplier = crate::charter::commercial_draw_multiplier(club);
    let raw = (reputation * reputation) as f64
        * 18_000.0
        * tier_factor
        * star_factor
        * charter_multiplier;
    (raw.round() as i64).max(120_000)
}

/// Compact money copy for chapter summaries and notifications.
pub fn compact_money_for_copy(amount: i64) -> String {
    let abs = amount.abs();
    let sign = if amount < 0 { "-" } else { "" };
    if abs >= 1_000_000 {
        format!("{sign}£{:.1}M", abs as f64 / 1_000_000.0)
    } else if abs >= 1_000 {
        format!("{sign}£{}K", abs / 1_000)
    } else {
        format!("{sign}£{abs}")
    }
}

pub fn annual_broadcast(club: &Club, tier: u8) -> i64 {
    let reputation = i64::from(club.reputation);
    if tier == 1 {
        19_000_000 + reputation * 400_000
    } else {
        4_500_000 + reputation * 100_000
    }
}

/// Apply a nation coefficient and/or Economic Weather multiplier to broadcast.
pub fn scaled_annual_broadcast(club: &Club, tier: u8, multiplier: f64) -> i64 {
    let base = annual_broadcast(club, tier);
    if !multiplier.is_finite() {
        return base;
    }
    (base as f64 * multiplier.clamp(0.5, 1.5)).round() as i64
}

pub fn annual_operations(club: &Club) -> i64 {
    let maintenance = i64::from(club.stadium.capacity) * 55;
    let administration = i64::from(club.reputation) * i64::from(club.reputation) * 15_000;
    maintenance
        .saturating_add(administration)
        .saturating_add(250_000)
}

pub fn matchday_cost_per_match(club: &Club) -> i64 {
    i64::from(club.stadium.capacity)
        .saturating_mul(3)
        .max(15_000)
}

pub fn base_ticket_price(club: &Club) -> i64 {
    // Close to the old 10 + rep/2 gate price with a small premium so the
    // attendance-based fill percentage does not starve matchday income.
    12 + i64::from(club.reputation.clamp(1, 20)) * 3 / 4
}

pub fn ticket_price(club: &Club, policy: TicketPricingPolicy) -> i64 {
    let base = base_ticket_price(club) as f64;
    ((base * policy.price_multiplier()).round() as i64).max(1)
}

/// Multiplier used to calibrate the fanbase attendance model around 1.0x of
/// the historic capacity/reputation gate baseline.
const FANBASE_BASE_SCALE: f64 = 1.0;

/// Natural crowds are pulled this far toward a healthy capacity target before
/// ticket pricing and matchday jitter are applied. This keeps lower-reputation
/// stadiums from looking half-empty without flattening pricing differences or
/// pushing big clubs straight into the capacity cap.
const ATTENDANCE_TARGET_FILL: f64 = 0.90;
const ATTENDANCE_TARGET_PULL: f64 = 0.75;

/// Small top-flight draw bias baked into the supporter base; the attendance
/// reference reputation compensates for it so neutral crowds stay calibrated.
pub fn tier_fanbase_bias(tier: u8) -> f64 {
    match tier {
        1 => 2.0,
        2 => -2.0,
        _ => 0.0,
    }
}

fn infer_tier_for_attendance(club: &Club) -> u8 {
    if club.reputation >= 12 {
        1
    } else {
        2
    }
}

/// Deterministic fanbase seed from reputation, division tier, and stadium size.
pub fn seed_fanbase_size(reputation: u8, tier: u8, capacity: u32, _club_id: u32) -> u32 {
    let rep = f64::from(reputation.clamp(1, 20));
    let fill = (45.0 + rep * 2.3 + tier_fanbase_bias(tier)).clamp(25.0, 96.0);
    ((f64::from(capacity) * fill / 100.0) * FANBASE_BASE_SCALE)
        .round()
        .max(0.0) as u32
}

/// Deterministic 1-20 loyalty seed. Bigger clubs are slightly stickier, with
/// a stable club-id spread so neighbouring clubs are not identical.
pub fn seed_fan_loyalty(club_id: u32, reputation: u8) -> u8 {
    let spread = ((club_id.wrapping_mul(2_654_435_761) >> 24) % 5) as u8;
    (8 + reputation / 4 + spread).clamp(1, 20)
}

/// Backfill legacy clubs that predate persisted fanbase fields.
pub fn ensure_club_fanbase(club: &mut Club, tier: u8) {
    if club.fanbase_size == 0 {
        club.fanbase_size =
            seed_fanbase_size(club.reputation, tier, club.stadium.capacity, club.id);
    }
    if club.fan_loyalty == 0 || club.fan_loyalty > 20 {
        club.fan_loyalty = seed_fan_loyalty(club.id, club.reputation);
    }
}

/// Deterministically upgrade every club missing persisted fanbase data.
pub fn backfill_world_fanbases(world: &mut World) {
    let tiers: BTreeMap<LeagueId, u8> = world
        .leagues
        .iter()
        .map(|league| (league.id, league.tier))
        .collect();
    for club in &mut world.clubs {
        let tier = tiers.get(&club.league_id).copied().unwrap_or(2);
        ensure_club_fanbase(club, tier);
    }
}

fn effective_fanbase_size(club: &Club, tier: u8) -> u32 {
    if club.fanbase_size > 0 {
        club.fanbase_size
    } else {
        seed_fanbase_size(club.reputation, tier, club.stadium.capacity, club.id)
    }
}

fn effective_fan_loyalty(club: &Club) -> u8 {
    if (1..=20).contains(&club.fan_loyalty) {
        club.fan_loyalty
    } else {
        10
    }
}

/// Match context that moves attendance away from the neutral baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttendanceContext {
    pub policy: TicketPricingPolicy,
    /// -1..=1; positive is good form/table position, negative is a poor run.
    pub performance: f64,
    /// Derby, six-pointer, and cup knockout lift; 1.0 is neutral.
    pub stakes_multiplier: f64,
    /// Current home club tier when known; legacy callers fall back to rep.
    pub home_tier: Option<u8>,
}

impl Default for AttendanceContext {
    fn default() -> Self {
        Self {
            policy: TicketPricingPolicy::Standard,
            performance: 0.0,
            stakes_multiplier: 1.0,
            home_tier: None,
        }
    }
}

/// Loyalty dampens both good and bad attendance swings, especially poor form.
pub fn form_position_attendance_multiplier(fan_loyalty: u8, performance: f64) -> f64 {
    let loyalty = (f64::from(fan_loyalty.clamp(1, 20)) - 1.0) / 19.0;
    let performance = performance.clamp(-1.0, 1.0);
    if performance >= 0.0 {
        1.0 + performance * 0.06 * (1.0 - 0.35 * loyalty)
    } else {
        1.0 + performance * 0.14 * (1.0 - 0.65 * loyalty)
    }
}

/// Derby, six-pointer, and cup-knockout crowd lift.
pub fn stakes_attendance_multiplier(stakes: &[crate::club_memory::MatchStake]) -> f64 {
    use crate::club_memory::MatchStakeKind;
    if stakes.is_empty() {
        return 1.0;
    }
    let mut multiplier: f64 = 1.0;
    for stake in stakes {
        multiplier += match stake.kind {
            MatchStakeKind::Derby => 0.06,
            MatchStakeKind::Rivalry => 0.03,
            MatchStakeKind::TitleSixPointer => 0.03,
            MatchStakeKind::PromotionBattle => 0.025,
            MatchStakeKind::RelegationSixPointer => 0.03,
            MatchStakeKind::CupKnockout => 0.05,
            MatchStakeKind::GiantKilling => 0.025,
        };
    }
    multiplier.clamp(1.0, 1.15)
}

/// Deterministic home attendance from the club's fanbase, form, opponent draw,
/// stakes, and ticket policy, always capped at stadium capacity.
pub fn match_attendance_for_fixture(
    home: &Club,
    away: &Club,
    fixture_id: u32,
    context: AttendanceContext,
) -> u32 {
    let capacity = home.stadium.capacity;
    if capacity == 0 {
        return 0;
    }
    let capacity_f = f64::from(capacity);
    let tier = context
        .home_tier
        .unwrap_or_else(|| infer_tier_for_attendance(home));
    let bias = tier_fanbase_bias(tier);
    let reference_rep = f64::from(home.reputation.clamp(1, 20)) + 2.0 * bias;
    let opponent_pp = 0.5 * (f64::from(away.reputation) - reference_rep);
    let fanbase = f64::from(effective_fanbase_size(home, tier));
    let popularity_attendance = capacity_f * opponent_pp / 100.0;
    let base_crowd = (fanbase + popularity_attendance) * FANBASE_BASE_SCALE;
    let form_factor =
        form_position_attendance_multiplier(effective_fan_loyalty(home), context.performance);
    let stakes_factor = context.stakes_multiplier.clamp(1.0, 1.30);
    let charter_fill = crate::charter::attendance_fill_bonus(home);
    let policy_attendance =
        capacity_f * f64::from(context.policy.fill_delta() + charter_fill) / 100.0;
    let hash = (u64::from(fixture_id)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
    let jitter_pp = (hash % 9) as f64 - 4.0;
    let jitter_attendance = capacity_f * jitter_pp / 100.0;
    let base_with_form = base_crowd * form_factor * stakes_factor;
    let target_crowd = capacity_f * ATTENDANCE_TARGET_FILL;
    let calibrated_crowd =
        base_with_form + (target_crowd - base_with_form).max(0.0) * ATTENDANCE_TARGET_PULL;
    let raw = calibrated_crowd + policy_attendance + jitter_attendance;
    let attendance = raw.round().max(0.0) as u32;
    attendance.min(capacity)
}

/// Deterministic neutral attendance for a fixture under the home ticket policy.
pub fn attendance_for_fixture(
    home: &Club,
    away: &Club,
    fixture_id: u32,
    policy: TicketPricingPolicy,
) -> u32 {
    match_attendance_for_fixture(
        home,
        away,
        fixture_id,
        AttendanceContext {
            policy,
            ..AttendanceContext::default()
        },
    )
}

pub fn gate_income_for_fixture(
    home: &Club,
    away: &Club,
    fixture_id: u32,
    policy: TicketPricingPolicy,
) -> (u32, i64) {
    match_gate_income_for_fixture(
        home,
        away,
        fixture_id,
        AttendanceContext {
            policy,
            ..AttendanceContext::default()
        },
    )
}

/// The pre-fanbase capacity/reputation attendance formula used as the league
/// gate-receipt baseline for soak-safe normalization.
pub fn baseline_attendance_for_fixture(
    home: &Club,
    away: &Club,
    fixture_id: u32,
    policy: TicketPricingPolicy,
) -> u32 {
    if home.stadium.capacity == 0 {
        return 0;
    }
    let base = 45.0
        + f64::from(home.reputation) * 1.8
        + f64::from(away.reputation) * 0.5
        + f64::from(policy.fill_delta());
    let hash = (u64::from(fixture_id)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
    let jitter = (hash % 9) as i64 - 4;
    let fill = (base.round() as i64 + jitter).clamp(28, 100) as u32;
    (u64::from(home.stadium.capacity) * u64::from(fill) / 100).min(u64::from(home.stadium.capacity))
        as u32
}

/// Actual home attendance plus gate receipts normalized around the legacy
/// league-wide gate baseline. Form, loyalty, and stakes still move the gate
/// through the actual attendance ratio, while neutral demand stays anchored so
/// aggregate club finances remain soak-safe.
pub fn match_gate_income_for_fixture(
    home: &Club,
    away: &Club,
    fixture_id: u32,
    context: AttendanceContext,
) -> (u32, i64) {
    let attendance = match_attendance_for_fixture(home, away, fixture_id, context);
    let price = ticket_price(home, context.policy);
    let baseline = baseline_attendance_for_fixture(home, away, fixture_id, context.policy);
    let neutral_context = AttendanceContext {
        performance: 0.0,
        stakes_multiplier: 1.0,
        ..context
    };
    let neutral = match_attendance_for_fixture(home, away, fixture_id, neutral_context);
    let gate = if neutral == 0 {
        i64::from(attendance).saturating_mul(price)
    } else {
        // Keep gate receipts anchored to the legacy baseline while still
        // letting the attendance swing move the matchday income.
        let swing = f64::from(attendance) / f64::from(neutral);
        let factor = swing.max(0.01).powf(0.35);
        let normalized = (f64::from(baseline) * factor)
            .round()
            .clamp(0.0, f64::from(home.stadium.capacity)) as u32;
        i64::from(normalized).saturating_mul(price)
    };
    (attendance, gate)
}

/// Derby and rivalry atmosphere lift applied to reported attendance only.
/// Gate income and match probabilities deliberately keep the baseline model.
pub fn rivalry_attendance_multiplier(kind: RivalryKind) -> f64 {
    match kind {
        RivalryKind::Derby => 1.12,
        RivalryKind::Rivalry => 1.08,
    }
}

/// Apply the +8-12% derby bump to a reported attendance, capped at capacity.
pub fn apply_rivalry_attendance_bump(
    capacity: u32,
    attendance: u32,
    rivalry: Option<RivalryKind>,
) -> u32 {
    let Some(kind) = rivalry else {
        return attendance.min(capacity);
    };
    let bumped = (f64::from(attendance) * rivalry_attendance_multiplier(kind))
        .round()
        .max(f64::from(attendance) + 1.0) as u32;
    bumped.min(capacity)
}

/// End-of-season league position prize money. Every place higher pays more.
pub fn league_position_prize(
    tier: u8,
    league_reputation: u8,
    position: u16,
    team_count: u16,
) -> i64 {
    let places_from_bottom = i64::from(team_count.saturating_sub(position).saturating_add(1));
    let unit = if tier == 1 {
        160_000 + i64::from(league_reputation) * 18_000
    } else {
        95_000 + i64::from(league_reputation) * 12_000
    };
    places_from_bottom.saturating_mul(unit)
}

pub fn cup_prize_for_round(domestic: bool, tier: u8, round_index: u8) -> i64 {
    if domestic {
        match round_index {
            0 => 25_000,
            1 => 45_000,
            2 => 75_000,
            3 => 150_000,
            4 => 300_000,
            _ => 650_000,
        }
    } else {
        match round_index {
            0 => 250_000,
            1 => 500_000,
            2 => 900_000,
            _ => 2_000_000,
        }
    }
    .max(i64::from(tier) * 0) // keep the signature explicit for future tier scaling
}

/// Projected sponsor bonus based on this season's contract and achievement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SponsorBonusResult {
    pub performance: i64,
    pub cup: i64,
    pub identity: i64,
}

impl SponsorBonusResult {
    pub fn total(self) -> i64 {
        self.performance
            .saturating_add(self.cup)
            .saturating_add(self.identity)
    }
}

/// Per-tier P&L snapshot captured with the season economy report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TierPnlBreakdown {
    pub tier: u8,
    pub clubs: u32,
    pub avg_matchday: i64,
    pub avg_commercial: i64,
    pub avg_broadcast: i64,
    pub avg_prize_money: i64,
    pub avg_cup_gates: i64,
    pub avg_transfers_in: i64,
    pub avg_total_income: i64,
    pub avg_player_wages: i64,
    pub avg_staff_wages: i64,
    pub avg_facility_upkeep: i64,
    pub avg_matchday_costs: i64,
    pub avg_operations: i64,
    pub avg_board_dividends: i64,
    pub avg_transfers_out: i64,
    pub avg_facility_investment: i64,
    pub avg_total_expenditure: i64,
    pub avg_operating_margin_ex_transfers: i64,
    pub median_operating_margin_ex_transfers: i64,
    pub avg_net_cash_change: i64,
    pub median_net_cash_change: i64,
}

/// One ticket pricing option's projected attendance and gate impact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketPolicyProjection {
    pub policy: TicketPricingPolicy,
    pub ticket_price: i64,
    pub projected_attendance: u32,
    pub per_home_match_gate: i64,
    pub projected_season_gate: i64,
}

/// Current progress toward the conditions of the active sponsor contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsorBonusProgress {
    pub performance_target_label: String,
    pub performance_met: bool,
    pub cup_met: bool,
    pub identity_alignment: u8,
    pub identity_u23_percent: u8,
    pub identity_met: bool,
}

/// Detailed club finance snapshot for the Finances screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubFinanceSnapshot {
    pub season_label: String,
    pub weeks_elapsed: u32,
    pub home_matches_played: u32,
    pub actual: ClubFinanceLedger,
    pub projected: ClubFinanceLedger,
    pub weekly_wage_bill: i64,
    pub annual_wage_bill: i64,
    pub ticket_pricing: TicketPricingPolicy,
    pub sponsor_contract: SponsorContract,
    pub sponsor_offer_active: bool,
    pub sponsor_offers: Vec<SponsorOffer>,
    pub ledger_backfilled: bool,
    pub projected_home_matches: u32,
    pub ticket_policy_projections: Vec<TicketPolicyProjection>,
    pub sponsor_progress: SponsorBonusProgress,
}

/// Project average home attendance, per-ticket price, and season gate revenue
/// for a ticket policy using the same deterministic model as the planner.
pub fn expected_ticket_projection(
    club: &Club,
    policy: TicketPricingPolicy,
    home_matches: u32,
) -> (u32, i64, i64) {
    let tier = infer_tier_for_attendance(club);
    let capacity = f64::from(club.stadium.capacity);
    let fanbase = f64::from(effective_fanbase_size(club, tier));
    let target_crowd = capacity * ATTENDANCE_TARGET_FILL;
    let calibrated_crowd = fanbase + (target_crowd - fanbase).max(0.0) * ATTENDANCE_TARGET_PULL;
    let expected_attendance = (calibrated_crowd
        + capacity * f64::from(policy.fill_delta() + crate::charter::attendance_fill_bonus(club))
            / 100.0)
        .round()
        .clamp(0.0, capacity) as u32;
    let ticket = ticket_price(club, policy);
    let per_match = i64::from(expected_attendance).saturating_mul(ticket);
    let season = per_match.saturating_mul(i64::from(home_matches));
    (expected_attendance, ticket, season)
}

/// Build the season-to-date ledger and compact full-season projection.
pub fn club_finance_snapshot(game: &Game, club_id: ClubId) -> Option<ClubFinanceSnapshot> {
    let club = game.world.club(club_id)?;
    let season_start = GameDate::new(game.season_start_year, 7, 1).ok()?;
    let days_elapsed = season_start.days_until(game.date);
    let weeks_elapsed = (days_elapsed / 7).max(1);
    let actual = game
        .finance
        .ledgers
        .get(&club_id)
        .cloned()
        .unwrap_or_else(|| ClubFinanceLedger::new(game.season_start_year));
    let ledger_backfilled = actual.backfilled;
    let tier = game
        .world
        .league(club.league_id)
        .map_or(2, |league| league.tier);

    let player_wages: i64 = i64::from(game.senior_player_wage_bill(club_id));
    let staff_wages = i64::from(game.staff_wage_bill(club_id));
    let upkeep = i64::from(game.facility_upkeep_weekly(club_id));
    let weekly_wage_bill = player_wages.saturating_add(staff_wages);

    let home_matches_played = game
        .world
        .fixtures
        .iter()
        .filter(|fixture| {
            fixture.season_start_year == game.season_start_year
                && fixture.competition == crate::FixtureCompetition::League
                && fixture.home_club_id == club_id
                && fixture.result.is_some()
        })
        .count() as u32;
    let scheduled_home_league = game
        .world
        .fixtures
        .iter()
        .filter(|fixture| {
            fixture.season_start_year == game.season_start_year
                && fixture.competition == crate::FixtureCompetition::League
                && fixture.home_club_id == club_id
        })
        .count() as u32;
    let home_matches = if scheduled_home_league == 0 {
        19
    } else {
        scheduled_home_league
    };

    let policy = if club_id == game.user_club_id {
        game.finance.ticket_pricing
    } else {
        TicketPricingPolicy::Standard
    };
    let contract = effective_sponsor_contract(game, club);
    let chapter_commercial_multiplier = if club_id == game.user_club_id {
        1.0 + f64::from(game.chapter_commercial_bonus_pct) / 100.0
    } else {
        1.0
    };
    let commercial_baseline = (annual_commercial_baseline(&game.world, club) as f64
        * chapter_commercial_multiplier)
        .round() as i64;
    let broadcast = game.effective_annual_broadcast(club, tier);
    let operations = annual_operations(club);
    let matchday_cost = matchday_cost_per_match(club);

    // Expected gate for an average home league fixture. Reputation and away
    // draw are close to the club's own profile in a balanced division.
    let (_, _, projected_matchday) = expected_ticket_projection(club, policy, home_matches);
    let ticket_policy_projections = TicketPricingPolicy::ALL
        .into_iter()
        .map(|option| {
            let (projected_attendance, ticket_price, projected_season_gate) =
                expected_ticket_projection(club, option, home_matches);
            TicketPolicyProjection {
                policy: option,
                ticket_price,
                projected_attendance,
                per_home_match_gate: i64::from(projected_attendance).saturating_mul(ticket_price),
                projected_season_gate,
            }
        })
        .collect();

    // Project the user's current league position prize; before a match use mid-table.
    let projected_position = game
        .league_table(club.league_id)
        .and_then(|table| table.position_of(club_id))
        .filter(|_| {
            game.league_table(club.league_id)
                .is_some_and(|table| table.rows.iter().any(|row| row.played > 0))
        })
        .unwrap_or(10);
    let team_count = game
        .league_table(club.league_id)
        .map_or(20, |table| table.rows.len() as u16);
    let league_rep = game
        .world
        .league(club.league_id)
        .map_or(10, |league| league.reputation);
    let projected_prize = league_position_prize(tier, league_rep, projected_position, team_count);

    let projected_income = ClubFinanceLedger {
        season_start_year: game.season_start_year,
        matchday: projected_matchday,
        commercial: commercial_baseline.saturating_add(contract.base_seasonal),
        broadcast,
        prize_money: projected_prize,
        cup_gates: 0,
        transfer_income: 0,
        ..Default::default()
    };
    let projected_expenditure = ClubFinanceLedger {
        season_start_year: game.season_start_year,
        player_wages: player_wages.saturating_mul(52),
        staff_wages: staff_wages.saturating_mul(52),
        facility_upkeep: upkeep.saturating_mul(52),
        matchday_costs: i64::from(home_matches).saturating_mul(matchday_cost),
        operations,
        ..Default::default()
    };
    let projected = ClubFinanceLedger {
        season_start_year: game.season_start_year,
        matchday: projected_income.matchday,
        commercial: projected_income.commercial,
        broadcast: projected_income.broadcast,
        prize_money: projected_income.prize_money,
        cup_gates: 0,
        transfer_income: 0,
        player_wages: projected_expenditure.player_wages,
        staff_wages: projected_expenditure.staff_wages,
        facility_upkeep: projected_expenditure.facility_upkeep,
        matchday_costs: projected_expenditure.matchday_costs,
        operations: projected_expenditure.operations,
        ..Default::default()
    };

    let league_position = game
        .league_table(club.league_id)
        .and_then(|table| table.position_of(club_id))
        .unwrap_or(0);
    let promotion_spots = game
        .world
        .league(club.league_id)
        .map_or(3, |league| league.promotion_spots.max(1));
    let performance_target_label = if tier == 1 {
        "Top 4 finish".to_string()
    } else {
        format!("Promotion (top {})", promotion_spots.max(1))
    };
    let performance_met = if tier == 1 {
        league_position > 0 && league_position <= 4
    } else {
        league_position > 0 && league_position <= u16::from(promotion_spots)
    };
    let profile = game.club_style_profile(club_id);
    let identity_alignment = profile.alignment_score;
    let identity_u23_percent = profile.u23_minutes_percent.round().clamp(0.0, 100.0) as u8;
    let identity_met =
        profile.matches > 0 && identity_alignment >= 70 && profile.u23_minutes_percent >= 25.0;

    Some(ClubFinanceSnapshot {
        season_label: game.season_label(),
        weeks_elapsed,
        home_matches_played,
        actual,
        projected,
        weekly_wage_bill,
        annual_wage_bill: weekly_wage_bill.saturating_mul(52),
        ticket_pricing: policy,
        sponsor_contract: contract,
        sponsor_offer_active: game.finance.sponsor_offers.is_some(),
        sponsor_offers: game
            .finance
            .sponsor_offers
            .as_ref()
            .map_or_else(Vec::new, |offers| offers.offers.clone()),
        ledger_backfilled,
        projected_home_matches: home_matches,
        ticket_policy_projections,
        sponsor_progress: SponsorBonusProgress {
            performance_target_label,
            performance_met,
            cup_met: crate::cup::reached_quarter_final(game, club_id),
            identity_alignment,
            identity_u23_percent,
            identity_met,
        },
    })
}

/// Estimate a starting season-to-date ledger for a pre-0016 save whose ledger
/// was introduced mid-season and would otherwise show all-zero totals.
pub fn backfill_legacy_ledgers(game: &mut Game) {
    if game.finance.ledger_tracking_initialized {
        return;
    }
    let season = game.season_start_year;
    let Some(season_start) = GameDate::new(season, 7, 1).ok() else {
        game.finance.ledger_tracking_initialized = true;
        return;
    };
    let days_elapsed = season_start.days_until(game.date);
    let weeks_elapsed = (days_elapsed / 7).max(1);
    let user_club_id = game.user_club_id;
    let clubs = game.world.clubs.clone();
    let mut backfills: Vec<(ClubId, ClubFinanceLedger)> = Vec::new();
    for club in &clubs {
        let existing_zero = game
            .finance
            .ledgers
            .get(&club.id)
            .is_none_or(ClubFinanceLedger::is_zero_for_tracking);
        if !existing_zero {
            continue;
        }
        let home_fixtures: Vec<crate::Fixture> = game
            .world
            .fixtures
            .iter()
            .filter(|fixture| {
                fixture.season_start_year == season
                    && fixture.competition == crate::FixtureCompetition::League
                    && fixture.home_club_id == club.id
                    && fixture.result.is_some()
            })
            .cloned()
            .collect();
        let home_games = home_fixtures.len() as i64;
        if weeks_elapsed == 0 && home_games == 0 {
            continue;
        }
        let week_count = i64::from(weeks_elapsed);
        let player_bill: i64 = i64::from(game.senior_player_wage_bill(club.id));
        let staff_bill: i64 = game
            .world
            .staff_of_club(club.id)
            .map(|member| i64::from(member.wage_weekly))
            .sum();
        let facilities = game
            .world
            .facilities_of_club(club.id)
            .cloned()
            .unwrap_or_else(|| {
                crate::operations::default_club_facilities(club.id, club.reputation)
            });
        let upkeep = i64::from(crate::operations::weekly_facility_upkeep(
            &facilities,
            club.stadium.capacity,
        ));
        let policy = if club.id == user_club_id {
            game.finance.ticket_pricing
        } else {
            TicketPricingPolicy::Standard
        };
        let contract = effective_sponsor_contract(game, club);
        let weekly_commercial =
            (annual_commercial_baseline(&game.world, club) + contract.base_seasonal) / 52;
        let weekly_operations = annual_operations(club) / 52;
        let mut ledger = ClubFinanceLedger::new(season);
        ledger.backfilled = true;
        ledger.player_wages = player_bill.saturating_mul(week_count);
        ledger.staff_wages = staff_bill.saturating_mul(week_count);
        ledger.facility_upkeep = upkeep.saturating_mul(week_count);
        ledger.operations = weekly_operations.saturating_mul(week_count);
        ledger.commercial = weekly_commercial.saturating_mul(week_count);
        let matchday_cost = matchday_cost_per_match(club);
        for fixture in &home_fixtures {
            if let Some(away) = game.world.club(fixture.away_club_id) {
                let (_, gate) = gate_income_for_fixture(club, away, fixture.id, policy);
                ledger.matchday = ledger.matchday.saturating_add(gate);
            }
            ledger.matchday_costs = ledger.matchday_costs.saturating_add(matchday_cost);
        }
        for record in &game.transfer_history {
            if record.season_start_year != season {
                continue;
            }
            if record.to_club_id == club.id {
                ledger.transfer_spend = ledger.transfer_spend.saturating_add(record.fee);
            }
            if record.from_club_id == Some(club.id) {
                ledger.transfer_income = ledger.transfer_income.saturating_add(record.fee);
            }
        }
        if !ledger.is_zero_for_tracking() {
            backfills.push((club.id, ledger));
        }
    }
    for (club_id, ledger) in backfills {
        game.finance.ledgers.insert(club_id, ledger);
    }
    game.finance.ledger_tracking_initialized = true;
}

/// Sanity issues for one season's per-tier P&L. Empty means healthy.
pub fn pnl_sanity_issues(report: &crate::SeasonEconomyReport) -> Vec<String> {
    let mut issues = Vec::new();
    if report.pnl_breakdown.is_empty() {
        issues.push("missing per-tier P&L breakdown".to_string());
        return issues;
    }
    for tier in &report.pnl_breakdown {
        if tier.avg_total_income <= 0 || tier.avg_total_expenditure <= 0 {
            issues.push(format!("tier {} has non-positive P&L totals", tier.tier));
        }
        if tier.avg_operating_margin_ex_transfers < -25_000_000 {
            issues.push(format!(
                "tier {} operating margin is a runaway deficit ({})",
                tier.tier, tier.avg_operating_margin_ex_transfers
            ));
        }
        if tier.median_operating_margin_ex_transfers < 0 {
            issues.push(format!(
                "tier {} median operating margin is negative ({})",
                tier.tier, tier.median_operating_margin_ex_transfers
            ));
        }
        if tier.median_net_cash_change < -50_000_000 {
            issues.push(format!(
                "tier {} median net cash change is a runaway deficit ({})",
                tier.tier, tier.median_net_cash_change
            ));
        }
        if tier.avg_player_wages <= 0 || tier.avg_staff_wages <= 0 || tier.avg_facility_upkeep <= 0
        {
            issues.push(format!(
                "tier {} has a missing wage or upkeep cost",
                tier.tier
            ));
        }
        if tier.avg_operations <= 0 {
            issues.push(format!("tier {} has no operations cost", tier.tier));
        }
        if tier.avg_matchday_costs > tier.avg_matchday.max(1).saturating_mul(3) {
            issues.push(format!(
                "tier {} matchday costs are mis-scaled against matchday income",
                tier.tier
            ));
        }
        if tier.avg_operations > tier.avg_total_expenditure.max(1) / 2 {
            issues.push(format!(
                "tier {} operations dominate the expenditure line",
                tier.tier
            ));
        }
        let ledger_like = [
            tier.avg_matchday,
            tier.avg_commercial,
            tier.avg_broadcast,
            tier.avg_prize_money,
            tier.avg_cup_gates,
            tier.avg_transfers_in,
            tier.avg_player_wages,
            tier.avg_staff_wages,
            tier.avg_facility_upkeep,
            tier.avg_matchday_costs,
            tier.avg_operations,
            tier.avg_board_dividends,
            tier.avg_transfers_out,
            tier.avg_facility_investment,
        ];
        if ledger_like.iter().any(|value| *value < 0) {
            issues.push(format!("tier {} has a negative P&L category", tier.tier));
        }
    }
    issues
}

/// Aggregate one round's worth of club ledgers into a tier P&L row.
pub fn build_tier_pnl(tier: u8, ledgers: &[&ClubFinanceLedger]) -> TierPnlBreakdown {
    let clubs = ledgers.len() as u32;
    let divisor = i64::from(clubs.max(1));
    let average = |value: i64| value / divisor;
    let sum =
        |f: fn(&ClubFinanceLedger) -> i64| -> i64 { ledgers.iter().map(|ledger| f(ledger)).sum() };
    let mut operating_margins: Vec<i64> = ledgers
        .iter()
        .map(|ledger| ledger.operating_margin_ex_transfers())
        .collect();
    operating_margins.sort_unstable();
    let mut net_changes: Vec<i64> = ledgers
        .iter()
        .map(|ledger| ledger.net_cash_change())
        .collect();
    net_changes.sort_unstable();
    let median = |values: &[i64]| -> i64 {
        if values.is_empty() {
            0
        } else {
            values[values.len() / 2]
        }
    };
    TierPnlBreakdown {
        tier,
        clubs,
        avg_matchday: average(sum(|l| l.matchday)),
        avg_commercial: average(sum(|l| l.commercial)),
        avg_broadcast: average(sum(|l| l.broadcast)),
        avg_prize_money: average(sum(|l| l.prize_money)),
        avg_cup_gates: average(sum(|l| l.cup_gates)),
        avg_transfers_in: average(sum(|l| l.transfer_income)),
        avg_total_income: average(sum(ClubFinanceLedger::total_income)),
        avg_player_wages: average(sum(|l| l.player_wages)),
        avg_staff_wages: average(sum(|l| l.staff_wages)),
        avg_facility_upkeep: average(sum(|l| l.facility_upkeep)),
        avg_matchday_costs: average(sum(|l| l.matchday_costs)),
        avg_operations: average(sum(|l| l.operations)),
        avg_board_dividends: average(sum(|l| l.board_dividends)),
        avg_transfers_out: average(sum(|l| l.transfer_spend)),
        avg_facility_investment: average(sum(|l| l.facility_investment)),
        avg_total_expenditure: average(sum(ClubFinanceLedger::total_expenditure)),
        avg_operating_margin_ex_transfers: average(sum(
            ClubFinanceLedger::operating_margin_ex_transfers,
        )),
        median_operating_margin_ex_transfers: median(&operating_margins),
        avg_net_cash_change: average(sum(ClubFinanceLedger::net_cash_change)),
        median_net_cash_change: median(&net_changes),
    }
}

/// Utility used by the ledger and tests: is a league id a real league?
pub fn is_league_id(world: &World, league_id: LeagueId) -> bool {
    world.league(league_id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate_world, WorldGenConfig};

    #[test]
    fn ticket_policy_trades_attendance_against_yield() {
        let world = generate_world(&WorldGenConfig::default());
        let home = world.club(1).expect("club");
        let away = world.club(21).expect("club");
        let low = gate_income_for_fixture(home, away, 42, TicketPricingPolicy::Low);
        let standard = gate_income_for_fixture(home, away, 42, TicketPricingPolicy::Standard);
        let premium = gate_income_for_fixture(home, away, 42, TicketPricingPolicy::Premium);
        assert!(low.0 > standard.0, "low price should fill more seats");
        assert!(
            premium.0 < standard.0,
            "premium price should fill fewer seats"
        );
        assert!(
            premium.1 > standard.1,
            "premium should yield more per attendee"
        );
        assert!(standard.1 > 0);
    }

    #[test]
    fn sponsor_offers_have_three_distinct_shapes() {
        let world = generate_world(&WorldGenConfig::default());
        let club = world.club(1).expect("club");
        let offers = SponsorOffer::from_club(club, 1);
        assert_eq!(offers.len(), 3);
        assert!(offers[0].base_seasonal > offers[1].base_seasonal);
        assert!(offers[0].base_seasonal > offers[2].base_seasonal);
        assert!(offers[1].performance_bonus > 0);
        assert!(offers[2].identity_bonus > 0);
        assert!(offers.iter().all(|offer| (2..=3).contains(&offer.seasons)));
    }

    #[test]
    fn ledger_operating_margin_excludes_transfers_and_capital() {
        let ledger = ClubFinanceLedger {
            matchday: 10,
            commercial: 5,
            transfer_income: 100,
            player_wages: 6,
            transfer_spend: 40,
            facility_investment: 20,
            ..Default::default()
        };
        assert_eq!(ledger.operating_margin_ex_transfers(), 9);
        assert_eq!(ledger.net_cash_change(), 49);
    }
    #[test]
    fn pnl_sanity_flags_negative_median_and_runaway_deficits() {
        let healthy_ledger = ClubFinanceLedger {
            season_start_year: 2025,
            matchday: 8_000_000,
            commercial: 6_000_000,
            broadcast: 12_000_000,
            prize_money: 2_000_000,
            cup_gates: 250_000,
            player_wages: 9_000_000,
            staff_wages: 1_000_000,
            facility_upkeep: 500_000,
            matchday_costs: 1_200_000,
            operations: 2_500_000,
            ..Default::default()
        };
        let tier = build_tier_pnl(1, &[&healthy_ledger]);
        assert!(tier.avg_operating_margin_ex_transfers > 0);
        let mut report = crate::SeasonEconomyReport {
            season_label: "2025/26".to_string(),
            season_start_year: 2025,
            clubs: 20,
            transfers: 0,
            transfers_per_club: 0.0,
            paid_transfers: 0,
            free_signings: 0,
            listed_players: 0,
            listed_moved: 0,
            listed_move_percent: 0.0,
            median_fee: 0,
            p90_fee: 0,
            record_fee: 0,
            median_fee_value_ratio: 0.0,
            p90_fee_value_ratio: 0.0,
            total_spend: 0,
            total_cash: 0,
            spend_to_cash_percent: 0.0,
            balance_min: 0,
            balance_median: 0,
            balance_max: 0,
            tier_balances: Vec::new(),
            negative_clubs: 0,
            wage_utilisation_percent: 0.0,
            squad_min: 0,
            squad_average: 0.0,
            squad_max: 0,
            clubs_under_two_gks: 0,
            clubs_over_four_gks: 0,
            clubs_without_defenders: 0,
            clubs_without_midfielders: 0,
            clubs_without_forwards: 0,
            average_age: 0.0,
            age_21_and_under_percent: 0.0,
            age_22_to_29_percent: 0.0,
            age_30_plus_percent: 0.0,
            tier_moves_up: 0,
            tier_moves_same: 0,
            tier_moves_down: 0,
            ping_pong_transfers: 0,
            top_deals: Vec::new(),
            facility_investment: 0,
            facility_upkeep: 0,
            staff_wage_bill: 0,
            staff_count: 0,
            academy_players: 0,
            average_senior_ability: 0.0,
            max_senior_ability: 0,
            pnl_breakdown: vec![tier],
        };
        assert!(pnl_sanity_issues(&report).is_empty());
        let mut broken = healthy_ledger;
        broken.player_wages = 40_000_000;
        report.pnl_breakdown = vec![build_tier_pnl(2, &[&broken])];
        let issues = pnl_sanity_issues(&report);
        assert!(issues
            .iter()
            .any(|issue| issue.contains("operating margin")));
    }
    #[test]
    fn weekly_ticks_and_home_match_record_the_ledger() {
        let mut game = crate::Game::new(crate::NewGameConfig::default()).expect("new game");
        let user_club_id = game.user_club_id;
        game.advance_days(7).expect("one week");
        let ledger = game
            .finance
            .ledgers
            .get(&user_club_id)
            .cloned()
            .expect("ledger");
        assert!(ledger.player_wages > 0, "player wages must tick weekly");
        assert!(ledger.staff_wages > 0, "staff wages must tick weekly");
        assert!(
            ledger.facility_upkeep > 0,
            "facility upkeep must tick weekly"
        );
        assert!(ledger.operations > 0, "operations must tick weekly");
        assert!(ledger.commercial > 0, "commercial income must tick weekly");

        let fixture = game
            .world
            .fixtures
            .iter()
            .find(|fixture| {
                fixture.season_start_year == game.season_start_year
                    && fixture.competition == crate::FixtureCompetition::League
                    && fixture.home_club_id == user_club_id
                    && fixture.result.is_none()
            })
            .cloned()
            .expect("user home league fixture");
        let days = game.date.days_until(fixture.date);
        game.advance_days(days).expect("advance to home match");
        let ledger = game
            .finance
            .ledgers
            .get(&user_club_id)
            .cloned()
            .expect("ledger");
        assert!(ledger.matchday > 0, "home match must record gate income");
        assert!(
            ledger.matchday_costs > 0,
            "home match must record matchday costs"
        );
    }

    #[test]
    fn legacy_zero_ledger_is_backfilled_on_load() {
        let mut game = crate::Game::new(crate::NewGameConfig::default()).expect("new game");
        game.advance_days(20).expect("advance into season");
        let mut value = serde_json::to_value(&game).expect("serialize game");
        value.as_object_mut().expect("object").remove("finance");
        let mut legacy: crate::Game = serde_json::from_value(value).expect("legacy parse");
        legacy.ensure_support_data();
        let snapshot = club_finance_snapshot(&legacy, legacy.user_club_id).expect("snapshot");
        assert!(snapshot.ledger_backfilled);
        assert!(snapshot.actual.player_wages > 0);
        assert!(snapshot.actual.staff_wages > 0);
        assert!(snapshot.actual.facility_upkeep > 0);
        assert!(snapshot.actual.operations > 0);
        assert!(snapshot.actual.commercial > 0);
    }

    #[test]
    fn rivalry_attendance_bump_is_capped_and_never_touches_gate_income() {
        assert_eq!(apply_rivalry_attendance_bump(10_000, 5_000, None), 5_000);
        let derby = apply_rivalry_attendance_bump(10_000, 5_000, Some(RivalryKind::Derby));
        let rivalry = apply_rivalry_attendance_bump(10_000, 5_000, Some(RivalryKind::Rivalry));
        assert_eq!(derby, 5_600);
        assert_eq!(rivalry, 5_400);
        assert_eq!(
            apply_rivalry_attendance_bump(5_000, 4_950, Some(RivalryKind::Derby)),
            5_000
        );
        let home = crate::Club {
            id: 1,
            nation_id: 1,
            league_id: 1,
            name: "Home".to_string(),
            short_name: "HOM".to_string(),
            reputation: 12,
            balance: 0,
            wage_budget: 1,
            stadium: crate::Stadium {
                name: "Ground".to_string(),
                capacity: 10_000,
            },
            colors: crate::ClubColors {
                primary: crate::Color::rgb(0, 0, 0),
                secondary: crate::Color::rgb(255, 255, 255),
            },
            fanbase_size: 0,
            fan_loyalty: 0,
            badge_shape: Default::default(),
            badge_pattern: Default::default(),
            badge_motif: Default::default(),
            home_kit_pattern: Default::default(),
            away_primary_color: Default::default(),
            away_secondary_color: Default::default(),
            away_kit_pattern: Default::default(),
            badge_established: None,
            badge_text: None,
            identity: None,
            captain_id: None,
            vice_captain_id: None,
            iconic_numbers: Vec::new(),
            charter: None,
        };
        let away = crate::Club {
            id: 2,
            ..home.clone()
        };
        let (attendance, gate) =
            gate_income_for_fixture(&home, &away, 7, TicketPricingPolicy::Standard);
        assert_eq!(
            attendance,
            attendance_for_fixture(&home, &away, 7, TicketPricingPolicy::Standard)
        );
        let (_, normalised_gate) = match_gate_income_for_fixture(
            &home,
            &away,
            7,
            AttendanceContext {
                policy: TicketPricingPolicy::Standard,
                ..AttendanceContext::default()
            },
        );
        assert_eq!(gate, normalised_gate);
    }
    #[test]
    fn neutral_attendances_fill_most_of_the_stadium() {
        let world = generate_world(&WorldGenConfig::default());
        let mut fill_total = 0.0;
        let mut counted = 0;
        for home in &world.clubs {
            let Some(away) = world
                .clubs
                .iter()
                .filter(|club| club.league_id == home.league_id && club.id != home.id)
                .min_by_key(|club| club.id)
            else {
                continue;
            };
            let attendance = attendance_for_fixture(home, away, 7, TicketPricingPolicy::Standard);
            let fill = f64::from(attendance) / f64::from(home.stadium.capacity);
            assert!(
                fill >= 0.70,
                "{} only filled {:.1}%",
                home.name,
                fill * 100.0
            );
            fill_total += fill;
            counted += 1;
        }
        assert!(counted > 0);
        let average_fill = fill_total / f64::from(counted);
        assert!(
            average_fill >= 0.80,
            "average neutral fill was only {:.1}%",
            average_fill * 100.0
        );
    }

    #[test]
    fn generated_and_legacy_clubs_receive_fanbase_fields() {
        let world = generate_world(&WorldGenConfig::default());
        for club in &world.clubs {
            assert!(club.fanbase_size > 0, "{} has no fanbase", club.name);
            assert!(
                (1..=20).contains(&club.fan_loyalty),
                "{} loyalty {}",
                club.name,
                club.fan_loyalty
            );
        }
        let mut legacy = world.clone();
        let target = legacy.clubs[0].clone();
        let preserved = legacy.clubs[1].clone();
        legacy.clubs[0].fanbase_size = 0;
        legacy.clubs[0].fan_loyalty = 0;
        legacy.clubs[1].fanbase_size = 12_345;
        legacy.clubs[1].fan_loyalty = 17;
        backfill_world_fanbases(&mut legacy);
        let tier = legacy
            .league(legacy.clubs[0].league_id)
            .map(|league| league.tier)
            .unwrap_or(2);
        assert_eq!(
            legacy.clubs[0].fanbase_size,
            seed_fanbase_size(target.reputation, tier, target.stadium.capacity, target.id)
        );
        assert_eq!(
            legacy.clubs[0].fan_loyalty,
            seed_fan_loyalty(target.id, target.reputation)
        );
        assert_eq!(legacy.clubs[1].fanbase_size, 12_345);
        assert_eq!(legacy.clubs[1].fan_loyalty, 17);
        let _ = preserved;
    }

    #[test]
    fn attendance_responds_to_form_loyalty_opponents_stakes_and_pricing() {
        let world = generate_world(&WorldGenConfig::default());
        let mut home = world
            .clubs
            .iter()
            .min_by_key(|club| club.reputation)
            .expect("club")
            .clone();
        home.stadium.capacity = 20_000;
        home.fanbase_size = 10_000;
        home.fan_loyalty = 10;
        let mut away = world.clubs[0].clone();
        away.reputation = 8;
        let neutral = AttendanceContext::default();
        let good = AttendanceContext {
            performance: 0.8,
            ..neutral
        };
        let poor = AttendanceContext {
            performance: -0.8,
            ..neutral
        };
        let neutral_attendance = match_attendance_for_fixture(&home, &away, 7, neutral);
        let good_attendance = match_attendance_for_fixture(&home, &away, 7, good);
        let poor_attendance = match_attendance_for_fixture(&home, &away, 7, poor);
        assert!(good_attendance > neutral_attendance);
        assert!(poor_attendance < neutral_attendance);

        let mut loyal = home.clone();
        loyal.fan_loyalty = 20;
        let mut fickle = home.clone();
        fickle.fan_loyalty = 1;
        assert!(
            form_position_attendance_multiplier(20, -1.0)
                > form_position_attendance_multiplier(1, -1.0)
        );
        assert!(
            match_attendance_for_fixture(&loyal, &away, 7, poor)
                > match_attendance_for_fixture(&fickle, &away, 7, poor)
        );

        let mut big_away = away.clone();
        big_away.reputation = 20;
        let mut small_away = away.clone();
        small_away.reputation = 2;
        assert!(
            match_attendance_for_fixture(&home, &big_away, 7, neutral)
                > match_attendance_for_fixture(&home, &small_away, 7, neutral)
        );

        let stakes = AttendanceContext {
            stakes_multiplier: 1.2,
            ..neutral
        };
        assert!(match_attendance_for_fixture(&home, &away, 7, stakes) > neutral_attendance);

        let low = match_attendance_for_fixture(
            &home,
            &away,
            7,
            AttendanceContext {
                policy: TicketPricingPolicy::Low,
                ..neutral
            },
        );
        let premium = match_attendance_for_fixture(
            &home,
            &away,
            7,
            AttendanceContext {
                policy: TicketPricingPolicy::Premium,
                ..neutral
            },
        );
        assert!(low > neutral_attendance);
        assert!(premium < neutral_attendance);

        let mut full = home.clone();
        full.stadium.capacity = 100;
        full.fanbase_size = 100_000;
        assert!(match_attendance_for_fixture(&full, &away, 7, good) <= full.stadium.capacity);

        let neutral_gate = match_gate_income_for_fixture(&home, &away, 7, neutral).1;
        let good_gate = match_gate_income_for_fixture(&home, &away, 7, good).1;
        let poor_gate = match_gate_income_for_fixture(&home, &away, 7, poor).1;
        let stakes_gate = match_gate_income_for_fixture(&home, &away, 7, stakes).1;
        assert!(good_gate > neutral_gate);
        assert!(poor_gate < neutral_gate);
        assert!(stakes_gate > neutral_gate);
    }

    #[test]
    fn fanbase_gate_receipts_stay_normalised_near_the_legacy_baseline() {
        let world = generate_world(&WorldGenConfig::default());
        let mut new_total: i64 = 0;
        let mut legacy_total: i64 = 0;
        for fixture in world.fixtures.iter().filter(|fixture| fixture.is_league()) {
            let Some(home) = world.club(fixture.home_club_id) else {
                continue;
            };
            let Some(away) = world.club(fixture.away_club_id) else {
                continue;
            };
            let (_, gate) =
                gate_income_for_fixture(home, away, fixture.id, TicketPricingPolicy::Standard);
            new_total = new_total.saturating_add(gate);
            let fill = (45.0 + f64::from(home.reputation) * 1.8 + f64::from(away.reputation) * 0.5)
                .clamp(28.0, 100.0);
            let hash = u64::from(fixture.id).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
            let jitter = (hash % 9) as i64 - 4;
            let fill = (fill.round() as i64 + jitter).clamp(28, 100) as u32;
            let attendance = (u64::from(home.stadium.capacity) * u64::from(fill) / 100)
                .min(u64::from(home.stadium.capacity)) as u32;
            let legacy_gate =
                i64::from(attendance) * ticket_price(home, TicketPricingPolicy::Standard);
            legacy_total = legacy_total.saturating_add(legacy_gate);
        }
        assert!(legacy_total > 0);
        let ratio = new_total as f64 / legacy_total as f64;
        assert!(
            (0.93..=1.07).contains(&ratio),
            "normalised gate ratio drifted to {ratio:.3}"
        );
    }
}
