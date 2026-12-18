//! Unlockable run modifiers and one-match shop boosters.
//!
//! Modifiers are Vampire-Survivors-style toggles chosen before a run. They
//! stack for a combined Hall-of-Fame score multiplier and are persisted on the
//! active run and its Hall of Fame entry.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunModifier {
    HyperMode,
    HighStakes,
    GreedMode,
    ChaosOverdrive,
    NoSafetyNet,
}

impl RunModifier {
    pub const ALL: [Self; 5] = [
        Self::HyperMode,
        Self::HighStakes,
        Self::GreedMode,
        Self::ChaosOverdrive,
        Self::NoSafetyNet,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::HyperMode => "hyper_mode",
            Self::HighStakes => "high_stakes",
            Self::GreedMode => "greed_mode",
            Self::ChaosOverdrive => "chaos_overdrive",
            Self::NoSafetyNet => "no_safety_net",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|entry| entry.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::HyperMode => "HYPER MODE",
            Self::HighStakes => "HIGH STAKES",
            Self::GreedMode => "GREED MODE",
            Self::ChaosOverdrive => "CHAOS OVERDRIVE",
            Self::NoSafetyNet => "NO SAFETY NET",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::HyperMode => "⚡",
            Self::HighStakes => "💀",
            Self::GreedMode => "🎰",
            Self::ChaosOverdrive => "🌪️",
            Self::NoSafetyNet => "💎",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::HyperMode => {
                "+35% Combo gain · +25% Chips · opponents +1.5 OVR · +20% Score Multiplier"
            }
            Self::HighStakes => {
                "Start with -1 Heart (min 1) · opponents +2.5 OVR · +1 free Draft Reroll per match · +50% Score Multiplier"
            }
            Self::GreedMode => {
                "+40% Chips earned · Shop prices +25% · opponents +1.5 OVR · +25% Score Multiplier"
            }
            Self::ChaosOverdrive => {
                "Higher card, penalty, and woodwork chaos for both teams · +35% Score Multiplier"
            }
            Self::NoSafetyNet => {
                "Medical Hearts disabled in Shop · +60% Score Multiplier"
            }
        }
    }

    pub const fn unlock_hint(self) -> &'static str {
        match self {
            Self::HyperMode => "Beat the Match 5 Boss",
            Self::HighStakes => "Beat the Match 15 Boss",
            Self::GreedMode => "Complete the High Roller challenge",
            Self::ChaosOverdrive => "Forge 2+ Evolutions in one run",
            Self::NoSafetyNet => "Clear Match 15 with 3 different archetypes",
        }
    }

    pub const fn score_multiplier(self) -> f32 {
        match self {
            Self::HyperMode => 1.20,
            Self::HighStakes => 1.50,
            Self::GreedMode => 1.25,
            Self::ChaosOverdrive => 1.35,
            Self::NoSafetyNet => 1.60,
        }
    }

    pub const fn chip_multiplier(self) -> f32 {
        match self {
            Self::HyperMode => 1.25,
            Self::GreedMode => 1.40,
            _ => 1.0,
        }
    }

    pub const fn combo_multiplier(self) -> f32 {
        match self {
            Self::HyperMode => 1.35,
            _ => 1.0,
        }
    }

    pub const fn shop_price_multiplier(self) -> f32 {
        match self {
            Self::GreedMode => 1.25,
            _ => 1.0,
        }
    }

    pub const fn opponent_ovr_bonus(self) -> f32 {
        match self {
            Self::HyperMode | Self::GreedMode => 1.5,
            Self::HighStakes => 2.5,
            _ => 0.0,
        }
    }
}

/// Rotating one-match shop booster. Max one active per fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoosterKind {
    HotStart,
    OverdriveSerum,
    BossBreaker,
}

impl BoosterKind {
    pub const ALL: [Self; 3] = [Self::HotStart, Self::OverdriveSerum, Self::BossBreaker];

    pub const fn code(self) -> &'static str {
        match self {
            Self::HotStart => "hot_start",
            Self::OverdriveSerum => "overdrive_serum",
            Self::BossBreaker => "boss_breaker",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|entry| entry.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::HotStart => "Hot Start",
            Self::OverdriveSerum => "Overdrive Serum",
            Self::BossBreaker => "Boss Breaker",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::HotStart => "🔥",
            Self::OverdriveSerum => "🧪",
            Self::BossBreaker => "💥",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::HotStart => "Start the next match at x4 Combo.",
            Self::OverdriveSerum => "Guaranteed Fever Time at 60' next match.",
            Self::BossBreaker => "+2 to all attributes for every player next match.",
        }
    }

    pub const fn cost(self) -> u32 {
        match self {
            Self::HotStart => 700,
            Self::OverdriveSerum => 900,
            Self::BossBreaker => 1_100,
        }
    }
}

/// Gradual match-stage payout curve. Early matches deliberately pay little so
/// a Match 1 victory cannot fund two Mythic packs.
pub fn stage_payout_multiplier(match_number: u32) -> f32 {
    match match_number {
        0..=2 => 0.20,
        3..=5 => 0.65,
        6..=10 => 1.0,
        _ => 1.25,
    }
}
