//! Transfer values, contract demands, and season economy reporting.
//!
//! The market is intentionally legible. A player's value is a deterministic
//! function of current ability, age, and remaining potential; a contract demand
//! combines the player's current wage, squad role, and the buying club's
//! reputation. Nothing here knows about Tauri, SQLite, or the match engine.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{Position, PositionGroup};
use crate::personality::PlayerTrait;
use crate::{Club, ClubId, GameDate, LeagueId, Player, PlayerId, World};

/// Transfer windows: the summer window and the January window.
pub fn in_transfer_window(date: GameDate) -> bool {
    matches!(date.month(), 7 | 8 | 1)
}

/// True on the final day of a transfer window (31 August or 31 January).
pub fn transfer_deadline_day(date: GameDate) -> bool {
    in_transfer_window(date) && !in_transfer_window(date.add_days(1))
}

/// The four active beats of deadline day plus the 23:00 close.
pub const DEADLINE_CLOSED_BEAT: u8 = 4;
pub const DEADLINE_BEATS: u8 = 4;

pub fn deadline_time_label(beat: u8) -> &'static str {
    match beat {
        0 => "09:00",
        1 => "14:00",
        2 => "19:00",
        3 => "22:00",
        _ => "23:00",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadlineFeedKind {
    Transfer,
    PanicBid,
    Bargain,
    WindowClosed,
}

impl DeadlineFeedKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Transfer => "transfer",
            Self::PanicBid => "panic_bid",
            Self::Bargain => "bargain",
            Self::WindowClosed => "window_closed",
        }
    }
}

/// One headline in the deadline-day feed. Optional ids become clickable links
/// in the Transfer Centre while the string fields keep the feed readable in
/// tests and older saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadlineFeedEntry {
    pub beat: u8,
    pub kind: DeadlineFeedKind,
    pub headline: String,
    pub detail: String,
    pub player_id: Option<PlayerId>,
    pub player_name: Option<String>,
    pub from_club_id: Option<ClubId>,
    pub from_club_name: Option<String>,
    pub to_club_id: Option<ClubId>,
    pub to_club_name: Option<String>,
    pub fee: i64,
    pub value: Option<i64>,
    pub discount_percent: Option<u8>,
}

/// Live deadline-day state for the current window close. Beats run 09:00,
/// 14:00, 19:00, 22:00 and then 23:00 when the window shuts (`beat == 4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadlineDayState {
    pub date: GameDate,
    pub beat: u8,
    #[serde(default)]
    pub feed: Vec<DeadlineFeedEntry>,
    /// Players whose completed deadline-day transfers have been surfaced.
    #[serde(default)]
    pub revealed_transfers: BTreeSet<PlayerId>,
    /// Players already offered as last-minute bargains, with discount percent.
    #[serde(default)]
    pub bargains: BTreeMap<PlayerId, u8>,
}

impl DeadlineDayState {
    pub fn new(date: GameDate) -> Self {
        Self {
            date,
            beat: 0,
            feed: Vec::new(),
            revealed_transfers: BTreeSet::new(),
            bargains: BTreeMap::new(),
        }
    }

    pub fn is_closed(&self) -> bool {
        self.beat >= DEADLINE_CLOSED_BEAT
    }

    pub fn time_label(&self) -> &'static str {
        deadline_time_label(self.beat)
    }

    pub fn status_label(&self) -> &'static str {
        if self.is_closed() {
            "Window closed"
        } else {
            "Window open"
        }
    }
}

/// The role promised in a contract. It is a single-screen choice, not a
/// negotiation mini-game: more responsibility costs more money.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SquadRole {
    KeyPlayer,
    FirstTeam,
    Rotation,
    Backup,
    Prospect,
}

impl SquadRole {
    pub const ALL: [Self; 5] = [
        Self::KeyPlayer,
        Self::FirstTeam,
        Self::Rotation,
        Self::Backup,
        Self::Prospect,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::KeyPlayer => "Key player",
            Self::FirstTeam => "First team",
            Self::Rotation => "Rotation",
            Self::Backup => "Backup",
            Self::Prospect => "Prospect",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::KeyPlayer => "key_player",
            Self::FirstTeam => "first_team",
            Self::Rotation => "rotation",
            Self::Backup => "backup",
            Self::Prospect => "prospect",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "key_player" => Some(Self::KeyPlayer),
            "first_team" => Some(Self::FirstTeam),
            "rotation" => Some(Self::Rotation),
            "backup" => Some(Self::Backup),
            "prospect" => Some(Self::Prospect),
            _ => None,
        }
    }

    /// Wage multiplier. A key player can cost 35% more than a rotation player.
    pub fn wage_factor(self) -> f64 {
        match self {
            Self::KeyPlayer => 1.35,
            Self::FirstTeam => 1.15,
            Self::Rotation => 1.0,
            Self::Backup => 0.85,
            Self::Prospect => 0.72,
        }
    }
}

/// A player's market value in whole currency units.
///
/// The formula is deliberately deterministic and explainable: ability squared,
/// an age curve that peaks at 24–27, and a modest premium for remaining
/// potential. It never reads club cash, so fees cannot inflate based on a
/// club's bank balance alone.
pub fn player_value(player: &Player) -> i64 {
    let ability = f64::from(player.hidden.current_ability.max(40));
    let potential = f64::from(player.hidden.potential.max(player.hidden.current_ability));

    let age_factor = match player.age {
        0..=20 => 1.15,
        21..=23 => 1.25,
        24..=28 => 1.0,
        29..=31 => 0.72,
        32..=34 => 0.45,
        _ => 0.25,
    };
    let potential_factor = 1.0 + (potential - ability).max(0.0) / 420.0;
    let position_factor = match player.position {
        Position::Striker => 1.25,
        Position::AttackingMidfielder => 1.20,
        Position::LeftWing | Position::RightWing => 1.18,
        Position::CentreMidfielder => 1.05,
        Position::DefensiveMidfielder | Position::CentreBack => 1.00,
        Position::LeftBack | Position::RightBack => 0.95,
        Position::Goalkeeper => 0.90,
    };
    let raw = ability * ability * 480.0 * age_factor * potential_factor * position_factor;
    round_to_5k(raw.max(20_000.0))
}

fn round_to_5k(value: f64) -> i64 {
    ((value / 5_000.0).round() as i64) * 5_000
}

/// What a player expects to earn at a given club in a given role.
///
/// Current wages anchor the demand, which keeps AI moves financially plausible.
/// The club's reputation adjusts it so the same player is cheaper for a smaller
/// club, and the role multiplier gives the contract screen real weight.
pub fn contract_demand(player: &Player, club: &Club, role: SquadRole) -> u32 {
    let value_anchor = player_value(player) as f64 / 900.0;
    let base = f64::from(player.wage).max(value_anchor).max(500.0);
    let reputation_factor = 0.80 + f64::from(club.reputation) / 50.0;
    let mercenary = if player.has_trait(PlayerTrait::Mercenary) {
        1.08
    } else {
        1.0
    };
    let demand = base * role.wage_factor() * reputation_factor * mercenary;
    demand.round().clamp(500.0, 250_000.0) as u32
}

/// Broad quality bands for a club, derived from its reputation.
///
/// Top clubs can sign 150+ ability players; lower-tier clubs should be shopping
/// for 90–125 ability players and free agents, not hoarding superstars.
pub fn ability_ceiling(club: &Club) -> u8 {
    (70 + u16::from(club.reputation) * 6).min(200) as u8
}

pub fn ability_floor(club: &Club) -> u8 {
    (35 + u16::from(club.reputation) * 2).min(140) as u8
}

/// A club's squad shape at a glance, used by AI squad building and the soak
/// diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SquadShape {
    pub club_id: ClubId,
    pub size: u32,
    pub goalkeepers: u32,
    pub defenders: u32,
    pub midfielders: u32,
    pub forwards: u32,
    pub wage_bill: u32,
    pub average_ability: u16,
    pub average_age: u16,
    pub oldest: u8,
}

impl SquadShape {
    pub fn from_world(world: &World, club_id: ClubId) -> Self {
        let mut shape = Self {
            club_id,
            size: 0,
            goalkeepers: 0,
            defenders: 0,
            midfielders: 0,
            forwards: 0,
            wage_bill: 0,
            average_ability: 0,
            average_age: 0,
            oldest: 0,
        };
        let mut ability_sum = 0u32;
        let mut age_sum = 0u32;
        for player in world.senior_players_of_club(club_id) {
            shape.size += 1;
            shape.wage_bill = shape.wage_bill.saturating_add(player.wage);
            ability_sum += u32::from(player.hidden.current_ability);
            age_sum += u32::from(player.age);
            shape.oldest = shape.oldest.max(player.age);
            match player.position.group() {
                PositionGroup::Goalkeeper => shape.goalkeepers += 1,
                PositionGroup::Defence => shape.defenders += 1,
                PositionGroup::Midfield => shape.midfielders += 1,
                PositionGroup::Attack => shape.forwards += 1,
            }
        }
        if shape.size > 0 {
            shape.average_ability = ability_sum.checked_div(shape.size).unwrap_or(0) as u16;
            shape.average_age = age_sum.checked_div(shape.size).unwrap_or(0) as u16;
        }
        shape
    }

    pub fn count_for_group(&self, group: PositionGroup) -> u32 {
        match group {
            PositionGroup::Goalkeeper => self.goalkeepers,
            PositionGroup::Defence => self.defenders,
            PositionGroup::Midfield => self.midfielders,
            PositionGroup::Attack => self.forwards,
        }
    }

    /// The minimum group count an AI club refuses to drop below.
    pub fn minimum_for_group(group: PositionGroup) -> u32 {
        match group {
            PositionGroup::Goalkeeper => 2,
            PositionGroup::Defence => 6,
            PositionGroup::Midfield => 6,
            PositionGroup::Attack => 3,
        }
    }

    /// Above this, another signing is hoarding rather than squad building.
    pub fn maximum_for_group(group: PositionGroup) -> u32 {
        match group {
            PositionGroup::Goalkeeper => 4,
            PositionGroup::Defence => 10,
            PositionGroup::Midfield => 9,
            PositionGroup::Attack => 7,
        }
    }
}

/// Why a player moved. Free-agent signings have no selling club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferKind {
    Paid,
    Free,
}

impl TransferKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Paid => "Paid",
            Self::Free => "Free agent",
        }
    }
}

/// One completed transfer. Kept forever so churn and inflation can be audited
/// across a ten-season save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferRecord {
    pub player_id: PlayerId,
    pub player_name: String,
    pub age: u8,
    pub position: Position,
    pub current_ability: u8,
    pub season_start_year: u16,
    pub date: GameDate,
    pub from_club_id: Option<ClubId>,
    pub from_club_name: String,
    pub from_tier: Option<u8>,
    pub to_club_id: ClubId,
    pub to_club_name: String,
    pub to_tier: u8,
    pub fee: i64,
    pub value: i64,
    pub kind: TransferKind,
    pub was_listed: bool,
}

impl TransferRecord {
    pub fn fee_value_ratio(&self) -> f64 {
        if self.value <= 0 {
            0.0
        } else {
            self.fee as f64 / self.value as f64
        }
    }

    pub fn deal_line(&self) -> DealLine {
        DealLine {
            player_name: self.player_name.clone(),
            age: self.age,
            position: self.position,
            current_ability: self.current_ability,
            from_club_name: self.from_club_name.clone(),
            to_club_name: self.to_club_name.clone(),
            fee: self.fee,
            value: self.value,
        }
    }
}

/// A compact headline deal for the CLI and season review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DealLine {
    pub player_name: String,
    pub age: u8,
    pub position: Position,
    pub current_ability: u8,
    pub from_club_name: String,
    pub to_club_name: String,
    pub fee: i64,
    pub value: i64,
}

/// Balance distribution for one division tier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TierBalance {
    pub tier: u8,
    pub clubs: u32,
    pub min: i64,
    pub median: i64,
    pub max: i64,
}

/// End-of-season transfer and economy snapshot.
///
/// This is captured before promotion/relegation and before next season's
/// revenue, so a season's report always describes the season that just ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeasonEconomyReport {
    pub season_label: String,
    pub season_start_year: u16,
    pub clubs: u32,
    pub transfers: u32,
    pub transfers_per_club: f64,
    pub paid_transfers: u32,
    pub free_signings: u32,
    pub listed_players: u32,
    pub listed_moved: u32,
    pub listed_move_percent: f64,
    pub median_fee: i64,
    pub p90_fee: i64,
    pub record_fee: i64,
    pub median_fee_value_ratio: f64,
    pub p90_fee_value_ratio: f64,
    pub total_spend: i64,
    pub total_cash: i64,
    pub spend_to_cash_percent: f64,
    pub balance_min: i64,
    pub balance_median: i64,
    pub balance_max: i64,
    pub tier_balances: Vec<TierBalance>,
    pub negative_clubs: u32,
    pub wage_utilisation_percent: f64,
    pub squad_min: u32,
    pub squad_average: f64,
    pub squad_max: u32,
    pub clubs_under_two_gks: u32,
    pub clubs_over_four_gks: u32,
    pub clubs_without_defenders: u32,
    pub clubs_without_midfielders: u32,
    pub clubs_without_forwards: u32,
    pub average_age: f64,
    pub age_21_and_under_percent: f64,
    pub age_22_to_29_percent: f64,
    pub age_30_plus_percent: f64,
    pub tier_moves_up: u32,
    pub tier_moves_same: u32,
    pub tier_moves_down: u32,
    pub ping_pong_transfers: u32,
    pub top_deals: Vec<DealLine>,
    /// Facility construction cash committed during the season (AI and user).
    #[serde(default)]
    pub facility_investment: i64,
    /// Weekly facility upkeep accumulated through the season.
    #[serde(default)]
    pub facility_upkeep: i64,
    /// Current weekly staff wage bill across every club at snapshot time.
    #[serde(default)]
    pub staff_wage_bill: i64,
    #[serde(default)]
    pub staff_count: u32,
    #[serde(default)]
    pub academy_players: u32,
    /// Senior-player current ability average, used to spot attribute inflation.
    #[serde(default)]
    pub average_senior_ability: f64,
    #[serde(default)]
    pub max_senior_ability: u8,
    /// Average full-season income and expenditure per club, grouped by tier.
    #[serde(default)]
    pub pnl_breakdown: Vec<crate::finance::TierPnlBreakdown>,
}

impl SeasonEconomyReport {
    pub fn listed_move_ratio(&self) -> f64 {
        if self.listed_players == 0 {
            0.0
        } else {
            f64::from(self.listed_moved) / f64::from(self.listed_players)
        }
    }
}

/// A league-season award winner.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AwardWinner {
    pub id: u32,
    pub name: String,
    pub club_name: String,
    pub detail: String,
    /// Goals for the Golden Boot and Player of the Season. Zero for managers.
    #[serde(default)]
    pub goals: u16,
}

/// The three headline awards for a completed season.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonAwards {
    pub golden_boot: Option<AwardWinner>,
    pub player_of_season: Option<AwardWinner>,
    pub manager_of_season: Option<AwardWinner>,
}

/// Percentile for sorted integer values. `p` is in `0.0..=1.0`.
pub fn percentile_i64(values: &[i64], p: f64) -> i64 {
    if values.is_empty() {
        return 0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let index = ((sorted.len() - 1) as f64 * p.clamp(0.0, 1.0)).floor() as usize;
    sorted[index]
}

/// Percentile for sorted floating values. `p` is in `0.0..=1.0`.
pub fn percentile_f64(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|first, second| {
        first
            .partial_cmp(second)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let index = ((sorted.len() - 1) as f64 * p.clamp(0.0, 1.0)).floor() as usize;
    sorted[index]
}

/// Sum wages by club, used by weekly payroll and wage utilisation.
pub fn wage_bills(world: &World) -> BTreeMap<ClubId, u32> {
    let mut bills = BTreeMap::new();
    for player in &world.players {
        if let Some(club_id) = player.club_id {
            *bills.entry(club_id).or_insert(0) += player.wage;
        }
    }
    bills
}

/// League tier of a club, if the league still exists.
pub fn club_tier(world: &World, club_id: ClubId) -> Option<u8> {
    let club = world.club(club_id)?;
    world.league(club.league_id).map(|league| league.tier)
}

/// The user-facing short name for a player's current club.
pub fn club_label(world: &World, club_id: Option<ClubId>) -> String {
    club_id
        .and_then(|club_id| world.club(club_id))
        .map_or_else(|| "Free agent".to_string(), |club| club.name.clone())
}

/// Hard cap on simultaneous incoming loans at one club. Stops the market from
/// turning into a loan farm while still allowing a realistic matchday squad.
pub const MAX_INCOMING_LOANS_PER_CLUB: u32 = 4;

/// Legal weekly wage-share choices for a loan.
pub const LOAN_WAGE_SHARE_OPTIONS: [u8; 3] = [50, 75, 100];

/// Legal sell-on percentages for a transfer.
pub const SELL_ON_OPTIONS: [u8; 5] = [0, 10, 15, 20, 25];

/// A temporary move. The parent club keeps the registration while the
/// borrowing club uses the player as part of its active senior squad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoanAgreement {
    pub player_id: PlayerId,
    pub parent_club_id: ClubId,
    pub borrowing_club_id: ClubId,
    /// Borrowing club's share of the weekly wage: 50, 75, or 100 percent.
    pub wage_share_pct: u8,
    /// Optional pre-agreed permanent fee the borrowing club may trigger.
    pub optional_buy_fee: Option<i64>,
    pub end_date: GameDate,
    pub can_recall: bool,
}

/// An AI offer to take a managed club's loan-listed player for a season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoanOffer {
    pub id: u64,
    pub player_id: PlayerId,
    pub from_club_id: ClubId,
    pub to_club_id: ClubId,
    pub wage_share_pct: u8,
    pub optional_buy_fee: Option<i64>,
    pub can_recall: bool,
    pub playing_time: SquadRole,
    pub received_on: GameDate,
    pub expires_on: GameDate,
}

impl LoanOffer {
    pub fn is_active_on(&self, date: GameDate) -> bool {
        self.expires_on >= date
    }
}

/// A Bosman move agreed during the final six months of a contract. It is
/// executed on the summer rollover with no transfer fee.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTransfer {
    pub player_id: PlayerId,
    pub from_club_id: ClubId,
    pub to_club_id: ClubId,
    pub wage: u32,
    pub contract_years: u8,
    pub squad_role: SquadRole,
    pub release_clause: Option<i64>,
    pub effective_date: GameDate,
}

/// The release-clause multiplier a demanding target insists on. Kept between
/// 1.4x and 2.2x market value so clauses are expensive but not absurd.
pub fn release_clause_multiplier(player_id: PlayerId) -> f64 {
    1.4 + f64::from(player_id % 9) * 0.1
}

/// The release clause a club would need to offer to satisfy a reluctant star.
pub fn required_release_clause(player: &Player) -> i64 {
    round_to_5k(player_value(player) as f64 * release_clause_multiplier(player.id))
}

/// Value of a sell-on promise to the selling club. A higher sell-on percentage
/// lets the buying club shade the upfront cash fee down slightly.
pub fn sell_on_fee_credit(fee: i64, sell_on_pct: u8) -> i64 {
    let pct = u64::from(sell_on_pct.min(25));
    (fee as u128 * pct as u128 * 35 / 10_000).min(i64::MAX as u128) as i64
}

/// True when a contract expires inside the next six calendar months, which is
/// the Bosman pre-contract window.
pub fn within_six_months(expiry: GameDate, date: GameDate) -> bool {
    if expiry <= date {
        return true;
    }
    let mut year = date.year();
    let mut month = date.month() + 6;
    if month > 12 {
        month -= 12;
        year = year.saturating_add(1);
    }
    let mut day = date.day();
    let limit = loop {
        if let Ok(limit) = GameDate::new(year, month, day) {
            break limit;
        }
        if day <= 1 {
            break expiry;
        }
        day -= 1;
    };
    expiry <= limit
}

/// League ids in one nation, lowest tier first.
pub fn nation_leagues(world: &World, nation_id: u32) -> Vec<LeagueId> {
    let mut leagues: Vec<LeagueId> = world
        .leagues
        .iter()
        .filter(|league| league.nation_id == nation_id)
        .map(|league| league.id)
        .collect();
    leagues.sort_by_key(|league_id| {
        world
            .league(*league_id)
            .map_or(u8::MAX, |league| league.tier)
    });
    leagues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate_world, WorldGenConfig};

    fn world() -> World {
        generate_world(&WorldGenConfig::default())
    }

    #[test]
    fn values_are_deterministic_and_age_aware() {
        let world = world();
        let mut young = world.players[0].clone();
        young.age = 19;
        young.hidden.current_ability = 100;
        young.hidden.potential = 160;
        let mut peak = young.clone();
        peak.age = 25;
        let mut old = young.clone();
        old.age = 34;
        old.hidden.potential = 100;

        assert!(player_value(&peak) > player_value(&old));
        assert!(player_value(&young) > 0);
        assert_eq!(player_value(&young), player_value(&young));
    }

    #[test]
    fn attackers_carry_a_modest_value_premium_over_defenders() {
        let world = world();
        let mut attacker = world.players[0].clone();
        attacker.position = crate::Position::Striker;
        let mut defender = attacker.clone();
        defender.position = crate::Position::CentreBack;
        let mut goalkeeper = attacker.clone();
        goalkeeper.position = crate::Position::Goalkeeper;
        assert!(player_value(&attacker) > player_value(&defender));
        assert!(player_value(&defender) > player_value(&goalkeeper));
    }

    #[test]
    fn role_and_reputation_change_contract_demand() {
        let world = world();
        let player = &world.players[0];
        let big = world
            .clubs
            .iter()
            .max_by_key(|club| club.reputation)
            .unwrap();
        let small = world
            .clubs
            .iter()
            .min_by_key(|club| club.reputation)
            .unwrap();
        let key = contract_demand(player, big, SquadRole::KeyPlayer);
        let backup = contract_demand(player, big, SquadRole::Backup);
        assert!(key > backup);
        assert!(key >= contract_demand(player, small, SquadRole::KeyPlayer));
    }

    #[test]
    fn percentiles_are_sorted_and_bounded() {
        let values = [30, 10, 20, 40];
        assert_eq!(percentile_i64(&values, 0.0), 10);
        assert_eq!(percentile_i64(&values, 1.0), 40);
        assert_eq!(percentile_i64(&values, 0.5), 20);
        assert!((percentile_f64(&[1.0, 3.0, 2.0], 0.5) - 2.0).abs() < f64::EPSILON);
    }
}
