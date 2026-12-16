//! Shared positional familiarity and retraining progress.
//!
//! One pure model feeds the match engine, AI/user lineup selection, depth
//! charts, and the UI. Keeping the tiers and multipliers here means a player is
//! never judged differently by two screens.

use serde::{Deserialize, Serialize};

use crate::attributes::Position;
use crate::world::Player;

/// How comfortable a player is in a formation slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionalFamiliarityTier {
    Natural,
    Secondary,
    Adjacent,
    Unfamiliar,
}

impl PositionalFamiliarityTier {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::Secondary => "secondary",
            Self::Adjacent => "adjacent",
            Self::Unfamiliar => "unfamiliar",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Natural => "Natural",
            Self::Secondary => "Accomplished",
            Self::Adjacent => "Adjacent",
            Self::Unfamiliar => "Unfamiliar",
        }
    }
}

/// Tier plus the multiplier applied to the player's match contribution.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionalFamiliarity {
    pub tier: PositionalFamiliarityTier,
    pub multiplier: f32,
}

impl PositionalFamiliarity {
    const fn new(tier: PositionalFamiliarityTier, multiplier: f32) -> Self {
        Self { tier, multiplier }
    }

    pub fn is_natural(self) -> bool {
        self.tier == PositionalFamiliarityTier::Natural
    }
}

pub const NATURAL_MULTIPLIER: f32 = 1.00;
pub const SECONDARY_MULTIPLIER: f32 = 0.93;
pub const ADJACENT_MULTIPLIER: f32 = 0.82;
pub const UNFAMILIAR_MULTIPLIER: f32 = 0.65;
pub const GOALKEEPER_MISMATCH_MULTIPLIER: f32 = 0.40;

/// Positions a natural role can cover with light adjustment. These pairs are
/// intentionally symmetric: football is not directional (DR covers DL just as
/// DL covers DR).
pub fn adjacent_positions(position: Position) -> &'static [Position] {
    use Position::*;
    match position {
        Goalkeeper => &[],
        CentreBack => &[LeftBack, RightBack, DefensiveMidfielder],
        LeftBack => &[RightBack, CentreBack, LeftWing, CentreMidfielder],
        RightBack => &[LeftBack, CentreBack, RightWing, CentreMidfielder],
        DefensiveMidfielder => &[CentreBack, CentreMidfielder, AttackingMidfielder],
        CentreMidfielder => &[
            DefensiveMidfielder,
            AttackingMidfielder,
            LeftWing,
            RightWing,
            LeftBack,
            RightBack,
        ],
        AttackingMidfielder => &[
            CentreMidfielder,
            DefensiveMidfielder,
            LeftWing,
            RightWing,
            Striker,
        ],
        LeftWing => &[
            RightWing,
            AttackingMidfielder,
            CentreMidfielder,
            Striker,
            LeftBack,
        ],
        RightWing => &[
            LeftWing,
            AttackingMidfielder,
            CentreMidfielder,
            Striker,
            RightBack,
        ],
        Striker => &[AttackingMidfielder, LeftWing, RightWing],
    }
}

/// Default secondary roles for a generated or imported player. New players
/// start with realistic cover instead of a completely blank map.
pub fn default_secondary_positions(position: Position) -> Vec<Position> {
    use Position::*;
    match position {
        Goalkeeper => Vec::new(),
        CentreBack => vec![DefensiveMidfielder],
        LeftBack => vec![LeftWing, CentreMidfielder],
        RightBack => vec![RightWing, CentreMidfielder],
        DefensiveMidfielder => vec![CentreBack, CentreMidfielder],
        CentreMidfielder => vec![DefensiveMidfielder, AttackingMidfielder],
        AttackingMidfielder => vec![CentreMidfielder, Striker],
        LeftWing => vec![CentreMidfielder, Striker],
        RightWing => vec![CentreMidfielder, Striker],
        Striker => vec![AttackingMidfielder],
    }
}

/// Younger players start with one secondary role and expand as they mature.
pub fn seeded_secondary_positions(position: Position, age: u8) -> Vec<Position> {
    let mut roles = default_secondary_positions(position);
    if age <= 20 {
        roles.truncate(1);
    }
    roles
}

/// Pure familiarity lookup for a natural position, secondary list, and slot.
pub fn positional_familiarity_for(
    natural: Position,
    secondary_positions: &[Position],
    slot: Position,
) -> PositionalFamiliarity {
    // A goalkeeper is a specialist: playing an outfielder in goal (or a keeper
    // outfield) is always the harshest mismatch.
    if (natural == Position::Goalkeeper) != (slot == Position::Goalkeeper) {
        return PositionalFamiliarity::new(
            PositionalFamiliarityTier::Unfamiliar,
            GOALKEEPER_MISMATCH_MULTIPLIER,
        );
    }
    if natural == slot {
        return PositionalFamiliarity::new(PositionalFamiliarityTier::Natural, NATURAL_MULTIPLIER);
    }
    if secondary_positions.contains(&slot) {
        return PositionalFamiliarity::new(
            PositionalFamiliarityTier::Secondary,
            SECONDARY_MULTIPLIER,
        );
    }
    if adjacent_positions(natural).contains(&slot) {
        return PositionalFamiliarity::new(
            PositionalFamiliarityTier::Adjacent,
            ADJACENT_MULTIPLIER,
        );
    }
    PositionalFamiliarity::new(PositionalFamiliarityTier::Unfamiliar, UNFAMILIAR_MULTIPLIER)
}

/// The single shared familiarity helper used across the simulation.
pub fn positional_familiarity(player: &Player, slot: Position) -> PositionalFamiliarity {
    positional_familiarity_for(player.position, &player.secondary_positions, slot)
}

/// Weekly retraining progress without the match-minutes bonus.
///
/// Calibrated so adjacent retraining finishes in roughly 12–20 weeks and a
/// distant conversion in roughly 28–45 weeks at typical club infrastructure.
pub fn retraining_weekly_gain(
    player: &Player,
    target: Position,
    training_level: u8,
    first_team_coach: u8,
    match_minutes: u16,
) -> f32 {
    let familiarity = positional_familiarity(player, target);
    if matches!(
        familiarity.tier,
        PositionalFamiliarityTier::Natural | PositionalFamiliarityTier::Secondary
    ) {
        return 0.0;
    }
    let adjacent = familiarity.tier == PositionalFamiliarityTier::Adjacent;
    let base = match (adjacent, player.age) {
        (true, 0..=23) => 8.5,
        (true, 24..=29) => 6.8,
        (true, _) => 5.4,
        (false, 0..=23) => 3.4,
        (false, 24..=29) => 2.7,
        (false, _) => 2.2,
    };
    let infrastructure = (0.70
        + f32::from(training_level.min(crate::operations::MAX_FACILITY_LEVEL)) * 0.035
        + f32::from(first_team_coach.min(20)) * 0.018)
        .clamp(0.70, 1.50);
    let minute_bonus = (f32::from(match_minutes.min(90)) / 90.0) * 2.5;
    base * infrastructure + minute_bonus
}

/// Estimated weeks to completion using the current club infrastructure and
/// zero match-minutes bonus. Used by the player profile's pace hint.
pub fn retraining_estimated_weeks(
    player: &Player,
    target: Position,
    training_level: u8,
    first_team_coach: u8,
) -> u8 {
    let gain = retraining_weekly_gain(player, target, training_level, first_team_coach, 0);
    if gain <= 0.0 {
        return 0;
    }
    let remaining = (100.0 - f32::from(player.retraining_progress.max(0))).max(0.0);
    if remaining <= 0.0 {
        return 0;
    }
    (remaining / gain).ceil().clamp(1.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn familiarity_tiers_match_the_calibrated_multipliers() {
        let natural = positional_familiarity_for(
            Position::LeftBack,
            &[Position::LeftWing],
            Position::LeftBack,
        );
        assert_eq!(natural.tier, PositionalFamiliarityTier::Natural);
        assert!((natural.multiplier - 1.0).abs() < f32::EPSILON);

        let secondary = positional_familiarity_for(
            Position::LeftBack,
            &[Position::LeftWing],
            Position::LeftWing,
        );
        assert_eq!(secondary.tier, PositionalFamiliarityTier::Secondary);
        assert!((secondary.multiplier - 0.93).abs() < f32::EPSILON);

        let adjacent = positional_familiarity_for(
            Position::RightBack,
            &[Position::RightWing],
            Position::LeftBack,
        );
        assert_eq!(adjacent.tier, PositionalFamiliarityTier::Adjacent);
        assert!((adjacent.multiplier - 0.82).abs() < f32::EPSILON);

        let unfamiliar = positional_familiarity_for(Position::CentreBack, &[], Position::Striker);
        assert_eq!(unfamiliar.tier, PositionalFamiliarityTier::Unfamiliar);
        assert!((unfamiliar.multiplier - 0.65).abs() < f32::EPSILON);

        let keeper_mismatch = positional_familiarity_for(
            Position::Striker,
            &[Position::Goalkeeper],
            Position::Goalkeeper,
        );
        assert_eq!(keeper_mismatch.tier, PositionalFamiliarityTier::Unfamiliar);
        assert!((keeper_mismatch.multiplier - 0.40).abs() < f32::EPSILON);
    }

    #[test]
    fn retraining_pace_is_adjacent_faster_than_distant() {
        let mut player = crate::generate_world(&crate::WorldGenConfig::default())
            .players
            .into_iter()
            .find(|player| player.position == Position::CentreMidfielder)
            .expect("generated midfielder");
        player.secondary_positions = vec![Position::DefensiveMidfielder];
        player.age = 25;
        let adjacent = retraining_estimated_weeks(&player, Position::LeftWing, 5, 10);
        let distant = retraining_estimated_weeks(&player, Position::Striker, 5, 10);
        assert!((11..=20).contains(&adjacent), "adjacent pace {adjacent}");
        assert!((28..=45).contains(&distant), "distant pace {distant}");
        assert!(adjacent + 10 < distant);
    }

    #[test]
    fn retraining_weekly_gain_rewards_age_and_match_minutes() {
        let mut player = crate::generate_world(&crate::WorldGenConfig::default())
            .players
            .into_iter()
            .find(|player| player.position == Position::CentreMidfielder)
            .expect("generated midfielder");
        player.secondary_positions = vec![Position::DefensiveMidfielder];
        player.age = 22;
        let young = retraining_weekly_gain(&player, Position::LeftWing, 5, 10, 0);
        let with_minutes = retraining_weekly_gain(&player, Position::LeftWing, 5, 10, 90);
        assert!(with_minutes > young + 1.5);
        player.age = 31;
        let veteran = retraining_weekly_gain(&player, Position::LeftWing, 5, 10, 0);
        assert!(young > veteran);
        let basic = retraining_weekly_gain(&player, Position::LeftWing, 2, 4, 0);
        let elite = retraining_weekly_gain(&player, Position::LeftWing, 10, 18, 0);
        assert!(elite > basic);
    }
}
