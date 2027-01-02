//! Balance knobs and data tables for Draft Royale.
//!
//! Everything playtest-facing lives here (economy, copy limits, shop sizes,
//! upgrade costs, damage/discover rules, tribe thresholds, hero powers) or in
//! the card registry in [`super::cards`]. The lobby and match preparation code
//! reads these tables instead of hard-coding numbers.

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position};

/// Display name for the game mode. Rename here (and the matching UI constant in
/// `ui/src/royale/constants.ts`) to rebrand the mode.
pub const GAME_TITLE: &str = "Draft Royale";

/// Number of managers in a lobby (1 human + 7 AI).
pub const LOBBY_SIZE: usize = 8;
/// Managers always field a full XI; the starting XI is filled with free Dregs.
pub const STARTING_XI_SIZE: usize = 11;
/// Number of bench slots available to every manager.
pub const BENCH_SLOTS: usize = 3;
/// Starting / default maximum health.
pub const STARTING_HEALTH: i32 = 30;
/// Gaffer hero power bonus to max health.
pub const GAFFER_HEALTH_BONUS: i32 = 5;
/// Safety cap for runaway-loop protection only. Lobbies normally continue
/// until exactly one manager is left alive (HP > 0); if a pathological
/// draw-heavy run ever reaches this round, final standings resolve by HP.
pub const MAX_LOBBY_ROUNDS: u32 = 50;

// ---------------------------------------------------------------------------
// Economy
// ---------------------------------------------------------------------------

/// Maximum banked coins and maximum round income.
pub const COIN_CAP: u32 = 10;
/// Coins available at the start of Round 1.
pub const FIRST_ROUND_COINS: u32 = 3;
/// Flat cost of buying any shop card.
pub const BUY_COST: u32 = 3;
/// Flat reward for selling/releasing any non-Dreg card.
pub const SELL_REWARD: u32 = 1;
/// Reward when Hoarder's armed sale fires.
pub const HOARDER_SELL_REWARD: u32 = 2;
/// Cost of refreshing the transfer window (Wheel-Dealer makes the first free).
pub const REFRESH_COST: u32 = 1;
/// Cost of freezing/unfreezing the transfer window.
pub const FREEZE_COST: u32 = 0;

/// Round income: Round 1 pays 3, increasing by +1 per round up to 10.
pub const fn round_income(round: u32) -> u32 {
    if round == 0 {
        return FIRST_ROUND_COINS;
    }
    let income = round.saturating_add(2);
    if income > COIN_CAP {
        COIN_CAP
    } else {
        income
    }
}

/// Base cost to upgrade from Scout Tier `current_tier` to `current_tier + 1`.
/// Index 1..=5 corresponds to T1->T2 .. T5->T6. Starts at base, decays by 1
/// each round (min 0), and resets to the new tier's base on upgrade.
pub const TIER_UPGRADE_BASE_COSTS: [u32; 6] = [0, 5, 8, 10, 12, 14];
pub const UPGRADE_COST_DECAY_PER_ROUND: u32 = 1;
/// Boardroom Fixer passive discount on Scout Tier upgrades.
pub const BOARDROOM_FIXER_DISCOUNT: u32 = 1;

// ---------------------------------------------------------------------------
// Scouting network / shared pool
// ---------------------------------------------------------------------------

/// Number of shop offers shown at each Scout Tier (index 0 = Tier 1).
pub const TIER_SHOP_SIZES: [usize; 6] = [3, 4, 4, 5, 5, 6];
/// Shared finite copies per card at each Scout Tier (index 0 = Tier 1).
pub const TIER_COPY_LIMITS: [u32; 6] = [15, 15, 13, 11, 9, 7];
/// Relative draw weights for tiers `1..=scout_tier` when rolling a shop.
pub const SHOP_TIER_WEIGHTS: [[u32; 6]; 6] = [
    [1, 0, 0, 0, 0, 0],
    [3, 2, 0, 0, 0, 0],
    [3, 2, 1, 0, 0, 0],
    [3, 2, 2, 1, 0, 0],
    [3, 2, 2, 2, 1, 0],
    [3, 2, 2, 2, 2, 1],
];
/// Number of Tactical Tribes active in a lobby (the rest are banned).
pub const ACTIVE_TRIBE_COUNT: usize = 5;
/// Number of hero powers offered at lobby start.
pub const HERO_CHOICE_COUNT: usize = 3;

/// Exact copies required to fuse into an In-Form (Golden) card.
pub const IN_FORM_COPY_COUNT: u32 = 3;
/// Flat attribute bonus applied to every attribute on an In-Form card.
pub const IN_FORM_ATTRIBUTE_BONUS: u8 = 3;
/// Multiplier applied to the card's trait/passive on an In-Form card.
pub const IN_FORM_PASSIVE_MULTIPLIER: u8 = 2;

/// Number of choices in a normal Discover.
pub const DISCOVER_CHOICE_COUNT: usize = 3;
/// Talent Spotter passive increases Discover choices.
pub const TALENT_SPOTTER_DISCOVER_CHOICE_COUNT: usize = 4;
/// Discover tier offset for the Triple-fusion reward (`min(6, tier + 1)`).
pub const DISCOVER_TIER_OFFSET: u8 = 1;

/// Wonderkids permanently gain this many points to key attributes per round.
pub const WONDERKID_GROWTH_PER_ROUND: u8 = 1;
/// Growth cap (in rounds) so a long run cannot push every attribute to 20.
pub const WONDERKID_MAX_GROWTH_ROUNDS: u8 = 12;
/// Youth Guru hero power bonus to one random key attribute.
pub const YOUTH_GURU_BONUS: u8 = 2;
/// Tactician hero power flat +1 boost applied to every attribute of the
/// swapped-in player (capped at 20).
pub const TACTICIAN_ATTRIBUTE_BONUS: u8 = 1;

/// Active hero powers are usable once per round.
pub const HERO_POWER_USES_PER_ROUND: u8 = 1;

/// Low floor attributes for Academy Dregs (no tribe, 0 sell value).
pub const DREG_RATING: u8 = 5;

// ---------------------------------------------------------------------------
// Damage / highlights
// ---------------------------------------------------------------------------

/// Damage dealt to the loser of a match: `winner_scout_tier + goal_difference`.
pub fn match_damage(winner_scout_tier: u8, goal_difference: u8, draw: bool) -> i32 {
    if draw {
        return 0;
    }
    i32::from(winner_scout_tier) + i32::from(goal_difference)
}

/// Round from which decisive wins start carrying a Sudden-Death damage bonus.
pub const SUDDEN_DEATH_START_ROUND: u32 = 11;
/// Round from which stalemate draws chip both managers for 1 damage.
pub const STALEMATE_CHIP_START_ROUND: u32 = 15;
/// Extra damage per round past Round 10 on decisive wins: `round - 10`.
pub fn sudden_death_bonus(round: u32) -> i32 {
    if round >= SUDDEN_DEATH_START_ROUND {
        (round - (SUDDEN_DEATH_START_ROUND - 1)) as i32
    } else {
        0
    }
}

/// Full round-aware match damage. R1–10 use the classic formula with draws at
/// zero; from Round 11 decisive wins add `round - 10` bonus damage, and from
/// Round 15 stalemate draws chip both managers for 1 damage to end stalemates.
pub fn match_damage_for_round(
    winner_scout_tier: u8,
    goal_difference: u8,
    draw: bool,
    round: u32,
) -> i32 {
    if draw {
        return if round >= STALEMATE_CHIP_START_ROUND {
            1
        } else {
            0
        };
    }
    match_damage(winner_scout_tier, goal_difference, false) + sudden_death_bonus(round)
}

/// Big-save highlight filter (only saves above this xG make the reel).
pub const SAVE_HIGHLIGHT_MIN_XG: f32 = 0.08;
/// Maximum number of save highlights kept in a reel.
pub const MAX_HIGHLIGHT_SAVES: usize = 6;
/// Target duration of a full 1x highlight reel in milliseconds (30–45 seconds).
pub const HIGHLIGHT_TARGET_MS: u32 = 35_000;
pub const HIGHLIGHT_MIN_EVENT_MS: u32 = 1600;
pub const HIGHLIGHT_MAX_EVENT_MS: u32 = 6000;

// ---------------------------------------------------------------------------
// Attributes / tribes
// ---------------------------------------------------------------------------

/// All 15 visible attribute ids, matching [`Attributes::entries`] order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttrId {
    Finishing,
    Passing,
    Dribbling,
    Tackling,
    Marking,
    Crossing,
    Goalkeeping,
    Decisions,
    Vision,
    Composure,
    WorkRate,
    Leadership,
    Pace,
    Stamina,
    Strength,
}

impl AttrId {
    pub const ALL: [Self; 15] = [
        Self::Finishing,
        Self::Passing,
        Self::Dribbling,
        Self::Tackling,
        Self::Marking,
        Self::Crossing,
        Self::Goalkeeping,
        Self::Decisions,
        Self::Vision,
        Self::Composure,
        Self::WorkRate,
        Self::Leadership,
        Self::Pace,
        Self::Stamina,
        Self::Strength,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Finishing => 0,
            Self::Passing => 1,
            Self::Dribbling => 2,
            Self::Tackling => 3,
            Self::Marking => 4,
            Self::Crossing => 5,
            Self::Goalkeeping => 6,
            Self::Decisions => 7,
            Self::Vision => 8,
            Self::Composure => 9,
            Self::WorkRate => 10,
            Self::Leadership => 11,
            Self::Pace => 12,
            Self::Stamina => 13,
            Self::Strength => 14,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Finishing => "Finishing",
            Self::Passing => "Passing",
            Self::Dribbling => "Dribbling",
            Self::Tackling => "Tackling",
            Self::Marking => "Marking",
            Self::Crossing => "Crossing",
            Self::Goalkeeping => "Goalkeeping",
            Self::Decisions => "Decisions",
            Self::Vision => "Vision",
            Self::Composure => "Composure",
            Self::WorkRate => "Work rate",
            Self::Leadership => "Leadership",
            Self::Pace => "Pace",
            Self::Stamina => "Stamina",
            Self::Strength => "Strength",
        }
    }

    pub fn get(self, attributes: &Attributes) -> u8 {
        attributes.values()[self.index()]
    }

    pub fn set(self, attributes: &mut Attributes, value: u8) {
        let mut values = attributes.values();
        values[self.index()] = value.clamp(1, 20);
        *attributes = Attributes::from_values(values);
    }

    pub fn add(self, attributes: &mut Attributes, amount: u8) {
        let next = self.get(attributes).saturating_add(amount).min(20);
        self.set(attributes, next);
    }
}

/// Position-relevant key attributes used by card previews, Wonderkid growth
/// and Youth Guru.
pub fn key_attr_ids(position: Position) -> [AttrId; 4] {
    use AttrId::*;
    use Position::*;
    match position {
        Goalkeeper => [Goalkeeping, Composure, Decisions, Strength],
        CentreBack => [Tackling, Marking, Strength, Decisions],
        LeftBack | RightBack => [Tackling, Crossing, Pace, Marking],
        DefensiveMidfielder => [Tackling, Passing, Marking, WorkRate],
        CentreMidfielder => [Passing, Vision, Stamina, Decisions],
        AttackingMidfielder => [Passing, Vision, Dribbling, Finishing],
        LeftWing | RightWing => [Crossing, Dribbling, Pace, Finishing],
        Striker => [Finishing, Pace, Composure, Strength],
    }
}

/// The eight Tactical Tribes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tribe {
    Gegenpress,
    TikiTaka,
    CounterPunchers,
    SetPieceGiants,
    Shithousers,
    Wonderkids,
    Catenaccio,
    WingPlay,
}

impl Tribe {
    pub const ALL: [Self; 8] = [
        Self::Gegenpress,
        Self::TikiTaka,
        Self::CounterPunchers,
        Self::SetPieceGiants,
        Self::Shithousers,
        Self::Wonderkids,
        Self::Catenaccio,
        Self::WingPlay,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Gegenpress => "gegenpress",
            Self::TikiTaka => "tiki_taka",
            Self::CounterPunchers => "counter_punchers",
            Self::SetPieceGiants => "set_piece_giants",
            Self::Shithousers => "shithousers",
            Self::Wonderkids => "wonderkids",
            Self::Catenaccio => "catenaccio",
            Self::WingPlay => "wing_play",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Gegenpress => "Gegenpress",
            Self::TikiTaka => "Tiki-Taka",
            Self::CounterPunchers => "Counter-Punchers",
            Self::SetPieceGiants => "Set-Piece Giants",
            Self::Shithousers => "Shithousers",
            Self::Wonderkids => "Wonderkids",
            Self::Catenaccio => "Catenaccio",
            Self::WingPlay => "Wing Play",
        }
    }
}

/// Synergy thresholds: 2 / 4 / 6 starting-XI players of a tribe.
pub const TRIBE_THRESHOLDS: [usize; 3] = [2, 4, 6];

/// Maps an on-pitch count to synergy level `0..=3`.
pub fn tribe_synergy_level(count: usize) -> u8 {
    if count >= TRIBE_THRESHOLDS[2] {
        3
    } else if count >= TRIBE_THRESHOLDS[1] {
        2
    } else if count >= TRIBE_THRESHOLDS[0] {
        1
    } else {
        0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TribeThresholdRule {
    pub label: &'static str,
    pub description: &'static str,
    /// Total match-only attribute bonus for this threshold level.
    pub attr_bonuses: &'static [(AttrId, u8)],
}

#[derive(Debug, Clone, Copy)]
pub struct TribeRule {
    pub tribe: Tribe,
    pub name: &'static str,
    pub tagline: &'static str,
    pub thresholds: [TribeThresholdRule; 3],
}

use AttrId::*;

/// Full tribe table. Keep descriptions and `attr_bonuses` in lockstep: the UI
/// shows the text while match preparation applies the attribute bonuses and
/// tactic hints (`tactics_hint_for_tribe`).
pub const TRIBE_RULES: [TribeRule; 8] = [
    TribeRule {
        tribe: Tribe::Gegenpress,
        name: "Gegenpress",
        tagline: "Win it back high, squeeze the life out of the opposition.",
        thresholds: [
            TribeThresholdRule {
                label: "Press Trigger",
                description: "+1 Work Rate, +1 Stamina. High Press unlocked.",
                attr_bonuses: &[(WorkRate, 1), (Stamina, 1)],
            },
            TribeThresholdRule {
                label: "Suffocating Press",
                description: "+2 Work Rate, +2 Stamina, +1 Pace.",
                attr_bonuses: &[(WorkRate, 2), (Stamina, 2), (Pace, 1)],
            },
            TribeThresholdRule {
                label: "Gegenpressing Machine",
                description: "+3 Work Rate, +3 Stamina, +1 Pace, +1 Tackling.",
                attr_bonuses: &[(WorkRate, 3), (Stamina, 3), (Pace, 1), (Tackling, 1)],
            },
        ],
    },
    TribeRule {
        tribe: Tribe::TikiTaka,
        name: "Tiki-Taka",
        tagline: "Short passes, total control, patience in the final third.",
        thresholds: [
            TribeThresholdRule {
                label: "Rondo Rhythm",
                description: "+1 Passing, +1 Vision. Short Passing unlocked.",
                attr_bonuses: &[(Passing, 1), (Vision, 1)],
            },
            TribeThresholdRule {
                label: "Midfield Carousel",
                description: "+2 Passing, +2 Vision, +1 Composure.",
                attr_bonuses: &[(Passing, 2), (Vision, 2), (Composure, 1)],
            },
            TribeThresholdRule {
                label: "Possession Machine",
                description: "+3 Passing, +3 Vision, +2 Composure, +1 Decisions.",
                attr_bonuses: &[(Passing, 3), (Vision, 3), (Composure, 2), (Decisions, 1)],
            },
        ],
    },
    TribeRule {
        tribe: Tribe::CounterPunchers,
        name: "Counter-Punchers",
        tagline: "Skip the midfield and punish turnovers in a heartbeat.",
        thresholds: [
            TribeThresholdRule {
                label: "Quick Break",
                description: "+1 Pace, +1 Dribbling. Direct Passing unlocked.",
                attr_bonuses: &[(Pace, 1), (Dribbling, 1)],
            },
            TribeThresholdRule {
                label: "Transition Threat",
                description: "+2 Pace, +2 Dribbling, +1 Passing.",
                attr_bonuses: &[(Pace, 2), (Dribbling, 2), (Passing, 1)],
            },
            TribeThresholdRule {
                label: "Counter-Punch Kings",
                description: "+3 Pace, +3 Dribbling, +2 Passing, +1 Finishing.",
                attr_bonuses: &[(Pace, 3), (Dribbling, 3), (Passing, 2), (Finishing, 1)],
            },
        ],
    },
    TribeRule {
        tribe: Tribe::SetPieceGiants,
        name: "Set-Piece Giants",
        tagline: "Towers in both boxes and a dead-ball weapon on every restart.",
        thresholds: [
            TribeThresholdRule {
                label: "Aerial Presence",
                description: "+1 Strength, +1 Finishing.",
                attr_bonuses: &[(Strength, 1), (Finishing, 1)],
            },
            TribeThresholdRule {
                label: "Set-Piece Unit",
                description: "+2 Strength, +2 Finishing, +1 Crossing.",
                attr_bonuses: &[(Strength, 2), (Finishing, 2), (Crossing, 1)],
            },
            TribeThresholdRule {
                label: "Dead-Ball Titans",
                description: "+3 Strength, +3 Finishing, +2 Crossing, +1 Marking.",
                attr_bonuses: &[(Strength, 3), (Finishing, 3), (Crossing, 2), (Marking, 1)],
            },
        ],
    },
    TribeRule {
        tribe: Tribe::Shithousers,
        name: "Shithousers",
        tagline: "Niggly tackles, tactical fouls and ice-cold nerve.",
        thresholds: [
            TribeThresholdRule {
                label: "Niggling Edge",
                description: "+1 Tackling, +1 Work Rate.",
                attr_bonuses: &[(Tackling, 1), (WorkRate, 1)],
            },
            TribeThresholdRule {
                label: "Dark Arts",
                description: "+2 Tackling, +1 Marking, +1 Work Rate, +1 Composure.",
                attr_bonuses: &[(Tackling, 2), (Marking, 1), (WorkRate, 1), (Composure, 1)],
            },
            TribeThresholdRule {
                label: "Wind-Up Merchants",
                description: "+3 Tackling, +2 Marking, +2 Work Rate, +2 Composure, +1 Strength.",
                attr_bonuses: &[
                    (Tackling, 3),
                    (Marking, 2),
                    (WorkRate, 2),
                    (Composure, 2),
                    (Strength, 1),
                ],
            },
        ],
    },
    TribeRule {
        tribe: Tribe::Wonderkids,
        name: "Wonderkids",
        tagline: "Teenagers with sky-high ceilings who grow every round you keep them.",
        thresholds: [
            TribeThresholdRule {
                label: "Academy Spark",
                description: "+1 Decisions, +1 Composure. Prospects grow each round.",
                attr_bonuses: &[(Decisions, 1), (Composure, 1)],
            },
            TribeThresholdRule {
                label: "Breakout Class",
                description: "+1 Decisions, +2 Composure, +1 Passing.",
                attr_bonuses: &[(Decisions, 1), (Composure, 2), (Passing, 1)],
            },
            TribeThresholdRule {
                label: "Golden Generation",
                description: "+2 Decisions, +2 Composure, +2 Passing, +1 Pace.",
                attr_bonuses: &[(Decisions, 2), (Composure, 2), (Passing, 2), (Pace, 1)],
            },
        ],
    },
    TribeRule {
        tribe: Tribe::Catenaccio,
        name: "Catenaccio",
        tagline: "A locked door, a deep block and ruthless discipline.",
        thresholds: [
            TribeThresholdRule {
                label: "Locked Door",
                description: "+1 Marking, +1 Tackling. Low Block unlocked.",
                attr_bonuses: &[(Marking, 1), (Tackling, 1)],
            },
            TribeThresholdRule {
                label: "Chain Defence",
                description: "+2 Marking, +2 Tackling, +1 Composure.",
                attr_bonuses: &[(Marking, 2), (Tackling, 2), (Composure, 1)],
            },
            TribeThresholdRule {
                label: "Fortress",
                description: "+3 Marking, +3 Tackling, +1 Strength, +2 Composure.",
                attr_bonuses: &[(Marking, 3), (Tackling, 3), (Strength, 1), (Composure, 2)],
            },
        ],
    },
    TribeRule {
        tribe: Tribe::WingPlay,
        name: "Wing Play",
        tagline: "Stretch the pitch, beat the full-back and whip it in.",
        thresholds: [
            TribeThresholdRule {
                label: "Wide Outlet",
                description: "+1 Crossing, +1 Pace.",
                attr_bonuses: &[(Crossing, 1), (Pace, 1)],
            },
            TribeThresholdRule {
                label: "Overlapping Flanks",
                description: "+2 Crossing, +2 Dribbling, +1 Pace.",
                attr_bonuses: &[(Crossing, 2), (Dribbling, 2), (Pace, 1)],
            },
            TribeThresholdRule {
                label: "Wing Blitz",
                description: "+3 Crossing, +2 Dribbling, +2 Pace, +1 Stamina.",
                attr_bonuses: &[(Crossing, 3), (Dribbling, 2), (Pace, 2), (Stamina, 1)],
            },
        ],
    },
];

pub fn tribe_rule(tribe: Tribe) -> &'static TribeRule {
    TRIBE_RULES
        .iter()
        .find(|rule| rule.tribe == tribe)
        .expect("every tribe has a rule entry")
}

/// Hero power identifiers. Definitions live in [`super::hero`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroId {
    YouthGuru,
    WheelDealer,
    ScoutMaster,
    Gaffer,
    Tactician,
    Hoarder,
    TalentSpotter,
    BoardroomFixer,
}

impl HeroId {
    pub const ALL: [Self; 8] = [
        Self::YouthGuru,
        Self::WheelDealer,
        Self::ScoutMaster,
        Self::Gaffer,
        Self::Tactician,
        Self::Hoarder,
        Self::TalentSpotter,
        Self::BoardroomFixer,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::YouthGuru => "youth_guru",
            Self::WheelDealer => "wheel_dealer",
            Self::ScoutMaster => "scout_master",
            Self::Gaffer => "gaffer",
            Self::Tactician => "tactician",
            Self::Hoarder => "hoarder",
            Self::TalentSpotter => "talent_spotter",
            Self::BoardroomFixer => "boardroom_fixer",
        }
    }
}
