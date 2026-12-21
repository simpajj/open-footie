//! Player attributes, positions, and the hidden "gamey" numbers.
//!
//! Visible attributes use the CM 01/02-friendly 1–20 scale. Current ability and
//! potential are the classic 1–200 editor numbers, intentionally hidden from the
//! match UI but available to the editor and to the world generator.

use serde::{Deserialize, Serialize};

pub const MIN_ATTRIBUTE: u8 = 1;
pub const MAX_ATTRIBUTE: u8 = 20;
pub const MAX_ABILITY: u8 = 200;

/// Visible player attributes. Every field is 1–20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attributes {
    // Technical
    pub finishing: u8,
    pub passing: u8,
    pub dribbling: u8,
    pub tackling: u8,
    pub marking: u8,
    pub crossing: u8,
    pub goalkeeping: u8,
    // Mental
    pub decisions: u8,
    pub vision: u8,
    pub composure: u8,
    pub work_rate: u8,
    pub leadership: u8,
    // Physical
    pub pace: u8,
    pub stamina: u8,
    pub strength: u8,
}

impl Attributes {
    /// Every attribute with its editor label, in display order.
    pub fn entries(&self) -> [(&'static str, u8); 15] {
        [
            ("Finishing", self.finishing),
            ("Passing", self.passing),
            ("Dribbling", self.dribbling),
            ("Tackling", self.tackling),
            ("Marking", self.marking),
            ("Crossing", self.crossing),
            ("Goalkeeping", self.goalkeeping),
            ("Decisions", self.decisions),
            ("Vision", self.vision),
            ("Composure", self.composure),
            ("Work rate", self.work_rate),
            ("Leadership", self.leadership),
            ("Pace", self.pace),
            ("Stamina", self.stamina),
            ("Strength", self.strength),
        ]
    }

    /// First out-of-range attribute, for world-pack validation.
    pub fn first_invalid(&self) -> Option<(&'static str, u8)> {
        self.entries()
            .into_iter()
            .find(|(_, value)| !(MIN_ATTRIBUTE..=MAX_ATTRIBUTE).contains(value))
    }

    /// Deterministic low/high knowledge band around these true attributes.
    /// `spread = 0` collapses to the exact values.
    pub fn narrowed(self, spread: u8) -> (Self, Self) {
        let low = |value: u8| value.saturating_sub(spread).max(MIN_ATTRIBUTE);
        let high = |value: u8| value.saturating_add(spread).min(MAX_ATTRIBUTE);
        let low_attributes = Self {
            finishing: low(self.finishing),
            passing: low(self.passing),
            dribbling: low(self.dribbling),
            tackling: low(self.tackling),
            marking: low(self.marking),
            crossing: low(self.crossing),
            goalkeeping: low(self.goalkeeping),
            decisions: low(self.decisions),
            vision: low(self.vision),
            composure: low(self.composure),
            work_rate: low(self.work_rate),
            leadership: low(self.leadership),
            pace: low(self.pace),
            stamina: low(self.stamina),
            strength: low(self.strength),
        };
        let high_attributes = Self {
            finishing: high(self.finishing),
            passing: high(self.passing),
            dribbling: high(self.dribbling),
            tackling: high(self.tackling),
            marking: high(self.marking),
            crossing: high(self.crossing),
            goalkeeping: high(self.goalkeeping),
            decisions: high(self.decisions),
            vision: high(self.vision),
            composure: high(self.composure),
            work_rate: high(self.work_rate),
            leadership: high(self.leadership),
            pace: high(self.pace),
            stamina: high(self.stamina),
            strength: high(self.strength),
        };
        (low_attributes, high_attributes)
    }

    /// All fifteen values in [`Attributes::entries`] order.
    pub fn values(&self) -> [u8; 15] {
        [
            self.finishing,
            self.passing,
            self.dribbling,
            self.tackling,
            self.marking,
            self.crossing,
            self.goalkeeping,
            self.decisions,
            self.vision,
            self.composure,
            self.work_rate,
            self.leadership,
            self.pace,
            self.stamina,
            self.strength,
        ]
    }

    /// Rebuild a set of attributes from [`Attributes::entries`] order.
    pub fn from_values(values: [u8; 15]) -> Self {
        Self {
            finishing: values[0],
            passing: values[1],
            dribbling: values[2],
            tackling: values[3],
            marking: values[4],
            crossing: values[5],
            goalkeeping: values[6],
            decisions: values[7],
            vision: values[8],
            composure: values[9],
            work_rate: values[10],
            leadership: values[11],
            pace: values[12],
            stamina: values[13],
            strength: values[14],
        }
    }

    /// Weighted 1–200 ability estimate for a position.
    ///
    /// This is not the only way to judge a player (form and morale matter), but it
    /// gives the editor and the generator one consistent number. Key attributes
    /// carry more weight; irrelevant attributes are ignored.
    pub fn position_ability(&self, position: Position) -> u8 {
        Self::ability_from_values(&self.values(), position)
    }

    /// Weighted 1–200 ability for raw values in [`Attributes::entries`] order.
    pub fn ability_from_values(values: &[u8; 15], position: Position) -> u8 {
        let weights = position.weights();

        let mut total = 0u32;
        let mut weight_sum = 0u32;
        for (value, weight) in values.iter().zip(weights) {
            total += u32::from(*value) * weight;
            weight_sum += weight;
        }

        // A 20 average maps to 200; a 1 average maps to 10, never 0.
        let ability = (total * 10 + weight_sum / 2) / weight_sum;
        ability.clamp(1, u32::from(MAX_ABILITY)) as u8
    }
}

/// Drift between stored current ability and the ability implied by the visible
/// attributes that is treated as a broken player record rather than noise.
///
/// World generation, growth, and decline all keep the two numbers in lockstep,
/// so a fresh world sits at zero drift. Only hand-edited records cross this
/// line; 25 CA is wide enough that ordinary rounding and trait bumps never
/// trigger a repair.
pub const CA_ATTRIBUTE_DRIFT_THRESHOLD: u8 = 25;

/// Role-weighted CA implied by a player's current 1–20 attributes.
///
/// Goalkeepers are scored on the keeper weights and outfielders on their
/// DEF/MID/ATT weights, exactly like [`Attributes::position_ability`].
pub fn implied_ca_from_attributes(player: &crate::Player) -> u8 {
    player.attributes.position_ability(player.position)
}

/// Scale a player's 1–20 attributes so the role-weighted estimate matches
/// `target_ca`, then return the ability actually achieved.
///
/// Only role-relevant attributes move. Zero-weight attributes — goalkeeping on
/// an outfielder, finishing/tackling/marking/crossing on a keeper — are left
/// exactly as they were, which keeps the positional silhouette intact instead
/// of turning a striker into a shot-stopper. Every value is clamped to
/// `1..=20`, and `potential` is raised to at least `target_ca`.
pub fn scale_attributes_to_ca(player: &mut crate::Player, target_ca: u8) -> u8 {
    let target = target_ca.clamp(1, MAX_ABILITY);
    let achieved = scale_attributes(player.position, &mut player.attributes, target);
    player.hidden.current_ability = achieved;
    player.hidden.potential = player.hidden.potential.max(target).max(achieved);
    achieved
}

/// Attribute-level form of [`scale_attributes_to_ca`], shared by the editor
/// preview so the UI and the backfill use one rule.
pub fn scale_attributes(position: Position, attributes: &mut Attributes, target_ca: u8) -> u8 {
    let target = target_ca.clamp(1, MAX_ABILITY);
    let weights = position.weights();
    let mut values = attributes.values();
    for value in &mut values {
        *value = (*value).clamp(MIN_ATTRIBUTE, MAX_ATTRIBUTE);
    }

    let weight_sum: u32 = weights.iter().sum();
    let weighted_total: u32 = values
        .iter()
        .zip(weights.iter())
        .map(|(value, weight)| u32::from(*value) * weight)
        .sum();
    let current_mean = f64::from(weighted_total) / f64::from(weight_sum);
    let target_mean = f64::from(target) / 10.0;
    if current_mean > 0.0 {
        let factor = target_mean / current_mean;
        for (value, weight) in values.iter_mut().zip(weights.iter()) {
            if *weight == 0 {
                continue;
            }
            let scaled = (f64::from(*value) * factor).round();
            *value = scaled.clamp(f64::from(MIN_ATTRIBUTE), f64::from(MAX_ATTRIBUTE)) as u8;
        }
    }

    // Integer rounding can leave the weighted estimate a point or two short of
    // the target. Nudge the highest-weighted attribute with headroom until the
    // estimate lands exactly, then write the result back.
    let mut achieved = Attributes::ability_from_values(&values, position);
    let mut guard = 0u32;
    while achieved < target && guard < 4_096 {
        guard += 1;
        let index = (0..values.len())
            .filter(|index| weights[*index] > 0 && values[*index] < MAX_ATTRIBUTE)
            .max_by_key(|index| weights[*index] * u32::from(MAX_ATTRIBUTE - values[*index]));
        let Some(index) = index else { break };
        values[index] += 1;
        achieved = Attributes::ability_from_values(&values, position);
    }
    while achieved > target && guard < 8_192 {
        guard += 1;
        let index = (0..values.len())
            .filter(|index| weights[*index] > 0 && values[*index] > MIN_ATTRIBUTE)
            .max_by_key(|index| weights[*index] * u32::from(values[*index] - MIN_ATTRIBUTE));
        let Some(index) = index else { break };
        values[index] -= 1;
        achieved = Attributes::ability_from_values(&values, position);
    }

    *attributes = Attributes::from_values(values);
    achieved
}

/// Signed change in every visible attribute against a stored snapshot.
///
/// Positive means the attribute has improved, negative means it has declined.
/// Keeping the same field shape as [`Attributes`] lets the profile and squad
/// screens map deltas without a second lookup table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeDeltas {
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

impl AttributeDeltas {
    /// Every attribute delta with its display label, in display order.
    pub fn entries(&self) -> [(&'static str, i8); 15] {
        [
            ("Finishing", self.finishing),
            ("Passing", self.passing),
            ("Dribbling", self.dribbling),
            ("Tackling", self.tackling),
            ("Marking", self.marking),
            ("Crossing", self.crossing),
            ("Goalkeeping", self.goalkeeping),
            ("Decisions", self.decisions),
            ("Vision", self.vision),
            ("Composure", self.composure),
            ("Work rate", self.work_rate),
            ("Leadership", self.leadership),
            ("Pace", self.pace),
            ("Stamina", self.stamina),
            ("Strength", self.strength),
        ]
    }

    pub fn total(&self) -> i16 {
        self.entries()
            .into_iter()
            .map(|(_, delta)| i16::from(delta))
            .sum()
    }

    pub fn technical_total(&self) -> i16 {
        i16::from(self.finishing)
            + i16::from(self.passing)
            + i16::from(self.dribbling)
            + i16::from(self.tackling)
            + i16::from(self.marking)
            + i16::from(self.crossing)
            + i16::from(self.goalkeeping)
    }

    pub fn mental_total(&self) -> i16 {
        i16::from(self.decisions)
            + i16::from(self.vision)
            + i16::from(self.composure)
            + i16::from(self.work_rate)
            + i16::from(self.leadership)
    }

    pub fn physical_total(&self) -> i16 {
        i16::from(self.pace) + i16::from(self.stamina) + i16::from(self.strength)
    }

    /// `1` for a clear gain (2+ points), `-1` for a clear decline, `0` otherwise.
    pub fn trend(&self) -> i8 {
        let total = self.total();
        if total >= 2 {
            1
        } else if total <= -2 {
            -1
        } else {
            0
        }
    }
}

impl Attributes {
    /// Exact signed difference between this snapshot and an earlier baseline.
    pub fn deltas_from(&self, baseline: &Attributes) -> AttributeDeltas {
        let delta = |current: u8, before: u8| (i16::from(current) - i16::from(before)) as i8;
        AttributeDeltas {
            finishing: delta(self.finishing, baseline.finishing),
            passing: delta(self.passing, baseline.passing),
            dribbling: delta(self.dribbling, baseline.dribbling),
            tackling: delta(self.tackling, baseline.tackling),
            marking: delta(self.marking, baseline.marking),
            crossing: delta(self.crossing, baseline.crossing),
            goalkeeping: delta(self.goalkeeping, baseline.goalkeeping),
            decisions: delta(self.decisions, baseline.decisions),
            vision: delta(self.vision, baseline.vision),
            composure: delta(self.composure, baseline.composure),
            work_rate: delta(self.work_rate, baseline.work_rate),
            leadership: delta(self.leadership, baseline.leadership),
            pace: delta(self.pace, baseline.pace),
            stamina: delta(self.stamina, baseline.stamina),
            strength: delta(self.strength, baseline.strength),
        }
    }
}

/// Hidden numbers that drive growth, consistency, and injuries. Visible in the
/// editor, not in the normal squad table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HiddenAttributes {
    /// Current ability, 1–200.
    pub current_ability: u8,
    /// Potential ability, 1–200. Always at least `current_ability`.
    pub potential: u8,
    /// 1–20. High values mean fewer off-days.
    pub consistency: u8,
    /// 1–20. High values mean more frequent knocks.
    pub injury_proneness: u8,
}

impl HiddenAttributes {
    pub fn first_invalid(&self) -> Option<(&'static str, u8)> {
        if !(1..=MAX_ABILITY).contains(&self.current_ability) {
            return Some(("Current ability", self.current_ability));
        }
        if !(1..=MAX_ABILITY).contains(&self.potential) {
            return Some(("Potential", self.potential));
        }
        if !(1..=MAX_ATTRIBUTE).contains(&self.consistency) {
            return Some(("Consistency", self.consistency));
        }
        if !(1..=MAX_ATTRIBUTE).contains(&self.injury_proneness) {
            return Some(("Injury proneness", self.injury_proneness));
        }
        None
    }
}

/// Where a player lines up. One position per player keeps the squad screen
/// scannable; tactics can later reinterpret roles from this base.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Goalkeeper,
    CentreBack,
    LeftBack,
    RightBack,
    DefensiveMidfielder,
    CentreMidfielder,
    AttackingMidfielder,
    LeftWing,
    RightWing,
    Striker,
}

/// Broad area of the pitch, used by the generator and by squad screens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PositionGroup {
    Goalkeeper,
    Defence,
    Midfield,
    Attack,
}

impl Position {
    pub fn group(self) -> PositionGroup {
        match self {
            Self::Goalkeeper => PositionGroup::Goalkeeper,
            Self::CentreBack | Self::LeftBack | Self::RightBack => PositionGroup::Defence,
            Self::DefensiveMidfielder | Self::CentreMidfielder | Self::AttackingMidfielder => {
                PositionGroup::Midfield
            }
            Self::LeftWing | Self::RightWing | Self::Striker => PositionGroup::Attack,
        }
    }

    /// Short CM-style code, used by the database and compact squad tables.
    pub fn code(self) -> &'static str {
        match self {
            Self::Goalkeeper => "GK",
            Self::CentreBack => "DC",
            Self::LeftBack => "DL",
            Self::RightBack => "DR",
            Self::DefensiveMidfielder => "DM",
            Self::CentreMidfielder => "MC",
            Self::AttackingMidfielder => "AM",
            Self::LeftWing => "AML",
            Self::RightWing => "AMR",
            Self::Striker => "ST",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "GK" => Some(Self::Goalkeeper),
            "DC" => Some(Self::CentreBack),
            "DL" => Some(Self::LeftBack),
            "DR" => Some(Self::RightBack),
            "DM" => Some(Self::DefensiveMidfielder),
            "MC" => Some(Self::CentreMidfielder),
            "AM" => Some(Self::AttackingMidfielder),
            "AML" => Some(Self::LeftWing),
            "AMR" => Some(Self::RightWing),
            "ST" => Some(Self::Striker),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Goalkeeper => "Goalkeeper",
            Self::CentreBack => "Centre-back",
            Self::LeftBack => "Left-back",
            Self::RightBack => "Right-back",
            Self::DefensiveMidfielder => "Defensive midfielder",
            Self::CentreMidfielder => "Central midfielder",
            Self::AttackingMidfielder => "Attacking midfielder",
            Self::LeftWing => "Left winger",
            Self::RightWing => "Right winger",
            Self::Striker => "Striker",
        }
    }

    /// Attribute weights, in [`Attributes::entries`] order, for ability scoring.
    fn weights(self) -> [u32; 15] {
        let mut weights = match self.group() {
            PositionGroup::Goalkeeper => {
                // Fin, Pas, Dri, Tac, Mar, Cro, Gk, Dec, Vis, Com, Wor, Lea, Pac, Sta, Str
                [0, 1, 0, 0, 0, 0, 8, 3, 1, 3, 1, 2, 1, 1, 1]
            }
            PositionGroup::Defence => [0, 1, 0, 4, 4, 1, 0, 2, 0, 2, 1, 1, 2, 1, 2],
            PositionGroup::Midfield => [1, 4, 2, 1, 0, 1, 0, 2, 4, 1, 2, 1, 1, 3, 0],
            PositionGroup::Attack => [4, 1, 3, 0, 0, 1, 0, 1, 1, 3, 0, 0, 3, 1, 1],
        };

        match self {
            Self::LeftBack | Self::RightBack => {
                weights[4] -= 1;
                weights[5] += 2;
                weights[12] += 1;
            }
            Self::CentreBack => {
                weights[3] += 1;
                weights[5] -= 1;
                weights[14] += 1;
            }
            Self::DefensiveMidfielder => {
                weights[3] += 1;
                weights[8] -= 1;
            }
            Self::AttackingMidfielder => {
                weights[2] += 1;
                weights[3] -= 1;
                weights[8] += 1;
            }
            Self::LeftWing | Self::RightWing => {
                weights[5] += 1;
                weights[12] += 1;
                weights[14] -= 1;
            }
            Self::Striker => {
                weights[0] += 1;
                weights[7] += 1;
            }
            Self::Goalkeeper | Self::CentreMidfielder => {}
        }

        weights
    }
}

/// The story a generated player is meant to tell. The editor shows this; the
/// match engine never branches on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerArchetype {
    /// 16–19, electric, and already close to the first team.
    Wonderkid,
    /// 33+, brilliant in the box, no longer able to run.
    CultHero,
    /// Lives on the shoulder of the last defender; almost nothing else.
    Poacher,
    /// Good player, no club, suspiciously cheap wages.
    FreeAgentBargain,
    /// A teenager with room to grow.
    AcademyGraduate,
    /// The best player at a big club.
    Star,
    /// Honest professional.
    SquadPlayer,
}

impl PlayerArchetype {
    /// Stable string used by JSON and SQLite.
    pub fn code(self) -> &'static str {
        match self {
            Self::Wonderkid => "wonderkid",
            Self::CultHero => "cult_hero",
            Self::Poacher => "poacher",
            Self::FreeAgentBargain => "free_agent_bargain",
            Self::AcademyGraduate => "academy_graduate",
            Self::Star => "star",
            Self::SquadPlayer => "squad_player",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "wonderkid" => Some(Self::Wonderkid),
            "cult_hero" => Some(Self::CultHero),
            "poacher" => Some(Self::Poacher),
            "free_agent_bargain" => Some(Self::FreeAgentBargain),
            "academy_graduate" => Some(Self::AcademyGraduate),
            "star" => Some(Self::Star),
            "squad_player" => Some(Self::SquadPlayer),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn balanced(value: u8) -> Attributes {
        Attributes {
            finishing: value,
            passing: value,
            dribbling: value,
            tackling: value,
            marking: value,
            crossing: value,
            goalkeeping: value,
            decisions: value,
            vision: value,
            composure: value,
            work_rate: value,
            leadership: value,
            pace: value,
            stamina: value,
            strength: value,
        }
    }

    #[test]
    fn positions_round_trip_through_codes() {
        let positions = [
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
        for position in positions {
            assert_eq!(Position::from_code(position.code()), Some(position));
            assert!(!position.label().is_empty());
        }
    }

    #[test]
    fn archetypes_round_trip_through_codes() {
        let archetypes = [
            PlayerArchetype::Wonderkid,
            PlayerArchetype::CultHero,
            PlayerArchetype::Poacher,
            PlayerArchetype::FreeAgentBargain,
            PlayerArchetype::AcademyGraduate,
            PlayerArchetype::Star,
            PlayerArchetype::SquadPlayer,
        ];
        for archetype in archetypes {
            assert_eq!(
                PlayerArchetype::from_code(archetype.code()),
                Some(archetype)
            );
        }
        assert_eq!(PlayerArchetype::from_code("unknown"), None);
    }

    #[test]
    fn ability_scales_from_one_to_two_hundred() {
        assert_eq!(balanced(1).position_ability(Position::Striker), 10);
        assert_eq!(balanced(20).position_ability(Position::Striker), 200);
        assert!(balanced(15).position_ability(Position::Goalkeeper) > 100);
    }

    fn world_player(position: Position) -> crate::Player {
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        world
            .players
            .into_iter()
            .find(|player| player.position == position)
            .expect("a generated player at this position")
    }

    fn values_in_range(attributes: &Attributes) -> bool {
        attributes
            .entries()
            .iter()
            .all(|(_, value)| (MIN_ATTRIBUTE..=MAX_ATTRIBUTE).contains(value))
    }

    #[test]
    fn scaling_an_outfielder_preserves_shape_and_leaves_goalkeeping_alone() {
        let mut striker = world_player(Position::Striker);
        striker.attributes = Attributes {
            finishing: 15,
            passing: 9,
            dribbling: 14,
            tackling: 5,
            marking: 4,
            crossing: 11,
            goalkeeping: 3,
            decisions: 12,
            vision: 10,
            composure: 13,
            work_rate: 11,
            leadership: 8,
            pace: 16,
            stamina: 13,
            strength: 12,
        };
        striker.hidden.current_ability = striker.attributes.position_ability(Position::Striker);
        striker.hidden.potential = 130;
        assert!(striker.hidden.current_ability < 160);

        let achieved = scale_attributes_to_ca(&mut striker, 190);

        assert_eq!(achieved, 190);
        assert_eq!(implied_ca_from_attributes(&striker), 190);
        assert_eq!(striker.hidden.current_ability, 190);
        assert_eq!(striker.hidden.potential, 190);
        // Goalkeeping carries no outfield weight, so it is not inflated.
        assert_eq!(striker.attributes.goalkeeping, 3);
        // The striker silhouette survives: finishing still beats passing and
        // pace still beats stamina.
        assert!(striker.attributes.finishing > striker.attributes.passing);
        assert!(striker.attributes.pace > striker.attributes.stamina);
        assert!(values_in_range(&striker.attributes));
    }

    #[test]
    fn scaling_a_goalkeeper_clamps_cleanly_without_boosting_outfield_skills() {
        let mut keeper = world_player(Position::Goalkeeper);
        keeper.attributes = Attributes {
            finishing: 2,
            passing: 8,
            dribbling: 3,
            tackling: 4,
            marking: 3,
            crossing: 2,
            goalkeeping: 17,
            decisions: 12,
            vision: 7,
            composure: 14,
            work_rate: 10,
            leadership: 11,
            pace: 6,
            stamina: 12,
            strength: 13,
        };
        keeper.hidden.current_ability = keeper.attributes.position_ability(Position::Goalkeeper);
        keeper.hidden.potential = 133;
        assert!(keeper.hidden.current_ability < 160);

        let achieved = scale_attributes_to_ca(&mut keeper, 190);

        assert_eq!(achieved, 190);
        assert_eq!(implied_ca_from_attributes(&keeper), 190);
        assert!((19..=MAX_ATTRIBUTE).contains(&keeper.attributes.goalkeeping));
        // Outfield technicals carry zero goalkeeper weight and stay put.
        assert_eq!(keeper.attributes.finishing, 2);
        assert_eq!(keeper.attributes.dribbling, 3);
        assert_eq!(keeper.attributes.tackling, 4);
        assert_eq!(keeper.attributes.marking, 3);
        assert_eq!(keeper.attributes.crossing, 2);
        assert!(values_in_range(&keeper.attributes));
    }

    #[test]
    fn scaling_clamps_at_both_ends_of_the_attribute_scale() {
        let mut player = world_player(Position::CentreBack);

        player.attributes = balanced(20);
        player.hidden.current_ability = 200;
        let lowered = scale_attributes_to_ca(&mut player, 1);
        assert!(lowered >= 10, "the 1-20 scale bottoms out at 10 CA");
        assert!(values_in_range(&player.attributes));

        player.attributes = balanced(1);
        player.hidden.current_ability = 10;
        let raised = scale_attributes_to_ca(&mut player, 200);
        assert_eq!(raised, 200);
        assert!(values_in_range(&player.attributes));
    }

    #[test]
    fn out_of_range_attributes_are_detected() {
        assert!(balanced(10).first_invalid().is_none());

        let mut invalid = balanced(10);
        invalid.pace = 0;
        assert_eq!(invalid.first_invalid(), Some(("Pace", 0)));

        let hidden = HiddenAttributes {
            current_ability: 120,
            potential: 180,
            consistency: 14,
            injury_proneness: 21,
        };
        assert_eq!(hidden.first_invalid(), Some(("Injury proneness", 21)));
    }
}
