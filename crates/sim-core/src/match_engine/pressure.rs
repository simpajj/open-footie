//! Live player pressure: dramatic swings that stay modest and deterministic.
//!
//! Pressure is an integer ledger per player. It moves with match events, decays
//! on calm minutes, and derives a presentation-friendly [`PressureState`].
//! Nothing in this module consumes RNG; the match engine applies the derived
//! state as a small symmetric multiplier on existing probabilities.

use serde::{Deserialize, Serialize};

/// At or below this value a player is rattled.
pub const RATTLED_THRESHOLD: i16 = -50;
/// At or above this value a player is locked in.
pub const LOCKED_IN_THRESHOLD: i16 = 50;
/// Hard clamp for the pressure ledger.
pub const PRESSURE_LIMIT: i16 = 100;
/// Calm minutes needed to drift from ±50 back to composed (17 calm minutes).
pub const PRESSURE_DECAY_PER_MINUTE: i16 = 3;
/// A high-leadership captain speeds a rattled teammate's recovery.
pub const CAPTAIN_RECOVERY_DECAY: i16 = 5;
/// Symmetric attribute swing for rattled / locked-in players.
pub const PRESSURE_ATTRIBUTE_SWING: f32 = 0.05;
/// Rattled players give away slightly more fouls.
pub const RATTLED_FOUL_RISK: f32 = 1.12;
/// Hot Heads accumulate negative pressure faster.
pub const HOT_HEAD_NEGATIVE_MULTIPLIER: f32 = 1.35;
/// Big Game Players accumulate positive pressure faster in high-stakes matches.
pub const BIG_GAME_POSITIVE_MULTIPLIER: f32 = 1.30;
/// Captain leadership at or above this level gives the full leadership aura.
pub const CAPTAIN_LEADERSHIP_THRESHOLD: u8 = 14;

/// A player's live emotional state, derived from the integer pressure ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PressureState {
    Composed,
    Rattled,
    LockedIn,
}

impl PressureState {
    pub const fn from_pressure(pressure: i16) -> Self {
        if pressure <= RATTLED_THRESHOLD {
            Self::Rattled
        } else if pressure >= LOCKED_IN_THRESHOLD {
            Self::LockedIn
        } else {
            Self::Composed
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Composed => "composed",
            Self::Rattled => "rattled",
            Self::LockedIn => "locked_in",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Composed => "Composed",
            Self::Rattled => "Rattled",
            Self::LockedIn => "Locked In",
        }
    }

    /// Symmetric multiplier on composure, decisions, finishing, and keeping.
    pub const fn attribute_factor(self) -> f32 {
        match self {
            Self::Rattled => 1.0 - PRESSURE_ATTRIBUTE_SWING,
            Self::LockedIn => 1.0 + PRESSURE_ATTRIBUTE_SWING,
            Self::Composed => 1.0,
        }
    }

    /// Slightly higher foul risk when a player is rattled.
    pub const fn foul_risk_factor(self) -> f32 {
        match self {
            Self::Rattled => RATTLED_FOUL_RISK,
            Self::Composed | Self::LockedIn => 1.0,
        }
    }
}

/// The decisive trigger that pushed a player into a new pressure state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PressureTrigger {
    Goal,
    Assist,
    BigSave,
    DuelsWon,
    TeamGoal,
    YellowCard,
    BigChanceMissed,
    ConcededGoal,
    QuickGoalsConceded,
    DuelsLost,
    Composure,
}

impl PressureTrigger {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Goal => "goal",
            Self::Assist => "assist",
            Self::BigSave => "big_save",
            Self::DuelsWon => "duels_won",
            Self::TeamGoal => "team_goal",
            Self::YellowCard => "yellow_card",
            Self::BigChanceMissed => "big_chance_missed",
            Self::ConcededGoal => "conceded_goal",
            Self::QuickGoalsConceded => "quick_goals_conceded",
            Self::DuelsLost => "duels_lost",
            Self::Composure => "composure",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Goal => "goal",
            Self::Assist => "assist",
            Self::BigSave => "big save",
            Self::DuelsWon => "duels won",
            Self::TeamGoal => "team goal",
            Self::YellowCard => "yellow card",
            Self::BigChanceMissed => "missed big chance",
            Self::ConcededGoal => "goal conceded",
            Self::QuickGoalsConceded => "quick goals conceded",
            Self::DuelsLost => "duels lost",
            Self::Composure => "composure",
        }
    }
}

/// Clamp a pressure delta after modifiers.
pub fn clamp_pressure(value: i32) -> i16 {
    value.clamp(-i32::from(PRESSURE_LIMIT), i32::from(PRESSURE_LIMIT)) as i16
}

/// How strongly a high-leadership captain dampens a teammate's negative spike.
///
/// Returns `1.0` when leadership is below the threshold. At 14 leadership the
/// spike is 90% of normal; at 20 it is 75%.
pub fn captain_dampen_factor(leadership: u8) -> f32 {
    if leadership < CAPTAIN_LEADERSHIP_THRESHOLD {
        return 1.0;
    }
    let excess = f32::from(leadership - 10);
    (1.0 - excess * 0.025).clamp(0.75, 0.90)
}

/// Apply a multiplier to a signed delta, rounding away from zero for symmetry.
pub fn scale_delta(delta: i32, factor: f32) -> i32 {
    let scaled = delta as f32 * factor;
    if scaled < 0.0 {
        -(-scaled).round() as i32
    } else {
        scaled.round() as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_thresholds_and_codes_are_stable() {
        assert_eq!(PressureState::from_pressure(-50), PressureState::Rattled);
        assert_eq!(PressureState::from_pressure(-49), PressureState::Composed);
        assert_eq!(PressureState::from_pressure(49), PressureState::Composed);
        assert_eq!(PressureState::from_pressure(50), PressureState::LockedIn);
        assert_eq!(PressureState::Rattled.code(), "rattled");
        assert_eq!(PressureState::LockedIn.code(), "locked_in");
        assert!((PressureState::Rattled.attribute_factor() - 0.95).abs() < 0.001);
        assert!((PressureState::LockedIn.attribute_factor() - 1.05).abs() < 0.001);
        assert!(PressureState::Rattled.foul_risk_factor() > 1.0);
    }

    #[test]
    fn captain_dampening_scales_with_high_leadership() {
        assert_eq!(captain_dampen_factor(10), 1.0);
        assert_eq!(captain_dampen_factor(13), 1.0);
        assert!((captain_dampen_factor(14) - 0.90).abs() < 0.001);
        assert!((captain_dampen_factor(20) - 0.75).abs() < 0.001);
        assert!(captain_dampen_factor(20) < captain_dampen_factor(14));
    }
}
