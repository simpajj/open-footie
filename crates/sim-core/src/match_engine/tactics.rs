//! Tactical instructions and the shapes they produce.
//!
//! Tactics are plain data. The engine reads small bias helpers from them rather
//! than branching on hard-coded strings, which keeps the match maths tunable and
//! the UI free to describe the same choices in its own words.

use serde::{Deserialize, Serialize};

use crate::attributes::{Position, PositionGroup};

/// The line a formation slot belongs to. Wing-backs are defenders by trade but
/// count as midfielders in a 3-5-2, which is why this is separate from
/// [`Position::group`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FormationLine {
    Goalkeeper,
    Defence,
    Midfield,
    Attack,
}

/// One place in the starting XI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FormationSlot {
    pub position: Position,
    pub line: FormationLine,
    /// `0` = left, `1` = centre, `2` = right.
    pub lane: u8,
}

impl FormationSlot {
    const fn new(position: Position, line: FormationLine, lane: u8) -> Self {
        Self {
            position,
            line,
            lane,
        }
    }

    /// How well a player's natural position fits this slot. `1.0` is a perfect
    /// fit, `0.0` means never use this player here.
    pub fn positional_fit(self, actual: Position) -> f32 {
        if self.position == actual {
            return 1.0;
        }
        let expected_group = self.position.group();
        let actual_group = actual.group();
        let base: f32 = match (expected_group, actual_group) {
            (PositionGroup::Goalkeeper, PositionGroup::Goalkeeper) => 1.0,
            (PositionGroup::Goalkeeper, _) | (_, PositionGroup::Goalkeeper) => 0.0,
            (PositionGroup::Defence, PositionGroup::Defence) => 0.72,
            (PositionGroup::Defence, PositionGroup::Midfield) => 0.52,
            (PositionGroup::Defence, PositionGroup::Attack) => 0.12,
            (PositionGroup::Midfield, PositionGroup::Defence) => 0.58,
            (PositionGroup::Midfield, PositionGroup::Midfield) => 0.78,
            (PositionGroup::Midfield, PositionGroup::Attack) => 0.60,
            (PositionGroup::Attack, PositionGroup::Defence) => 0.08,
            (PositionGroup::Attack, PositionGroup::Midfield) => 0.56,
            (PositionGroup::Attack, PositionGroup::Attack) => 0.80,
        };

        // A few pairs deserve a little more credit than their broad group.
        let bump = match (self.position, actual) {
            (Position::LeftBack, Position::RightBack)
            | (Position::RightBack, Position::LeftBack) => 0.14,
            (Position::LeftBack, Position::LeftWing)
            | (Position::RightBack, Position::RightWing) => 0.10,
            (Position::DefensiveMidfielder, Position::CentreBack)
            | (Position::CentreBack, Position::DefensiveMidfielder) => 0.16,
            (Position::CentreMidfielder, Position::AttackingMidfielder)
            | (Position::AttackingMidfielder, Position::CentreMidfielder) => 0.12,
            (Position::LeftWing, Position::AttackingMidfielder)
            | (Position::RightWing, Position::AttackingMidfielder) => 0.08,
            (Position::Striker, Position::AttackingMidfielder) => 0.10,
            _ => 0.0,
        };

        (base + bump).min(1.0)
    }
}

/// Supported formations. Each returns exactly eleven slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Formation {
    #[serde(rename = "4-4-2")]
    FourFourTwo,
    #[serde(rename = "4-3-3")]
    FourThreeThree,
    #[serde(rename = "3-5-2")]
    ThreeFiveTwo,
    #[serde(rename = "4-2-3-1")]
    FourTwoThreeOne,
}

impl Formation {
    pub const ALL: [Self; 4] = [
        Self::FourFourTwo,
        Self::FourThreeThree,
        Self::ThreeFiveTwo,
        Self::FourTwoThreeOne,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::FourFourTwo => "4-4-2",
            Self::FourThreeThree => "4-3-3",
            Self::ThreeFiveTwo => "3-5-2",
            Self::FourTwoThreeOne => "4-2-3-1",
        }
    }

    pub const fn slots(self) -> &'static [FormationSlot; 11] {
        match self {
            Self::FourFourTwo => &FOUR_FOUR_TWO,
            Self::FourThreeThree => &FOUR_THREE_THREE,
            Self::ThreeFiveTwo => &THREE_FIVE_TWO,
            Self::FourTwoThreeOne => &FOUR_TWO_THREE_ONE,
        }
    }

    pub fn count(self, line: FormationLine) -> u8 {
        self.slots().iter().filter(|slot| slot.line == line).count() as u8
    }

    pub fn defenders(self) -> u8 {
        self.count(FormationLine::Defence)
    }

    pub fn midfielders(self) -> u8 {
        self.count(FormationLine::Midfield)
    }

    pub fn forwards(self) -> u8 {
        self.count(FormationLine::Attack)
    }

    /// Small shape multipliers. They are deliberately gentle: shape should tilt
    /// a match, not decide it before kick-off.
    pub(crate) fn attack_factor(self) -> f32 {
        0.96 + 0.02 * f32::from(self.forwards())
    }

    pub(crate) fn midfield_factor(self) -> f32 {
        0.95 + 0.0125 * f32::from(self.midfielders())
    }

    pub(crate) fn defence_factor(self) -> f32 {
        0.97 + 0.0075 * f32::from(self.defenders())
    }

    /// A rough width measure used when choosing a passing lane.
    pub(crate) fn width(self) -> f32 {
        let wide = self
            .slots()
            .iter()
            .filter(|slot| slot.line != FormationLine::Goalkeeper && slot.lane != 1)
            .count() as f32;
        (wide / 8.0).clamp(0.2, 1.0)
    }
}

const GK: FormationSlot = FormationSlot::new(Position::Goalkeeper, FormationLine::Goalkeeper, 1);

const FOUR_FOUR_TWO: [FormationSlot; 11] = [
    GK,
    FormationSlot::new(Position::LeftBack, FormationLine::Defence, 0),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::RightBack, FormationLine::Defence, 2),
    FormationSlot::new(Position::LeftWing, FormationLine::Midfield, 0),
    FormationSlot::new(Position::CentreMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::CentreMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::RightWing, FormationLine::Midfield, 2),
    FormationSlot::new(Position::Striker, FormationLine::Attack, 1),
    FormationSlot::new(Position::Striker, FormationLine::Attack, 1),
];

const FOUR_THREE_THREE: [FormationSlot; 11] = [
    GK,
    FormationSlot::new(Position::LeftBack, FormationLine::Defence, 0),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::RightBack, FormationLine::Defence, 2),
    FormationSlot::new(Position::CentreMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::CentreMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::AttackingMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::LeftWing, FormationLine::Attack, 0),
    FormationSlot::new(Position::Striker, FormationLine::Attack, 1),
    FormationSlot::new(Position::RightWing, FormationLine::Attack, 2),
];

const THREE_FIVE_TWO: [FormationSlot; 11] = [
    GK,
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::LeftBack, FormationLine::Midfield, 0),
    FormationSlot::new(Position::RightBack, FormationLine::Midfield, 2),
    FormationSlot::new(Position::CentreMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::CentreMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::AttackingMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::Striker, FormationLine::Attack, 1),
    FormationSlot::new(Position::Striker, FormationLine::Attack, 1),
];

const FOUR_TWO_THREE_ONE: [FormationSlot; 11] = [
    GK,
    FormationSlot::new(Position::LeftBack, FormationLine::Defence, 0),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::CentreBack, FormationLine::Defence, 1),
    FormationSlot::new(Position::RightBack, FormationLine::Defence, 2),
    FormationSlot::new(Position::DefensiveMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::DefensiveMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::LeftWing, FormationLine::Midfield, 0),
    FormationSlot::new(Position::AttackingMidfielder, FormationLine::Midfield, 1),
    FormationSlot::new(Position::RightWing, FormationLine::Midfield, 2),
    FormationSlot::new(Position::Striker, FormationLine::Attack, 1),
];

/// How hard the team pushes forward.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mentality {
    Defensive,
    Balanced,
    Attacking,
    Overload,
}

impl Mentality {
    pub const ALL: [Self; 4] = [
        Self::Defensive,
        Self::Balanced,
        Self::Attacking,
        Self::Overload,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Defensive => "Defensive",
            Self::Balanced => "Balanced",
            Self::Attacking => "Attacking",
            Self::Overload => "Overload",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Defensive => "defensive",
            Self::Balanced => "balanced",
            Self::Attacking => "attacking",
            Self::Overload => "overload",
        }
    }

    pub(crate) fn shot_bias(self) -> f32 {
        match self {
            Self::Defensive => 0.85,
            Self::Balanced => 1.0,
            Self::Attacking => 1.06,
            Self::Overload => 1.10,
        }
    }

    pub(crate) fn progression_bias(self) -> f32 {
        match self {
            Self::Defensive => 0.85,
            Self::Balanced => 1.0,
            Self::Attacking => 1.06,
            Self::Overload => 1.14,
        }
    }

    pub(crate) fn completion_bias(self) -> f32 {
        match self {
            Self::Defensive => 0.02,
            Self::Balanced => 0.0,
            Self::Attacking => -0.01,
            Self::Overload => -0.035,
        }
    }

    /// Multiplier on the quality of chances the opponent creates. Committing
    /// bodies forward leaves space behind, so this rises with mentality.
    pub(crate) fn exposure(self) -> f32 {
        match self {
            Self::Defensive => 0.90,
            Self::Balanced => 1.0,
            Self::Attacking => 1.02,
            Self::Overload => 1.06,
        }
    }

    pub(crate) fn stamina_bias(self) -> f32 {
        match self {
            Self::Defensive => 0.95,
            Self::Balanced => 1.0,
            Self::Attacking => 1.04,
            Self::Overload => 1.08,
        }
    }

    pub(crate) fn is_aggressive(self) -> bool {
        matches!(self, Self::Attacking | Self::Overload)
    }

    pub(crate) fn is_counter_ready(self) -> bool {
        matches!(self, Self::Defensive | Self::Balanced)
    }
}

/// What the team does with the ball.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassingStyle {
    Short,
    Mixed,
    Direct,
}

impl PassingStyle {
    pub const ALL: [Self; 3] = [Self::Short, Self::Mixed, Self::Direct];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Short => "Short",
            Self::Mixed => "Mixed",
            Self::Direct => "Direct",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Mixed => "mixed",
            Self::Direct => "direct",
        }
    }

    pub(crate) fn completion_bonus(self) -> f32 {
        match self {
            Self::Short => 0.060,
            Self::Mixed => 0.0,
            Self::Direct => -0.100,
        }
    }

    pub(crate) fn shot_bias(self) -> f32 {
        match self {
            Self::Short => 0.98,
            Self::Mixed => 1.0,
            Self::Direct => 1.0,
        }
    }

    pub(crate) fn is_direct(self) -> bool {
        self == Self::Direct
    }
}

/// How aggressively the team hunts the ball.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pressing {
    Low,
    Normal,
    High,
}

impl Pressing {
    pub const ALL: [Self; 3] = [Self::Low, Self::Normal, Self::High];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Normal => "Normal",
            Self::High => "High",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Normal => "normal",
            Self::High => "high",
        }
    }

    /// Extra pressure applied to the passer's completion probability.
    pub(crate) fn pass_pressure(self) -> f32 {
        match self {
            Self::Low => 0.88,
            Self::Normal => 1.0,
            Self::High => 1.14,
        }
    }

    pub(crate) fn stamina_cost(self) -> f32 {
        match self {
            Self::Low => 0.55,
            Self::Normal => 1.0,
            Self::High => 2.55,
        }
    }

    pub(crate) fn foul_bias(self) -> f32 {
        match self {
            Self::Low => 0.78,
            Self::Normal => 1.0,
            Self::High => 1.36,
        }
    }

    /// How much the defensive block suppresses chance quality. A deep low block
    /// gives up territory but makes the chances that survive it worse.
    pub(crate) fn chance_quality(self) -> f32 {
        match self {
            Self::Low => 0.88,
            Self::Normal => 1.0,
            Self::High => 1.07,
        }
    }

    pub(crate) fn is_high(self) -> bool {
        self == Self::High
    }
}

/// How the defensive unit tracks opponents off the ball.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Marking {
    Zonal,
    Mixed,
    ManMarking,
}

impl Default for Marking {
    fn default() -> Self {
        Self::Mixed
    }
}

impl Marking {
    pub const ALL: [Self; 3] = [Self::Zonal, Self::Mixed, Self::ManMarking];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Zonal => "Zonal",
            Self::Mixed => "Mixed",
            Self::ManMarking => "Man-Marking",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Zonal => "zonal",
            Self::Mixed => "mixed",
            Self::ManMarking => "man_marking",
        }
    }

    /// Relative stamina cost of the defensive assignment. Zonal shape is
    /// economical, while man-marking chases runners all match.
    pub(crate) fn stamina_cost(self) -> f32 {
        match self {
            Self::Zonal => 0.95,
            Self::Mixed => 1.0,
            Self::ManMarking => 1.14,
        }
    }

    /// Relative foul risk of the marking scheme.
    pub(crate) fn foul_bias(self) -> f32 {
        match self {
            Self::Zonal => 0.90,
            Self::Mixed => 1.0,
            Self::ManMarking => 1.12,
        }
    }

    /// Relative booking risk once a foul is committed.
    pub(crate) fn card_bias(self) -> f32 {
        match self {
            Self::Zonal => 0.94,
            Self::Mixed => 1.0,
            Self::ManMarking => 1.06,
        }
    }

    /// Extra completion difficulty a marking scheme imposes on the attack.
    /// Positive values make the pass easier for the attack.
    pub(crate) fn pass_completion_bias(
        self,
        attack: PassingStyle,
        target_is_forward: bool,
        target_strength: f32,
    ) -> f32 {
        match (self, attack) {
            (Self::Zonal, PassingStyle::Short) => -0.038,
            (Self::Zonal, PassingStyle::Direct) => {
                if target_is_forward {
                    0.050 + 0.055 * (target_strength - 0.5).max(0.0)
                } else {
                    0.014
                }
            }
            (Self::ManMarking, PassingStyle::Direct) => {
                if target_is_forward {
                    -0.055
                } else {
                    -0.018
                }
            }
            (Self::ManMarking, PassingStyle::Short) => 0.0,
            (Self::ManMarking, PassingStyle::Mixed) => 0.0,
            _ => 0.0,
        }
    }

    /// Shot-quality modifier imposed by the marking scheme.
    pub(crate) fn shot_xg_bias(self, attack: PassingStyle, strength: f32, pace: f32) -> f32 {
        match (self, attack) {
            (Self::Zonal, PassingStyle::Short) => 0.94,
            (Self::Zonal, PassingStyle::Direct) => {
                let physical = 0.65 * (strength - 0.5).max(0.0) + 0.35 * (pace - 0.5).max(0.0);
                1.060 + 0.13 * physical
            }
            (Self::ManMarking, PassingStyle::Direct) => 0.90,
            (Self::ManMarking, PassingStyle::Short) => 1.0,
            (Self::ManMarking, PassingStyle::Mixed) => 1.0,
            _ => 1.0,
        }
    }
}

/// The complete tactical plan for one team.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tactics {
    pub formation: Formation,
    pub mentality: Mentality,
    pub passing: PassingStyle,
    pub pressing: Pressing,
    /// Defaults to [`Marking::Mixed`] so saves and packs written before the
    /// marking axis existed keep their neutral behaviour.
    #[serde(default)]
    pub marking: Marking,
}

impl Tactics {
    pub const fn new(
        formation: Formation,
        mentality: Mentality,
        passing: PassingStyle,
        pressing: Pressing,
    ) -> Self {
        Self {
            formation,
            mentality,
            passing,
            pressing,
            marking: Marking::Mixed,
        }
    }

    pub const fn with_marking(
        formation: Formation,
        mentality: Mentality,
        passing: PassingStyle,
        pressing: Pressing,
        marking: Marking,
    ) -> Self {
        Self {
            formation,
            mentality,
            passing,
            pressing,
            marking,
        }
    }

    pub const fn with_formation(formation: Formation) -> Self {
        Self {
            formation,
            mentality: Mentality::Balanced,
            passing: PassingStyle::Mixed,
            pressing: Pressing::Normal,
            marking: Marking::Mixed,
        }
    }

    pub const fn marking(self, marking: Marking) -> Self {
        Self { marking, ..self }
    }

    /// Relative chance-conversion tempo of this tactical plan. Matches apply
    /// the product for both sides equally, so open/aggressive pairings do not
    /// inflate league goal totals while relative tactical edges stay intact.
    pub(crate) fn scoring_tempo(self) -> f32 {
        let mentality = match self.mentality {
            Mentality::Defensive | Mentality::Balanced => 1.0,
            Mentality::Attacking => 0.97,
            Mentality::Overload => 0.95,
        };
        let passing = match self.passing {
            PassingStyle::Short | PassingStyle::Mixed => 1.0,
            PassingStyle::Direct => 0.96,
        };
        let pressing = match self.pressing {
            Pressing::Low | Pressing::Normal => 1.0,
            Pressing::High => 0.97,
        };
        mentality * passing * pressing
    }

    /// Aggressive high pressing wins the ball higher up the pitch.
    pub(crate) fn is_high_press_aggression(self) -> bool {
        self.pressing.is_high() && self.mentality.is_aggressive()
    }

    /// Deep, direct sides are built to punish that pressure in behind.
    pub(crate) fn is_direct_counter(self) -> bool {
        self.passing.is_direct() && self.mentality.is_counter_ready()
    }

    /// Extra space conceded in behind when a high press is stacked with an
    /// aggressive mentality. The press still wins the ball higher up the pitch,
    /// but if the first line is broken the defence is exposed.
    pub(crate) fn high_press_exposure(self) -> f32 {
        if !self.pressing.is_high() {
            return 1.0;
        }
        match self.mentality {
            Mentality::Defensive => 1.0,
            Mentality::Balanced => 1.0,
            Mentality::Attacking => 1.10,
            Mentality::Overload => 1.06,
        }
    }
}

impl Default for Tactics {
    fn default() -> Self {
        Self::with_formation(Formation::FourFourTwo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_formation_has_eleven_valid_slots() {
        for formation in Formation::ALL {
            let slots = formation.slots();
            assert_eq!(slots.len(), 11, "{} slots", formation.code());
            assert_eq!(
                slots
                    .iter()
                    .filter(|slot| slot.line == FormationLine::Goalkeeper)
                    .count(),
                1,
                "{} goalkeeper",
                formation.code()
            );
            assert_eq!(
                formation.defenders() + formation.midfielders() + formation.forwards(),
                10,
                "{} outfielders",
                formation.code()
            );
            for slot in slots {
                assert!(slot.lane < 3);
            }
        }
    }

    #[test]
    fn formation_shapes_are_distinct() {
        assert_eq!(Formation::FourFourTwo.defenders(), 4);
        assert_eq!(Formation::FourFourTwo.midfielders(), 4);
        assert_eq!(Formation::FourFourTwo.forwards(), 2);

        assert_eq!(Formation::FourThreeThree.forwards(), 3);
        assert_eq!(Formation::ThreeFiveTwo.defenders(), 3);
        assert_eq!(Formation::ThreeFiveTwo.midfielders(), 5);
        assert_eq!(Formation::FourTwoThreeOne.midfielders(), 5);
        assert_eq!(Formation::FourTwoThreeOne.forwards(), 1);

        let shapes: HashSet<_> = Formation::ALL
            .iter()
            .map(|formation| {
                (
                    formation.defenders(),
                    formation.midfielders(),
                    formation.forwards(),
                )
            })
            .collect();
        assert_eq!(shapes.len(), 4);
    }

    #[test]
    fn legacy_tactics_without_marking_default_to_mixed() {
        let json =
            r#"{"formation":"4-4-2","mentality":"balanced","passing":"mixed","pressing":"normal"}"#;
        let tactics: Tactics = serde_json::from_str(json).expect("legacy tactics deserialize");
        assert_eq!(tactics.marking, Marking::Mixed);
        assert_eq!(Tactics::default().marking, Marking::Mixed);
        let round_trip: Tactics = serde_json::from_str(
            &serde_json::to_string(&Tactics::default().marking(Marking::ManMarking))
                .expect("serialize"),
        )
        .expect("deserialize");
        assert_eq!(round_trip.marking, Marking::ManMarking);
    }

    #[test]
    fn marking_codes_and_labels_are_stable() {
        assert_eq!(Marking::Zonal.code(), "zonal");
        assert_eq!(Marking::Mixed.code(), "mixed");
        assert_eq!(Marking::ManMarking.code(), "man_marking");
        assert_eq!(Marking::ManMarking.label(), "Man-Marking");
        assert_eq!(Marking::default(), Marking::Mixed);
    }

    #[test]
    fn slot_fit_prefers_natural_roles() {
        let striker_slot = FormationSlot::new(Position::Striker, FormationLine::Attack, 1);
        assert_eq!(striker_slot.positional_fit(Position::Striker), 1.0);
        assert!(
            striker_slot.positional_fit(Position::AttackingMidfielder)
                > striker_slot.positional_fit(Position::CentreBack)
        );
        assert_eq!(
            striker_slot.positional_fit(Position::Goalkeeper),
            0.0,
            "never put a keeper up front"
        );
    }
}
