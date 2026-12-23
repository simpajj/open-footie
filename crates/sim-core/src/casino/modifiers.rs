//! Unlockable run modifiers (Oaths) and optional pre-match bounty contracts.

use serde::{Deserialize, Serialize};

use super::rpg::TrinketRarity;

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
                "+35% Stress gain · +25% Crowns · opponents +1.5 OVR · +20% Score Multiplier"
            }
            Self::HighStakes => {
                "Start with -1 Torch (min 1) · opponents +2.5 OVR · +1 free Tavern refresh per visit · +50% Score Multiplier"
            }
            Self::GreedMode => {
                "+40% Crowns earned · Tavern prices +25% · opponents +1.5 OVR · +25% Score Multiplier"
            }
            Self::ChaosOverdrive => {
                "More fouls, cards, and wounds for both teams · +35% Score Multiplier"
            }
            Self::NoSafetyNet => {
                "Relight Torch disabled · +60% Score Multiplier"
            }
        }
    }

    pub const fn unlock_hint(self) -> &'static str {
        match self {
            Self::HyperMode => "Defeat the Match 5 Boss",
            Self::HighStakes => "Defeat the Match 15 Boss",
            Self::GreedMode => "Hold 1,500+ Crowns at once",
            Self::ChaosOverdrive => "Trigger 3 Blood Bonds in one run",
            Self::NoSafetyNet => "Clear Match 15 with 3 different Guilds",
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

    pub const fn crown_multiplier(self) -> f32 {
        match self {
            Self::HyperMode => 1.25,
            Self::GreedMode => 1.40,
            _ => 1.0,
        }
    }

    pub const fn stress_gain_multiplier(self) -> f32 {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BountyKind {
    DregVanguard,
    CleanSheet,
    GoalFest,
    WinByTwo,
    NoCards,
    Brace,
}

impl BountyKind {
    pub const ALL: [Self; 6] = [
        Self::DregVanguard,
        Self::CleanSheet,
        Self::GoalFest,
        Self::WinByTwo,
        Self::NoCards,
        Self::Brace,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::DregVanguard => "dreg_vanguard",
            Self::CleanSheet => "clean_sheet",
            Self::GoalFest => "goal_fest",
            Self::WinByTwo => "win_by_two",
            Self::NoCards => "no_cards",
            Self::Brace => "brace",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|entry| entry.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::DregVanguard => "Dreg Vanguard",
            Self::CleanSheet => "Iron Curtain",
            Self::GoalFest => "Bloodbath",
            Self::WinByTwo => "Dominant Display",
            Self::NoCards => "Clean Conduct",
            Self::Brace => "Twin Blades",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::DregVanguard => "Win with 3+ Dregs in the starting XI.",
            Self::CleanSheet => "Keep a clean sheet.",
            Self::GoalFest => "Score 3+ goals.",
            Self::WinByTwo => "Win by 2+ goals.",
            Self::NoCards => "Win without receiving a card.",
            Self::Brace => "One player scores 2+ goals.",
        }
    }

    pub const fn reward_crowns(self) -> u32 {
        match self {
            Self::DregVanguard => 120,
            Self::CleanSheet => 80,
            Self::GoalFest => 110,
            Self::WinByTwo => 100,
            Self::NoCards => 130,
            Self::Brace => 95,
        }
    }

    pub const fn reward_trinket(self) -> Option<TrinketRarity> {
        match self {
            Self::CleanSheet => Some(TrinketRarity::Rare),
            _ => None,
        }
    }
}
