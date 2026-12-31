//! Scouting network assignments and structured reports.
//!
//! The scouting loop is deliberately lightweight: each hired scout covers one
//! active focus, evaluates matching players over time, and files a compact
//! report with narrowed ranges, a potential band, pros/cons, and a grade. No
//! micromanagement beyond choosing the focus.

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, PositionGroup};
use crate::identity::{evaluate_identity_fit, ClubIdentity, IdentityFitTier};
use crate::market::{ability_ceiling, ability_floor, contract_demand, player_value, SquadRole};
use crate::operations::{Staff, StaffId};
use crate::{Club, GameDate, LeagueId, NationId, Player, PlayerId, World};

/// Days before a contract expiry that counts as "expiring soon" for filters
/// and report bullets.
pub const EXPIRING_CONTRACT_DAYS: u32 = 183;

/// Broad scouting target group. Mirrors the search screen's group filters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoutingPositionGroup {
    #[default]
    Any,
    Gk,
    Def,
    Mid,
    Att,
}

impl ScoutingPositionGroup {
    pub const ALL: [Self; 5] = [Self::Any, Self::Gk, Self::Def, Self::Mid, Self::Att];
    /// Short-code aliases for callers that mirror the UI filter labels.
    pub const GK: Self = Self::Gk;
    pub const DEF: Self = Self::Def;
    pub const MID: Self = Self::Mid;
    pub const ATT: Self = Self::Att;

    pub fn code(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Gk => "gk",
            Self::Def => "def",
            Self::Mid => "mid",
            Self::Att => "att",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "any" => Some(Self::Any),
            "gk" => Some(Self::Gk),
            "def" => Some(Self::Def),
            "mid" => Some(Self::Mid),
            "att" => Some(Self::Att),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any position",
            Self::Gk => "Goalkeeper",
            Self::Def => "Defence",
            Self::Mid => "Midfield",
            Self::Att => "Attack",
        }
    }

    pub fn matches(self, group: PositionGroup) -> bool {
        match self {
            Self::Any => true,
            Self::Gk => group == PositionGroup::Goalkeeper,
            Self::Def => group == PositionGroup::Defence,
            Self::Mid => group == PositionGroup::Midfield,
            Self::Att => group == PositionGroup::Attack,
        }
    }
}

/// Age focus for an assignment.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScoutingAgeBracket {
    #[default]
    Any,
    Wonderkids,
    Prime,
    Experienced,
}

impl ScoutingAgeBracket {
    pub const ALL: [Self; 4] = [Self::Any, Self::Wonderkids, Self::Prime, Self::Experienced];

    pub fn code(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Wonderkids => "wonderkids",
            Self::Prime => "prime",
            Self::Experienced => "experienced",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "any" => Some(Self::Any),
            "wonderkids" => Some(Self::Wonderkids),
            "prime" => Some(Self::Prime),
            "experienced" => Some(Self::Experienced),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any age",
            Self::Wonderkids => "Wonderkids (U21)",
            Self::Prime => "Prime (21-28)",
            Self::Experienced => "Experienced (29+)",
        }
    }

    pub fn matches(self, age: u8) -> bool {
        match self {
            Self::Any => true,
            Self::Wonderkids => age <= 20,
            Self::Prime => (21..=28).contains(&age),
            Self::Experienced => age >= 29,
        }
    }
}

/// The persistent focus attached to one hired scout. A paused assignment keeps
/// its filters and resumes where it left off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoutingAssignment {
    pub scout_id: StaffId,
    #[serde(default)]
    pub target_nation: Option<NationId>,
    #[serde(default)]
    pub target_league: Option<LeagueId>,
    #[serde(default)]
    pub position_group: ScoutingPositionGroup,
    #[serde(default)]
    pub age_bracket: ScoutingAgeBracket,
    #[serde(default)]
    pub expiring_contracts_only: bool,
    #[serde(default)]
    pub fits_club_identity_only: bool,
    #[serde(default)]
    pub paused: bool,
    /// Days until the next report lands.
    #[serde(default)]
    pub days_until_evaluation: u16,
    #[serde(default)]
    pub last_evaluated_on: Option<GameDate>,
    #[serde(default)]
    pub reports_filed: u32,
}

impl ScoutingAssignment {
    pub fn new(scout_id: StaffId) -> Self {
        Self {
            scout_id,
            target_nation: None,
            target_league: None,
            position_group: ScoutingPositionGroup::Any,
            age_bracket: ScoutingAgeBracket::Any,
            expiring_contracts_only: false,
            fits_club_identity_only: false,
            paused: false,
            days_until_evaluation: 0,
            last_evaluated_on: None,
            reports_filed: 0,
        }
    }

    /// True when the editable focus fields match (ignoring pause state and
    /// progress counters).
    pub fn same_focus(&self, other: &Self) -> bool {
        self.target_nation == other.target_nation
            && self.target_league == other.target_league
            && self.position_group == other.position_group
            && self.age_bracket == other.age_bracket
            && self.expiring_contracts_only == other.expiring_contracts_only
            && self.fits_club_identity_only == other.fits_club_identity_only
    }

    /// True when the scout is actively looking in their home region.
    pub fn targets_scout_region(&self, scout: &Staff, world: &World) -> bool {
        let Some(specialty) = scout.region_specialty else {
            return false;
        };
        if self.target_nation == Some(specialty) {
            return true;
        }
        self.target_league
            .and_then(|league_id| world.league(league_id))
            .is_some_and(|league| league.nation_id == specialty)
    }

    /// Whether a player passes every active filter. Local/own-club exclusion is
    /// handled by the career loop.
    pub fn matches_player(
        &self,
        player: &Player,
        world: &World,
        date: GameDate,
        identity: &ClubIdentity,
    ) -> bool {
        if !self.position_group.matches(player.position.group()) {
            return false;
        }
        if !self.age_bracket.matches(player.age) {
            return false;
        }
        if self.expiring_contracts_only && !contract_expires_soon(player, date) {
            return false;
        }
        if let Some(nation_id) = self.target_nation {
            if player.nation_id != nation_id {
                return false;
            }
        }
        if let Some(league_id) = self.target_league {
            let Some(club_id) = player.club_id else {
                return false;
            };
            let Some(club) = world.club(club_id) else {
                return false;
            };
            if club.league_id != league_id {
                return false;
            }
        }
        if self.fits_club_identity_only
            && evaluate_identity_fit(player, identity).tier == IdentityFitTier::Neutral
        {
            return false;
        }
        true
    }
}

/// Qualitative potential read. The wording stays useful rather than leaking
/// exact hidden numbers, while high judging potential keeps the band accurate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PotentialBand {
    DepthOption,
    SquadRotation,
    SolidTier2Starter,
    LeadingTier2Potential,
    SolidTier1Starter,
    LeadingTier1Potential,
    GenerationalTalent,
}

impl PotentialBand {
    pub const ALL: [Self; 7] = [
        Self::DepthOption,
        Self::SquadRotation,
        Self::SolidTier2Starter,
        Self::LeadingTier2Potential,
        Self::SolidTier1Starter,
        Self::LeadingTier1Potential,
        Self::GenerationalTalent,
    ];

    pub fn from_potential(potential: u8) -> Self {
        match potential {
            185.. => Self::GenerationalTalent,
            165..=184 => Self::LeadingTier1Potential,
            145..=164 => Self::SolidTier1Starter,
            125..=144 => Self::LeadingTier2Potential,
            105..=124 => Self::SolidTier2Starter,
            85..=104 => Self::SquadRotation,
            _ => Self::DepthOption,
        }
    }

    pub fn from_index(index: u8) -> Self {
        Self::ALL[usize::from(index.min(6))]
    }

    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|band| *band == self).unwrap_or(0) as u8
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::DepthOption => "depth_option",
            Self::SquadRotation => "squad_rotation",
            Self::SolidTier2Starter => "solid_tier_2_starter",
            Self::LeadingTier2Potential => "leading_tier_2_potential",
            Self::SolidTier1Starter => "solid_tier_1_starter",
            Self::LeadingTier1Potential => "leading_tier_1_potential",
            Self::GenerationalTalent => "generational_talent",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DepthOption => "Depth Option",
            Self::SquadRotation => "Squad Rotation",
            Self::SolidTier2Starter => "Solid Tier 2 Starter",
            Self::LeadingTier2Potential => "Leading Tier 2 Potential",
            Self::SolidTier1Starter => "Solid Tier 1 Starter",
            Self::LeadingTier1Potential => "Leading Tier 1 Potential",
            Self::GenerationalTalent => "Generational Talent",
        }
    }
}

/// The single headline grade attached to each report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ScoutGrade {
    A,
    B,
    C,
}

impl ScoutGrade {
    pub fn code(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
        }
    }

    pub fn label(self) -> &'static str {
        self.code()
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "A" | "a" => Some(Self::A),
            "B" | "b" => Some(Self::B),
            "C" | "c" => Some(Self::C),
            _ => None,
        }
    }
}

fn default_squad_role() -> SquadRole {
    SquadRole::Rotation
}

/// The persisted structured output of one scouting evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoutingReport {
    pub id: u64,
    pub player_id: PlayerId,
    pub scout_id: StaffId,
    pub scout_name: String,
    pub created_on: GameDate,
    pub season_start_year: u16,
    /// Raw scout judging ability at the time of the report.
    pub judging_ability: u8,
    /// Raw scout judging potential at the time of the report.
    pub judging_potential: u8,
    /// Half-width of the CA band (0 = exact).
    #[serde(default)]
    pub ability_spread: u8,
    /// Half-width of every visible attribute band (0 = exact).
    #[serde(default)]
    pub attribute_spread: u8,
    pub ability_low: u8,
    pub ability_high: u8,
    pub attributes_low: Attributes,
    pub attributes_high: Attributes,
    pub potential_band: PotentialBand,
    pub grade: ScoutGrade,
    pub pros: Vec<String>,
    pub cons: Vec<String>,
    pub estimated_fee: i64,
    pub estimated_wage: u32,
    #[serde(default = "default_squad_role")]
    pub suggested_role: SquadRole,
    #[serde(default)]
    pub dismissed: bool,
}

impl ScoutingReport {
    pub fn bullets(&self) -> usize {
        self.pros.len() + self.cons.len()
    }
}

/// True when the player is a free agent or out of contract within six months.
pub fn contract_expires_soon(player: &Player, date: GameDate) -> bool {
    if player.club_id.is_none() {
        return true;
    }
    player.contract_expires <= date.add_days(EXPIRING_CONTRACT_DAYS)
}

/// CA range half-width that narrows as judging ability rises. Even a poor
/// scout narrows the default uninformed range; an elite scout is effectively
/// exact.
pub fn ability_spread_for_judging_ability(judging_ability: u8) -> u8 {
    match judging_ability.clamp(1, 20) {
        1..=3 => 12,
        4..=7 => 9,
        8..=11 => 6,
        12..=15 => 3,
        16..=18 => 1,
        _ => 0,
    }
}

/// Attribute range half-width that narrows with judging ability.
pub fn attribute_spread_for_judging_ability(judging_ability: u8) -> u8 {
    match judging_ability.clamp(1, 20) {
        1..=3 => 4,
        4..=7 => 3,
        8..=11 => 2,
        12..=18 => 1,
        _ => 0,
    }
}

/// Deterministic noise for potential-band accuracy. High judging potential
/// reports the exact band; weaker scouts can drift by one or two bands.
pub fn potential_band_for(potential: u8, judging_potential: u8, noise: u64) -> PotentialBand {
    let base = PotentialBand::from_potential(potential);
    let range = match judging_potential.clamp(1, 20) {
        15..=20 => 0u8,
        10..=14 => 1,
        5..=9 => 2,
        _ => 3,
    };
    if range == 0 {
        return base;
    }
    let span = i32::from(range) * 2 + 1;
    let offset = (noise % span as u64) as i32 - i32::from(range);
    let shifted = (i32::from(base.index()) + offset).clamp(0, 6) as u8;
    PotentialBand::from_index(shifted)
}

/// Estimated fee shown on the report. Free agents are free; expiring deals
/// carry a visible discount.
pub fn estimate_fee(player: &Player, date: GameDate) -> i64 {
    if player.club_id.is_none() {
        return 0;
    }
    let value = player_value(player);
    let factor = if contract_expires_soon(player, date) {
        0.65
    } else {
        1.05
    };
    (((value as f64 * factor) / 5_000.0).round() as i64 * 5_000).max(5_000)
}

/// Estimated wage demand and the role it assumes.
pub fn estimate_wage_and_role(player: &Player, club: &Club) -> (u32, SquadRole) {
    let ability = player.hidden.current_ability;
    let floor = ability_floor(club);
    let ceiling = ability_ceiling(club);
    let role = if ability >= ceiling {
        SquadRole::KeyPlayer
    } else if ability >= floor.saturating_add(15) {
        SquadRole::FirstTeam
    } else if ability >= floor {
        SquadRole::Rotation
    } else if player.age <= 21 {
        SquadRole::Prospect
    } else {
        SquadRole::Backup
    };
    (contract_demand(player, club, role), role)
}

/// Deterministic A/B/C headline grade relative to the buying club.
pub fn scout_grade(
    player: &Player,
    club: &Club,
    identity: &ClubIdentity,
    date: GameDate,
) -> ScoutGrade {
    let ability = player.hidden.current_ability;
    let potential = player.hidden.potential;
    let floor = ability_floor(club);
    let ceiling = ability_ceiling(club);
    let fit = evaluate_identity_fit(player, identity).tier;
    let value = player_value(player);
    let expiring = contract_expires_soon(player, date);

    let mut score = 0i32;
    if ability >= ceiling {
        score += 3;
    } else if ability >= floor.saturating_add(15) {
        score += 2;
    } else if ability >= floor {
        score += 1;
    } else {
        score -= 2;
    }
    if potential >= ceiling.saturating_add(18) {
        score += 2;
    } else if potential >= ceiling {
        score += 1;
    }
    if player.age <= 20 && potential >= 120 {
        score += 1;
    }
    if player.age >= 31 {
        score -= 1;
    }
    if fit != IdentityFitTier::Neutral {
        score += 1;
    }
    if player.club_id.is_none() || expiring {
        score += 1;
    }
    if value <= (club.balance / 4).max(1_000_000) {
        score += 1;
    } else if value > club.balance {
        score -= 1;
    }
    if player.hidden.consistency >= 14 {
        score += 1;
    }
    if player.hidden.injury_proneness >= 15 {
        score -= 1;
    }

    if score >= 4 {
        ScoutGrade::A
    } else if score >= 2 {
        ScoutGrade::B
    } else {
        ScoutGrade::C
    }
}

/// Two or three crisp pros/cons bullets per report.
pub fn scout_pros_cons(
    player: &Player,
    club: &Club,
    identity: &ClubIdentity,
    date: GameDate,
    estimated_wage: u32,
) -> (Vec<String>, Vec<String>) {
    let fit = evaluate_identity_fit(player, identity);
    let ability = player.hidden.current_ability;
    let potential = player.hidden.potential;
    let floor = ability_floor(club);
    let ceiling = ability_ceiling(club);
    let value = player_value(player);
    let expiring = contract_expires_soon(player, date);
    let fee = estimate_fee(player, date);

    let mut pros: Vec<String> = Vec::new();
    let mut cons: Vec<String> = Vec::new();

    match fit.tier {
        IdentityFitTier::StrongFit => {
            pros.push(format!("Strong Fit for {}", identity.preset.label()));
        }
        IdentityFitTier::GoodFit => {
            pros.push(format!("Good Fit for {}", identity.preset.label()));
        }
        IdentityFitTier::Neutral => {}
    }
    if player.club_id.is_none() {
        pros.push("Available on a free transfer".to_string());
    } else if expiring {
        pros.push("Contract expires in 6 months".to_string());
    }
    if player.club_id.is_some() && value <= (club.balance / 4).max(1_000_000) {
        pros.push("Bargain market value".to_string());
    }
    if player.age <= 20 && potential >= 150 {
        pros.push("Top-tier wonderkid upside".to_string());
    } else if potential.saturating_sub(ability) >= 25 {
        pros.push("High development ceiling".to_string());
    }
    if ability >= ceiling {
        pros.push("Ready to star at this level".to_string());
    } else if ability >= floor.saturating_add(10) {
        pros.push("Ready for first-team football".to_string());
    }
    if player.hidden.consistency >= 14 {
        pros.push("Reliable performer".to_string());
    }
    if player.hidden.injury_proneness <= 6 {
        pros.push("Durable".to_string());
    }

    if player.hidden.injury_proneness >= 14 {
        cons.push("High injury proneness".to_string());
    }
    if player.hidden.consistency <= 7 {
        cons.push("Inconsistent performer".to_string());
    }
    if player.age >= 30 {
        cons.push("Ageing profile".to_string());
    }
    if ability < floor {
        cons.push("Below first-team level".to_string());
    } else if ability < floor.saturating_add(10) {
        cons.push("Squad depth rather than a starter".to_string());
    }
    if fee > club.balance {
        cons.push("Fee likely exceeds budget".to_string());
    }
    if estimated_wage > club.wage_budget / 6 {
        cons.push("Wage demands stretch the budget".to_string());
    }
    if player.attributes.work_rate <= 7 {
        cons.push("Low work rate".to_string());
    }
    if player.attributes.pace <= 7 && player.position != crate::Position::Goalkeeper {
        cons.push("Lacks pace".to_string());
    }

    // Deduplicate while preserving order.
    let mut seen = std::collections::HashSet::new();
    pros.retain(|item| seen.insert(item.clone()));
    cons.retain(|item| seen.insert(item.clone()));

    if pros.is_empty() {
        pros.push("Useful squad option".to_string());
    }
    if cons.is_empty() {
        cons.push("No obvious red flags".to_string());
    }

    let mut picked_pros = Vec::new();
    let mut picked_cons = Vec::new();
    let mut pro_index = 0usize;
    let mut con_index = 0usize;
    let mut prefer_pro = true;
    while picked_pros.len() + picked_cons.len() < 3 {
        let took = if prefer_pro {
            if let Some(item) = pros.get(pro_index) {
                pro_index += 1;
                picked_pros.push(item.clone());
                true
            } else if let Some(item) = cons.get(con_index) {
                con_index += 1;
                picked_cons.push(item.clone());
                true
            } else {
                false
            }
        } else if let Some(item) = cons.get(con_index) {
            con_index += 1;
            picked_cons.push(item.clone());
            true
        } else if let Some(item) = pros.get(pro_index) {
            pro_index += 1;
            picked_pros.push(item.clone());
            true
        } else {
            false
        };
        if !took {
            break;
        }
        prefer_pro = !prefer_pro;
    }
    // Guarantee at least two bullets even in tiny worlds.
    while picked_pros.len() + picked_cons.len() < 2 {
        if picked_pros.len() <= picked_cons.len() {
            if let Some(item) = pros.get(pro_index) {
                pro_index += 1;
                picked_pros.push(item.clone());
            } else {
                picked_cons.push("Needs a closer look".to_string());
            }
        } else if let Some(item) = cons.get(con_index) {
            con_index += 1;
            picked_cons.push(item.clone());
        } else {
            picked_pros.push("Useful squad option".to_string());
        }
    }
    (picked_pros, picked_cons)
}

/// Inputs for one report. Kept as a struct so tests and the career loop build
/// reports the same deterministic way.
pub struct ReportInput<'a> {
    pub id: u64,
    pub player: &'a Player,
    pub scout: &'a Staff,
    pub club: &'a Club,
    pub identity: &'a ClubIdentity,
    pub date: GameDate,
    pub season_start_year: u16,
    pub region_bonus: bool,
    pub seed_salt: u64,
}

/// Build a complete structured report from the player's true hidden data and
/// the scout's judging attributes.
pub fn build_scouting_report(input: ReportInput<'_>) -> ScoutingReport {
    let ReportInput {
        id,
        player,
        scout,
        club,
        identity,
        date,
        season_start_year,
        region_bonus,
        seed_salt,
    } = input;
    let bonus = u8::from(region_bonus) * 2;
    let effective_ability = scout.judging_ability.saturating_add(bonus).min(20);
    let effective_potential = scout.judging_potential.saturating_add(bonus).min(20);
    let ability_spread = ability_spread_for_judging_ability(effective_ability);
    let attribute_spread = attribute_spread_for_judging_ability(effective_ability);
    let ability = player.hidden.current_ability;
    let (attributes_low, attributes_high) = player.attributes.narrowed(attribute_spread);

    let day_key =
        u64::from(date.year()) * 10_000 + u64::from(date.month()) * 100 + u64::from(date.day());
    let noise = mix64(
        seed_salt
            ^ (u64::from(player.id).wrapping_mul(0x9E37_79B9_7F4A_7C15))
            ^ (u64::from(scout.id).wrapping_mul(0xBF58_476D_1CE4_E5B9))
            ^ day_key,
    );
    let potential_band = potential_band_for(player.hidden.potential, effective_potential, noise);
    let grade = scout_grade(player, club, identity, date);
    let estimated_fee = estimate_fee(player, date);
    let (estimated_wage, suggested_role) = estimate_wage_and_role(player, club);
    let (pros, cons) = scout_pros_cons(player, club, identity, date, estimated_wage);

    ScoutingReport {
        id,
        player_id: player.id,
        scout_id: scout.id,
        scout_name: scout.name.clone(),
        created_on: date,
        season_start_year,
        judging_ability: scout.judging_ability,
        judging_potential: scout.judging_potential,
        ability_spread,
        attribute_spread,
        ability_low: ability.saturating_sub(ability_spread).max(1),
        ability_high: ability.saturating_add(ability_spread).min(200),
        attributes_low,
        attributes_high,
        potential_band,
        grade,
        pros,
        cons,
        estimated_fee,
        estimated_wage,
        suggested_role,
        dismissed: false,
    }
}

/// Interval between reports for an assignment. A scout working their home
/// region runs noticeably faster.
pub fn assignment_interval_days(
    scout: &Staff,
    assignment: &ScoutingAssignment,
    world: &World,
) -> u16 {
    if assignment.targets_scout_region(scout, world) {
        4
    } else {
        7
    }
}

/// First report delay after assigning or re-focusing a scout.
pub fn assignment_first_delay_days(
    scout: &Staff,
    assignment: &ScoutingAssignment,
    world: &World,
) -> u16 {
    if assignment.targets_scout_region(scout, world) {
        2
    } else {
        3
    }
}

/// Deterministic player selection hash shared by the career loop.
pub fn scouting_pick_index(
    seed: u64,
    scout_id: StaffId,
    date: GameDate,
    candidate_count: usize,
) -> usize {
    if candidate_count == 0 {
        return 0;
    }
    let day_key =
        u64::from(date.year()) * 10_000 + u64::from(date.month()) * 100 + u64::from(date.day());
    let value = mix64(seed ^ (u64::from(scout_id) << 24) ^ day_key);
    (value as usize) % candidate_count
}

fn mix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// Clamp helper used by range tests and UI previews.
pub fn ca_range(ability: u8, spread: u8) -> (u8, u8) {
    (
        ability.saturating_sub(spread).max(1),
        ability.saturating_add(spread).min(200),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::{generate_world, WorldGenConfig};
    use crate::operations::{Staff, StaffRole};

    fn sample_world() -> World {
        generate_world(&WorldGenConfig::default())
    }

    fn scout(judging_ability: u8, judging_potential: u8, nation: NationId) -> Staff {
        Staff {
            id: 99,
            name: "Test Scout".to_string(),
            nationality_id: nation,
            age: 45,
            role: StaffRole::Scout,
            rating: (judging_ability + judging_potential).div_ceil(2),
            wage_weekly: 2_000,
            contract_expiry: GameDate::new(2028, 6, 30).expect("date"),
            club_id: Some(1),
            judging_ability,
            judging_potential,
            region_specialty: Some(nation),
            former_player_id: None,
            mentor_club_id: None,
            former_player_of_user: false,
            career_apps_for_user: 0,
        }
    }

    #[test]
    fn spreads_narrow_with_judging_ability() {
        assert!(ability_spread_for_judging_ability(20) < ability_spread_for_judging_ability(10));
        assert!(ability_spread_for_judging_ability(10) < ability_spread_for_judging_ability(2));
        assert!(
            attribute_spread_for_judging_ability(20) <= attribute_spread_for_judging_ability(5)
        );
        assert_eq!(ability_spread_for_judging_ability(20), 0);
        assert_eq!(attribute_spread_for_judging_ability(20), 0);
    }

    #[test]
    fn high_judging_potential_returns_exact_band() {
        let band = PotentialBand::from_potential(190);
        assert_eq!(band.label(), "Generational Talent");
        for noise in 0..32 {
            assert_eq!(potential_band_for(190, 18, noise), band);
            assert_eq!(
                potential_band_for(130, 20, noise),
                PotentialBand::from_potential(130)
            );
        }
    }

    #[test]
    fn report_has_two_or_three_bullets_and_narrowed_ranges() {
        let world = sample_world();
        let club = world.club(1).expect("club");
        let identity = crate::identity::seed_ai_identity(
            club.id,
            club.reputation,
            "ALB",
            crate::default_formation_for_club(club.id),
        );
        let player = world
            .players
            .iter()
            .find(|player| player.club_id != Some(1))
            .expect("player");
        let scout = scout(16, 18, world.nations[0].id);
        let date = GameDate::new(2025, 7, 1).expect("date");
        let report = build_scouting_report(ReportInput {
            id: 1,
            player,
            scout: &scout,
            club,
            identity: &identity,
            date,
            season_start_year: 2025,
            region_bonus: false,
            seed_salt: 42,
        });
        assert!((2..=3).contains(&report.bullets()), "{:?}", report);
        assert!(report.ability_low <= player.hidden.current_ability);
        assert!(report.ability_high >= player.hidden.current_ability);
        assert!(report.ability_spread <= ability_spread_for_judging_ability(16));
        let (base_low, base_high) = ca_range(player.hidden.current_ability, 15);
        assert!(report.ability_high - report.ability_low < base_high - base_low);
        assert!(report.estimated_fee >= 0);
        assert!(report.estimated_wage > 0);
        assert!(!report.pros.is_empty());
        assert!(!report.cons.is_empty());
    }

    #[test]
    fn assignment_filters_match_expected_players() {
        let world = sample_world();
        let club = world.club(1).expect("club");
        let identity = crate::identity::seed_ai_identity(
            club.id,
            club.reputation,
            "ALB",
            crate::default_formation_for_club(club.id),
        );
        let date = GameDate::new(2025, 7, 1).expect("date");
        let target = world
            .players
            .iter()
            .find(|player| player.club_id.is_some() && player.club_id != Some(1))
            .expect("player");
        let mut assignment = ScoutingAssignment::new(99);
        assignment.position_group = match target.position.group() {
            PositionGroup::Goalkeeper => ScoutingPositionGroup::Gk,
            PositionGroup::Defence => ScoutingPositionGroup::Def,
            PositionGroup::Midfield => ScoutingPositionGroup::Mid,
            PositionGroup::Attack => ScoutingPositionGroup::Att,
        };
        assignment.target_nation = Some(target.nation_id);
        assert!(assignment.matches_player(target, &world, date, &identity));
        assignment.target_nation = Some(target.nation_id + 99);
        assert!(!assignment.matches_player(target, &world, date, &identity));
    }
}
