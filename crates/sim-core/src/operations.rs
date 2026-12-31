//! Long-term club building: backroom staff, youth academy tier, and facilities.
//!
//! Everything here is plain data plus small pure helpers. The career loop owns
//! when projects tick down and when players develop; this module owns the numbers
//! that make those decisions legible and testable.

use serde::{Deserialize, Serialize};

use crate::{ClubId, GameDate, NationId};

pub type StaffId = u32;

/// Backroom and scouting roles a club can fill. Each role has one clear job so
/// the manager never has to micromanage a dozen interchangeable coaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaffRole {
    AssistantManager,
    FirstTeamCoach,
    GoalkeepingCoach,
    HeadOfYouth,
    Scout,
}

impl StaffRole {
    pub const ALL: [Self; 5] = [
        Self::AssistantManager,
        Self::FirstTeamCoach,
        Self::GoalkeepingCoach,
        Self::HeadOfYouth,
        Self::Scout,
    ];

    /// The four single-holder backroom roles. Scouts are a capped pool instead.
    pub const BACKROOM_ROLES: [Self; 4] = [
        Self::AssistantManager,
        Self::FirstTeamCoach,
        Self::GoalkeepingCoach,
        Self::HeadOfYouth,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::AssistantManager => "assistant_manager",
            Self::FirstTeamCoach => "first_team_coach",
            Self::GoalkeepingCoach => "goalkeeping_coach",
            Self::HeadOfYouth => "head_of_youth",
            Self::Scout => "scout",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "assistant_manager" => Some(Self::AssistantManager),
            "first_team_coach" => Some(Self::FirstTeamCoach),
            "goalkeeping_coach" => Some(Self::GoalkeepingCoach),
            "head_of_youth" => Some(Self::HeadOfYouth),
            "scout" => Some(Self::Scout),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AssistantManager => "Assistant Manager",
            Self::FirstTeamCoach => "First Team Coach",
            Self::GoalkeepingCoach => "Goalkeeping Coach",
            Self::HeadOfYouth => "Head of Youth",
            Self::Scout => "Scout",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::AssistantManager => "Assistant",
            Self::FirstTeamCoach => "Coach",
            Self::GoalkeepingCoach => "GK Coach",
            Self::HeadOfYouth => "Youth Chief",
            Self::Scout => "Scout",
        }
    }

    pub fn effect_hint(self) -> &'static str {
        match self {
            Self::AssistantManager => {
                "Improves weekly sharpness and morale recovery; adds inbox insight."
            }
            Self::FirstTeamCoach => "Speeds outfield development and cushions veteran decline.",
            Self::GoalkeepingCoach => "Speeds goalkeeper development and protects veteran keepers.",
            Self::HeadOfYouth => "Raises academy intake quality and wonderkid odds.",
            Self::Scout => "Runs nation assignments, narrows attribute ranges, and grades targets.",
        }
    }

    pub fn is_backroom(self) -> bool {
        self != Self::Scout
    }
}

fn default_scout_judging() -> u8 {
    10
}

/// A backroom staff member or scout. `club_id = None` means available on the
/// open market. Scout-only attributes default for legacy saves and packs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Staff {
    pub id: StaffId,
    pub name: String,
    pub nationality_id: NationId,
    pub age: u8,
    pub role: StaffRole,
    /// 1–20, the same scale as player attributes. For scouts this is the
    /// rounded average of the two judging attributes.
    pub rating: u8,
    pub wage_weekly: u32,
    pub contract_expiry: GameDate,
    pub club_id: Option<ClubId>,
    /// 1–20. How quickly and accurately a scout narrows attribute and CA ranges.
    #[serde(default = "default_scout_judging")]
    pub judging_ability: u8,
    /// 1–20. How accurately a scout reads potential bands.
    #[serde(default = "default_scout_judging")]
    pub judging_potential: u8,
    /// Region where the scout works faster and sees deeper detail.
    #[serde(default)]
    pub region_specialty: Option<NationId>,
    /// Retired player lineage when this coach came from a playing career.
    #[serde(default)]
    pub former_player_id: Option<crate::PlayerId>,
    /// The club where the coach retired or built the bulk of his career.
    #[serde(default)]
    pub mentor_club_id: Option<ClubId>,
    /// True when the former player appeared for the user's club.
    #[serde(default)]
    pub former_player_of_user: bool,
    /// Appearances the former player made under the user's management.
    #[serde(default)]
    pub career_apps_for_user: u16,
}

impl Staff {
    /// Rough poaching compensation: a small multiple of the remaining wage.
    pub fn compensation(&self) -> i64 {
        if self.club_id.is_none() {
            return 0;
        }
        let weeks = i64::from(self.rating.max(1)) * 12;
        i64::from(self.wage_weekly).saturating_mul(weeks)
    }

    pub fn asking_wage(&self) -> u32 {
        self.wage_weekly.max(500)
    }

    pub fn is_scout(&self) -> bool {
        self.role == StaffRole::Scout
    }

    /// Effective scouting quality against one nation. Region knowledge adds a
    /// clear but bounded bonus.
    pub fn scouting_rating_against(&self, nation_id: NationId) -> (u8, u8) {
        let bonus = u8::from(self.region_specialty == Some(nation_id)) * 2;
        (
            self.judging_ability.saturating_add(bonus).min(20),
            self.judging_potential.saturating_add(bonus).min(20),
        )
    }
}

/// Senior or academy. Academy players train and play youth fixtures but never
/// appear in the first-team match sheet.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SquadTier {
    #[default]
    Senior,
    Academy,
}

impl SquadTier {
    pub fn code(self) -> &'static str {
        match self {
            Self::Senior => "senior",
            Self::Academy => "academy",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "senior" => Some(Self::Senior),
            "academy" => Some(Self::Academy),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Senior => "First Team",
            Self::Academy => "Academy",
        }
    }
}

/// The four upgrade tracks. At most one active project per track per club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FacilityTrack {
    TrainingGround,
    YouthAcademy,
    ScoutingNetwork,
    Stadium,
}

impl FacilityTrack {
    pub const ALL: [Self; 4] = [
        Self::TrainingGround,
        Self::YouthAcademy,
        Self::ScoutingNetwork,
        Self::Stadium,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::TrainingGround => "training_ground",
            Self::YouthAcademy => "youth_academy",
            Self::ScoutingNetwork => "scouting_network",
            Self::Stadium => "stadium",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "training_ground" => Some(Self::TrainingGround),
            "youth_academy" => Some(Self::YouthAcademy),
            "scouting_network" => Some(Self::ScoutingNetwork),
            "stadium" => Some(Self::Stadium),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TrainingGround => "Training Ground",
            Self::YouthAcademy => "Youth Academy",
            Self::ScoutingNetwork => "Scouting Network",
            Self::Stadium => "Stadium",
        }
    }

    pub fn max_level(self) -> u8 {
        match self {
            Self::ScoutingNetwork => MAX_SCOUTING_LEVEL,
            _ => MAX_FACILITY_LEVEL,
        }
    }
}

/// One active construction project. `target_level` is the resulting facility
/// level for training/youth; stadium projects use `added_seats` instead.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacilityProject {
    pub track: FacilityTrack,
    pub target_level: u8,
    pub added_seats: u32,
    pub cost: i64,
    pub completion_date: GameDate,
}

impl FacilityProject {
    pub fn is_complete_on(&self, date: GameDate) -> bool {
        date >= self.completion_date
    }
}

/// A club's long-term facilities. Stadium capacity lives on [`crate::Club`] but
/// is included in the UI/effect helpers so every track reads together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClubFacilities {
    pub club_id: ClubId,
    /// 1–10.
    pub training_level: u8,
    /// 1–10.
    pub youth_level: u8,
    /// 1–5. Scales the maximum employed scouts from 2 to 6. The serde default
    /// is a sentinel that deterministic seeding upgrades from club reputation.
    #[serde(default = "default_scouting_level_value")]
    pub scouting_level: u8,
    /// At most one per track.
    #[serde(default)]
    pub projects: Vec<FacilityProject>,
}

impl ClubFacilities {
    pub fn project(&self, track: FacilityTrack) -> Option<&FacilityProject> {
        self.projects.iter().find(|project| project.track == track)
    }

    pub fn has_project(&self, track: FacilityTrack) -> bool {
        self.project(track).is_some()
    }

    pub fn level(&self, track: FacilityTrack, stadium_capacity: u32) -> u8 {
        match track {
            FacilityTrack::TrainingGround => self.training_level,
            FacilityTrack::YouthAcademy => self.youth_level,
            FacilityTrack::ScoutingNetwork => self.scouting_level,
            FacilityTrack::Stadium => stadium_level(stadium_capacity),
        }
    }
}

pub const MAX_FACILITY_LEVEL: u8 = 10;
pub const MAX_SCOUTING_LEVEL: u8 = 5;
pub const MAX_STADIUM_CAPACITY: u32 = 100_000;

fn default_scouting_level_value() -> u8 {
    0
}

/// Deterministic starting network size scaled to club reputation. Top clubs
/// begin with a broader network; smaller clubs must build one.
pub fn default_scouting_level(reputation: u8) -> u8 {
    reputation
        .clamp(1, 20)
        .div_ceil(4)
        .clamp(1, MAX_SCOUTING_LEVEL)
}

/// Scout slots unlocked by each Scouting Network level: 2, 3, 4, 5, 6.
pub fn max_scouts_for_level(scouting_level: u8) -> usize {
    usize::from(scouting_level.clamp(1, MAX_SCOUTING_LEVEL)) + 1
}

/// Sensible deterministic defaults so generated worlds, imported v1 world packs,
/// and older saves all agree on the starting facility level.
pub fn default_club_facilities(club_id: ClubId, reputation: u8) -> ClubFacilities {
    let reputation = i32::from(reputation.clamp(1, 20));
    ClubFacilities {
        club_id,
        training_level: (3 + reputation / 4).clamp(1, i32::from(MAX_FACILITY_LEVEL)) as u8,
        youth_level: (2 + reputation / 5).clamp(1, i32::from(MAX_FACILITY_LEVEL)) as u8,
        scouting_level: default_scouting_level(reputation as u8),
        projects: Vec::new(),
    }
}

/// Discrete stadium expansion tiers. Small grounds take a cheap, quick first
/// step; big grounds have to pay for a meaningfully large new stand.
pub fn next_stadium_expansion(capacity: u32) -> u32 {
    match capacity {
        0..=11_999 => 3_000,
        12_000..=24_999 => 5_000,
        25_000..=39_999 => 7_000,
        40_000..=59_999 => 9_000,
        _ => 12_000,
    }
    .min(MAX_STADIUM_CAPACITY.saturating_sub(capacity))
}

pub fn stadium_level(capacity: u32) -> u8 {
    match capacity {
        0..=7_999 => 1,
        8_000..=11_999 => 2,
        12_000..=17_999 => 3,
        18_000..=24_999 => 4,
        25_000..=31_999 => 5,
        32_000..=39_999 => 6,
        40_000..=49_999 => 7,
        50_000..=59_999 => 8,
        60_000..=74_999 => 9,
        _ => 10,
    }
}

pub fn training_upgrade_cost(current_level: u8, reputation: u8) -> i64 {
    let target = i64::from(current_level.saturating_add(1).min(MAX_FACILITY_LEVEL));
    if current_level >= MAX_FACILITY_LEVEL {
        return 0;
    }
    900_000 + target * target * 180_000 + i64::from(reputation.clamp(1, 20)) * 120_000
}

pub fn youth_upgrade_cost(current_level: u8, reputation: u8) -> i64 {
    let target = i64::from(current_level.saturating_add(1).min(MAX_FACILITY_LEVEL));
    if current_level >= MAX_FACILITY_LEVEL {
        return 0;
    }
    800_000 + target * target * 160_000 + i64::from(reputation.clamp(1, 20)) * 110_000
}

pub fn scouting_upgrade_cost(current_level: u8, reputation: u8) -> i64 {
    let target = i64::from(current_level.saturating_add(1).min(MAX_SCOUTING_LEVEL));
    if current_level >= MAX_SCOUTING_LEVEL {
        return 0;
    }
    350_000 + target * target * 110_000 + i64::from(reputation.clamp(1, 20)) * 80_000
}

pub fn stadium_upgrade_cost(added_seats: u32, reputation: u8) -> i64 {
    if added_seats == 0 {
        return 0;
    }
    let per_seat = 400 + i64::from(reputation.clamp(1, 20)) * 15;
    500_000 + i64::from(added_seats) * per_seat
}

pub fn facility_upgrade_days(target_level: u8) -> u32 {
    21 + u32::from(target_level.clamp(1, MAX_FACILITY_LEVEL)) * 9
}

pub fn scouting_upgrade_days(target_level: u8) -> u32 {
    12 + u32::from(target_level.clamp(1, MAX_SCOUTING_LEVEL)) * 6
}

pub fn stadium_upgrade_days(added_seats: u32) -> u32 {
    45 + added_seats / 200
}

pub fn scouting_upkeep_weekly(scouting_level: u8) -> u32 {
    u32::from(scouting_level.clamp(0, MAX_SCOUTING_LEVEL)) * 150
}

/// The upgrade cost/duration shown on the facilities cards.
pub fn facility_upgrade_preview(
    facilities: &ClubFacilities,
    reputation: u8,
    capacity: u32,
    track: FacilityTrack,
) -> (u8, u32, i64, u32) {
    match track {
        FacilityTrack::TrainingGround => {
            let target = facilities
                .training_level
                .saturating_add(1)
                .min(MAX_FACILITY_LEVEL);
            (
                target,
                0,
                training_upgrade_cost(facilities.training_level, reputation),
                facility_upgrade_days(target),
            )
        }
        FacilityTrack::YouthAcademy => {
            let target = facilities
                .youth_level
                .saturating_add(1)
                .min(MAX_FACILITY_LEVEL);
            (
                target,
                0,
                youth_upgrade_cost(facilities.youth_level, reputation),
                facility_upgrade_days(target),
            )
        }
        FacilityTrack::ScoutingNetwork => {
            let target = facilities
                .scouting_level
                .saturating_add(1)
                .min(MAX_SCOUTING_LEVEL);
            (
                target,
                0,
                scouting_upgrade_cost(facilities.scouting_level, reputation),
                scouting_upgrade_days(target),
            )
        }
        FacilityTrack::Stadium => {
            let added_seats = next_stadium_expansion(capacity);
            let target = stadium_level(capacity)
                .saturating_add(1)
                .min(MAX_FACILITY_LEVEL);
            (
                target,
                added_seats,
                stadium_upgrade_cost(added_seats, reputation),
                stadium_upgrade_days(added_seats),
            )
        }
    }
}

/// Outfield development multiplier from the training ground and first-team coach.
/// Neutral-ish at the generated defaults, capped so stacked elite facilities give
/// a clear but bounded edge.
pub fn outfield_development_factor(training_level: u8, coach_rating: u8) -> f64 {
    let facility = 0.82 + f64::from(training_level.clamp(1, MAX_FACILITY_LEVEL)) * 0.05;
    let coach = 0.84 + f64::from(coach_rating.clamp(0, 20)) * 0.016;
    (facility * coach).clamp(0.75, 1.55)
}

/// Goalkeepers use the goalkeeping coach rather than the outfield coach.
pub fn goalkeeper_development_factor(training_level: u8, coach_rating: u8) -> f64 {
    outfield_development_factor(training_level, coach_rating)
}

/// Youth academy intake/academy development multiplier from the youth level and
/// Head of Youth. Also used for annual youth intake quality.
pub fn youth_development_factor(youth_level: u8, head_of_youth_rating: u8) -> f64 {
    let facility = 0.85 + f64::from(youth_level.clamp(1, MAX_FACILITY_LEVEL)) * 0.035;
    let chief = 0.90 + f64::from(head_of_youth_rating.clamp(0, 20)) * 0.008;
    (facility * chief).clamp(0.80, 1.45)
}

/// Assistant managers add a couple of fitness points per week and push morale
/// and form gently toward a healthy baseline.
pub fn assistant_recovery_bonus(rating: u8) -> u8 {
    rating.clamp(0, 20) / 4
}

pub fn assistant_morale_bonus(rating: u8) -> u8 {
    rating.clamp(0, 20) / 5
}

/// Stadium running cost alone. A 50,000-seat ground costs a visible but modest
/// £5K per week, roughly the same order as a level-7 training ground.
pub fn stadium_upkeep_weekly(stadium_capacity: u32) -> u32 {
    stadium_capacity / 10
}

/// Modest weekly upkeep charged for every level of facilities plus the running
/// cost of the stadium. One full season of upkeep is far below a single upgrade.
pub fn weekly_facility_upkeep(facilities: &ClubFacilities, stadium_capacity: u32) -> u32 {
    let levels = u32::from(facilities.training_level) + u32::from(facilities.youth_level);
    (levels * 1_000
        + scouting_upkeep_weekly(facilities.scouting_level)
        + stadium_upkeep_weekly(stadium_capacity))
    .max(500)
}

/// The best scout on a club's books, ranked by judging ability then potential.
pub fn best_scout_for_club(staff: &[Staff], club_id: ClubId) -> Option<&Staff> {
    staff
        .iter()
        .filter(|member| member.club_id == Some(club_id) && member.role == StaffRole::Scout)
        .max_by_key(|member| {
            (
                member.judging_ability,
                member.judging_potential,
                member.rating,
                std::cmp::Reverse(member.id),
            )
        })
}

/// Number of scouts currently employed by a club.
pub fn scout_count_for_club(staff: &[Staff], club_id: ClubId) -> usize {
    staff
        .iter()
        .filter(|member| member.club_id == Some(club_id) && member.role == StaffRole::Scout)
        .count()
}

/// Coach rating used for development: the best employed coach in that role.
pub fn rating_for_role(staff: &[Staff], club_id: ClubId, role: StaffRole) -> u8 {
    staff
        .iter()
        .filter(|member| member.club_id == Some(club_id) && member.role == role)
        .map(|member| member.rating)
        .max()
        .unwrap_or(0)
}

/// A deterministic staff name pool. Imported worlds may not match the generated
/// nation blueprints, so these names are nation-agnostic and reused safely.
pub(crate) const STAFF_FIRST_NAMES: [&str; 24] = [
    "Alan", "Bruno", "Carlos", "David", "Eduardo", "Frank", "Gerald", "Hugo", "Ivan", "Johan",
    "Karl", "Luis", "Marco", "Nils", "Oscar", "Paulo", "Quentin", "Rui", "Stefan", "Tomas", "Ulf",
    "Victor", "Walter", "Yannick",
];
pub(crate) const STAFF_LAST_NAMES: [&str; 28] = [
    "Andersen", "Bauer", "Costa", "Duarte", "Eriksen", "Fischer", "Gomez", "Haas", "Iversen",
    "Jansen", "Keller", "Larsen", "Mendes", "Nielsen", "Oliveira", "Pereira", "Quaresma", "Ramos",
    "Schmidt", "Silva", "Torres", "Ulrich", "Vega", "Wagner", "Weber", "Young", "Zanetti",
    "Zimmer",
];

fn mix64(mut value: u64) -> u64 {
    value = value.wrapping_add(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

/// Mixed fallback for worlds whose nation is not one of the generated
/// blueprints. The generator enforces full-name uniqueness around this helper.
pub fn staff_name(seed: u64) -> String {
    let first = STAFF_FIRST_NAMES[(mix64(seed) as usize) % STAFF_FIRST_NAMES.len()];
    let last =
        STAFF_LAST_NAMES[(mix64(seed ^ 0xA5A5_5A5A_C3C3_3C3C) as usize) % STAFF_LAST_NAMES.len()];
    format!("{first} {last}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_and_track_codes_round_trip() {
        for role in StaffRole::ALL {
            assert_eq!(StaffRole::from_code(role.code()), Some(role));
            assert!(!role.label().is_empty());
        }
        for track in FacilityTrack::ALL {
            assert_eq!(FacilityTrack::from_code(track.code()), Some(track));
        }
        for tier in [SquadTier::Senior, SquadTier::Academy] {
            assert_eq!(SquadTier::from_code(tier.code()), Some(tier));
        }
    }

    #[test]
    fn elite_facilities_clearly_outgrow_a_bare_setup() {
        let low = outfield_development_factor(1, 1);
        let high = outfield_development_factor(10, 20);
        assert!(high > low * 1.35, "high {high} vs low {low}");
        assert!(high <= 1.55);
        assert!(youth_development_factor(10, 20) > youth_development_factor(1, 1));
    }

    #[test]
    fn stadium_upkeep_scales_with_capacity_and_ground_level() {
        let facilities = ClubFacilities {
            club_id: 1,
            training_level: 7,
            youth_level: 7,
            scouting_level: 4,
            projects: Vec::new(),
        };
        assert_eq!(stadium_upkeep_weekly(49_427), 4_942);
        assert_eq!(
            weekly_facility_upkeep(&facilities, 49_427),
            14_000 + 600 + 4_942
        );
    }

    #[test]
    fn upgrade_costs_and_caps_are_sensible() {
        let low = training_upgrade_cost(1, 5);
        let high = training_upgrade_cost(9, 20);
        assert!(low > 0 && high > low);
        assert_eq!(training_upgrade_cost(MAX_FACILITY_LEVEL, 20), 0);
        assert_eq!(next_stadium_expansion(MAX_STADIUM_CAPACITY), 0);
        assert!(stadium_upgrade_days(9_000) > stadium_upgrade_days(3_000));

        let facilities = default_club_facilities(1, 12);
        let (target, seats, cost, days) =
            facility_upgrade_preview(&facilities, 12, 30_000, FacilityTrack::Stadium);
        assert_eq!(seats, next_stadium_expansion(30_000));
        assert!(target > stadium_level(30_000));
        assert!(cost > 0 && days > 0);
    }

    #[test]
    fn scouting_network_levels_unlock_two_to_six_scouts() {
        assert_eq!(max_scouts_for_level(1), 2);
        assert_eq!(max_scouts_for_level(2), 3);
        assert_eq!(max_scouts_for_level(3), 4);
        assert_eq!(max_scouts_for_level(4), 5);
        assert_eq!(max_scouts_for_level(5), 6);
        assert_eq!(max_scouts_for_level(99), 6);
        assert_eq!(scouting_upgrade_cost(MAX_SCOUTING_LEVEL, 20), 0);
        assert!(scouting_upgrade_cost(1, 10) > 0);
        assert!(scouting_upgrade_days(2) > 0);
        let mut facilities = default_club_facilities(1, 20);
        facilities.scouting_level = 1;
        let (target, seats, cost, days) =
            facility_upgrade_preview(&facilities, 20, 30_000, FacilityTrack::ScoutingNetwork);
        assert_eq!((target, seats), (2, 0));
        assert!(cost > 0 && days > 0);
    }
}
