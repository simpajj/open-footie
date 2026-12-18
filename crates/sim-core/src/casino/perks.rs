//! The 24 upgradable base perks, 8 wildcard perks, and 8 evolved perks.
//!
//! Every effect the casino match engine applies is derived from the concrete
//! [`PerkStats`] table below. Keeping the scaling in one table makes the Codex,
//! the draft weighting, the match modifiers, and the soak audits agree.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::archetypes::StarterArchetype;
use super::challenges::ChallengeId;
use super::engine::CalloutIntensity;
use super::modifiers::{BoosterKind, RunModifier};
use super::opponent::BossKind;
use super::run::CasinoRun;
use crate::match_engine::TeamSide;

/// Stable identifier for every perk in the Codex (24 base + 8 evolved).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerkId {
    // Core pair perks (16)
    RocketBoots,
    OverclockedLungs,
    GhostStriker,
    LongShotCannon,
    CardShark,
    AnkleBreaker,
    ToweringPresence,
    PinpointDelivery,
    TikiTakaEngine,
    ComboShield,
    BrickWallGk,
    ClutchComposure,
    SuperSubSerum,
    BenchMob,
    HighRoller,
    LoadedDice,
    // Wildcard perks (8)
    GlassCannon,
    TwelfthMan,
    VampireFang,
    ChaosReferee,
    UnderdogGrit,
    CleanSheetVault,
    YouthSurge,
    LastMinuteDrama,
    // Evolved perks (8)
    LightspeedBlitz,
    AimbotProtocol,
    TheEnforcer,
    SiegeEngine,
    TikiTakaJackpot,
    TheOctopus,
    SixthManOverdrive,
    GoldenTouch,
}

impl PerkId {
    pub const ALL: [Self; 32] = [
        Self::RocketBoots,
        Self::OverclockedLungs,
        Self::GhostStriker,
        Self::LongShotCannon,
        Self::CardShark,
        Self::AnkleBreaker,
        Self::ToweringPresence,
        Self::PinpointDelivery,
        Self::TikiTakaEngine,
        Self::ComboShield,
        Self::BrickWallGk,
        Self::ClutchComposure,
        Self::SuperSubSerum,
        Self::BenchMob,
        Self::HighRoller,
        Self::LoadedDice,
        Self::GlassCannon,
        Self::TwelfthMan,
        Self::VampireFang,
        Self::ChaosReferee,
        Self::UnderdogGrit,
        Self::CleanSheetVault,
        Self::YouthSurge,
        Self::LastMinuteDrama,
        Self::LightspeedBlitz,
        Self::AimbotProtocol,
        Self::TheEnforcer,
        Self::SiegeEngine,
        Self::TikiTakaJackpot,
        Self::TheOctopus,
        Self::SixthManOverdrive,
        Self::GoldenTouch,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::RocketBoots => "rocket_boots",
            Self::OverclockedLungs => "overclocked_lungs",
            Self::GhostStriker => "ghost_striker",
            Self::LongShotCannon => "long_shot_cannon",
            Self::CardShark => "card_shark",
            Self::AnkleBreaker => "ankle_breaker",
            Self::ToweringPresence => "towering_presence",
            Self::PinpointDelivery => "pinpoint_delivery",
            Self::TikiTakaEngine => "tiki_taka_engine",
            Self::ComboShield => "combo_shield",
            Self::BrickWallGk => "brick_wall_gk",
            Self::ClutchComposure => "clutch_composure",
            Self::SuperSubSerum => "super_sub_serum",
            Self::BenchMob => "bench_mob",
            Self::HighRoller => "high_roller",
            Self::LoadedDice => "loaded_dice",
            Self::GlassCannon => "glass_cannon",
            Self::TwelfthMan => "twelfth_man",
            Self::VampireFang => "vampire_fang",
            Self::ChaosReferee => "chaos_referee",
            Self::UnderdogGrit => "underdog_grit",
            Self::CleanSheetVault => "clean_sheet_vault",
            Self::YouthSurge => "youth_surge",
            Self::LastMinuteDrama => "last_minute_drama",
            Self::LightspeedBlitz => "lightspeed_blitz",
            Self::AimbotProtocol => "aimbot_protocol",
            Self::TheEnforcer => "the_enforcer",
            Self::SiegeEngine => "siege_engine",
            Self::TikiTakaJackpot => "tiki_taka_jackpot",
            Self::TheOctopus => "the_octopus",
            Self::SixthManOverdrive => "sixth_man_overdrive",
            Self::GoldenTouch => "golden_touch",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|perk| perk.code() == code)
    }

    pub fn is_evolved(self) -> bool {
        matches!(
            self,
            Self::LightspeedBlitz
                | Self::AimbotProtocol
                | Self::TheEnforcer
                | Self::SiegeEngine
                | Self::TikiTakaJackpot
                | Self::TheOctopus
                | Self::SixthManOverdrive
                | Self::GoldenTouch
        )
    }

    pub fn is_core(self) -> bool {
        matches!(
            self,
            Self::RocketBoots
                | Self::OverclockedLungs
                | Self::GhostStriker
                | Self::LongShotCannon
                | Self::CardShark
                | Self::AnkleBreaker
                | Self::ToweringPresence
                | Self::PinpointDelivery
                | Self::TikiTakaEngine
                | Self::ComboShield
                | Self::BrickWallGk
                | Self::ClutchComposure
                | Self::SuperSubSerum
                | Self::BenchMob
                | Self::HighRoller
                | Self::LoadedDice
        )
    }

    pub fn is_wildcard(self) -> bool {
        matches!(
            self,
            Self::GlassCannon
                | Self::TwelfthMan
                | Self::VampireFang
                | Self::ChaosReferee
                | Self::UnderdogGrit
                | Self::CleanSheetVault
                | Self::YouthSurge
                | Self::LastMinuteDrama
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PerkRarity {
    Common,
    Rare,
    Epic,
    Evolved,
}

impl PerkRarity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Rare => "Rare",
            Self::Epic => "Epic",
            Self::Evolved => "Evolved",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Rare => "rare",
            Self::Epic => "epic",
            Self::Evolved => "evolved",
        }
    }
}

/// One half of an evolution recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvolutionRecipe {
    pub core: PerkId,
    pub catalyst: PerkId,
    pub evolved: PerkId,
}

#[derive(Debug, Clone, Copy)]
pub struct PerkDef {
    pub id: PerkId,
    pub name: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
    pub rarity: PerkRarity,
    pub max_level: u8,
    pub unlock_challenge: Option<ChallengeId>,
}

pub const EVOLUTION_RECIPES: [EvolutionRecipe; 8] = [
    EvolutionRecipe {
        core: PerkId::RocketBoots,
        catalyst: PerkId::OverclockedLungs,
        evolved: PerkId::LightspeedBlitz,
    },
    EvolutionRecipe {
        core: PerkId::GhostStriker,
        catalyst: PerkId::LongShotCannon,
        evolved: PerkId::AimbotProtocol,
    },
    EvolutionRecipe {
        core: PerkId::CardShark,
        catalyst: PerkId::AnkleBreaker,
        evolved: PerkId::TheEnforcer,
    },
    EvolutionRecipe {
        core: PerkId::ToweringPresence,
        catalyst: PerkId::PinpointDelivery,
        evolved: PerkId::SiegeEngine,
    },
    EvolutionRecipe {
        core: PerkId::TikiTakaEngine,
        catalyst: PerkId::ComboShield,
        evolved: PerkId::TikiTakaJackpot,
    },
    EvolutionRecipe {
        core: PerkId::BrickWallGk,
        catalyst: PerkId::ClutchComposure,
        evolved: PerkId::TheOctopus,
    },
    EvolutionRecipe {
        core: PerkId::SuperSubSerum,
        catalyst: PerkId::BenchMob,
        evolved: PerkId::SixthManOverdrive,
    },
    EvolutionRecipe {
        core: PerkId::HighRoller,
        catalyst: PerkId::LoadedDice,
        evolved: PerkId::GoldenTouch,
    },
];

const PERK_DEFS: [PerkDef; 32] = [
    PerkDef {
        id: PerkId::RocketBoots,
        name: "Rocket Boots",
        icon: "🚀",
        description: "Pace boost for attackers and wingers. Final ball comes at warp speed.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::OverclockedLungs,
        name: "Overclocked Lungs",
        icon: "🫁",
        description: "High pressing burns far less stamina. Breathe in, press out.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::GhostStriker,
        name: "Ghost Striker",
        icon: "👻",
        description: "Woodwork bounces start deflecting in like the striker is haunted.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::LongShotCannon,
        name: "Long-Shot Cannon",
        icon: "💥",
        description: "Extra finishing and shot frequency, especially from distance.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::CardShark,
        name: "Card Shark",
        icon: "🟨",
        description: "Yellow cards pay Chips and add a bite of tackling.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::ChaosCultMastery),
    },
    PerkDef {
        id: PerkId::AnkleBreaker,
        name: "Ankle Breaker",
        icon: "🦴",
        description: "Tackling boost, more turnovers, and a higher foul rate.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::ToweringPresence,
        name: "Towering Presence",
        icon: "🗼",
        description: "Strength and set-piece xG. Defenders hate corners.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::PinpointDelivery,
        name: "Pinpoint Delivery",
        icon: "🎯",
        description: "Crossing boost and far more set-piece chances.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::TikiTakaEngine,
        name: "Tiki-Taka Engine",
        icon: "🔄",
        description: "Passing and Vision boost. Every completed pass adds extra Combo.",
        rarity: PerkRarity::Epic,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::ComboShield,
        name: "Combo Shield",
        icon: "🛡️",
        description: "Blocks combo breaks each half. Protect the streak.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::ComboGod),
    },
    PerkDef {
        id: PerkId::BrickWallGk,
        name: "Brick Wall GK",
        icon: "🧱",
        description: "Goalkeeping and save-rate boost. Nothing gets past the wall.",
        rarity: PerkRarity::Epic,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::ClutchComposure,
        name: "Clutch Composure",
        icon: "🧊",
        description: "Composure boost and stronger Locked In pressure swings.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::SuperSubSerum,
        name: "Super-Sub Serum",
        icon: "🧪",
        description: "Substitutes enter with bonus attributes across the board.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::BenchMob,
        name: "Bench Mob",
        icon: "🪑",
        description: "Extra substitution slots and a fresh-legs xG boost.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::HighRoller,
        name: "High Roller",
        icon: "💎",
        description: "A flat percentage boost to every Chip payout.",
        rarity: PerkRarity::Epic,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::HighRoller),
    },
    PerkDef {
        id: PerkId::LoadedDice,
        name: "Loaded Dice",
        icon: "🎲",
        description: "Chance of Critical Goals and Lucky Saves.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::HatTrickHero),
    },
    PerkDef {
        id: PerkId::GlassCannon,
        name: "Glass Cannon",
        icon: "🔫",
        description: "Big finishing boost at the cost of tackling. Score more, tackle less.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::Goalfest),
    },
    PerkDef {
        id: PerkId::TwelfthMan,
        name: "12th Man",
        icon: "📣",
        description: "Multiplies home advantage. The crowd is on your side.",
        rarity: PerkRarity::Common,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::VampireFang,
        name: "Vampire Fang",
        icon: "🧛",
        description: "Scoring restores squad stamina. Drain the opposition dry.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::PaceMerchantsMastery),
    },
    PerkDef {
        id: PerkId::ChaosReferee,
        name: "Chaos Referee",
        icon: "🟥",
        description: "Wild cards, chaotic penalties, and a Chip bonus on every card.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::GiantKiller),
    },
    PerkDef {
        id: PerkId::UnderdogGrit,
        name: "Underdog Grit",
        icon: "🐺",
        description: "Massive attribute surge whenever the team is trailing.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::ComebackKid),
    },
    PerkDef {
        id: PerkId::CleanSheetVault,
        name: "Clean Sheet Vault",
        icon: "🔐",
        description: "A huge Chip jackpot every time the defence keeps a shutout.",
        rarity: PerkRarity::Epic,
        max_level: 5,
        unlock_challenge: Some(ChallengeId::BrickWall),
    },
    PerkDef {
        id: PerkId::YouthSurge,
        name: "Youth Surge",
        icon: "🌱",
        description: "U21 players scale hard with bonus attributes.",
        rarity: PerkRarity::Rare,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::LastMinuteDrama,
        name: "Last-Minute Drama",
        icon: "⏱️",
        description: "From 80' onward: massive xG boost and triple Combo gain.",
        rarity: PerkRarity::Epic,
        max_level: 5,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::LightspeedBlitz,
        name: "Lightspeed Blitz",
        icon: "⚡",
        description: "EVOLVED · 0% stamina drain, +6 Pace, counters generate guaranteed Big Chances.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::AimbotProtocol,
        name: "Aimbot Protocol",
        icon: "🎯",
        description: "EVOLVED · 100% woodwork bounces in, huge shot-on-target boost, long shots give x2 Combo.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::TheEnforcer,
        name: "The Enforcer",
        icon: "🟥",
        description: "EVOLVED · First red card is negated by a Bribed Ref. Every foul pays +200 Chips and buffs Strength/Tackling.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::SiegeEngine,
        name: "Siege Engine",
        icon: "🏰",
        description: "EVOLVED · Massive set-piece conversion and the HEADER NUKE proc.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::TikiTakaJackpot,
        name: "Tiki-Taka Jackpot",
        icon: "🎰",
        description: "EVOLVED · Combo floor locked at x4. Every 5 passes rains Chips.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::TheOctopus,
        name: "The Octopus",
        icon: "🧤",
        description: "EVOLVED · +8 Goalkeeping. Every save adds +2 Combo and launches an instant counter.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::SixthManOverdrive,
        name: "Sixth-Man Overdrive",
        icon: "💉",
        description: "EVOLVED · Subs enter with +8 all stats, 150% stamina, and their next shot is a Critical Strike.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
    PerkDef {
        id: PerkId::GoldenTouch,
        name: "Golden Touch",
        icon: "👑",
        description: "EVOLVED · 25% chance any goal counts as DOUBLE GOALS and triggers instant Fever Time.",
        rarity: PerkRarity::Evolved,
        max_level: 1,
        unlock_challenge: None,
    },
];

pub fn all_perks() -> &'static [PerkDef] {
    &PERK_DEFS
}

pub fn perk_def(id: PerkId) -> &'static PerkDef {
    PERK_DEFS
        .iter()
        .find(|def| def.id == id)
        .expect("every PerkId has a definition")
}

pub fn evolution_for_base(id: PerkId) -> Option<EvolutionRecipe> {
    EVOLUTION_RECIPES
        .iter()
        .copied()
        .find(|recipe| recipe.core == id || recipe.catalyst == id)
}

pub fn recipe_for_evolved(id: PerkId) -> Option<EvolutionRecipe> {
    EVOLUTION_RECIPES
        .iter()
        .copied()
        .find(|recipe| recipe.evolved == id)
}

pub fn evolution_partner(id: PerkId) -> Option<PerkId> {
    EVOLUTION_RECIPES.iter().find_map(|recipe| {
        if recipe.core == id {
            Some(recipe.catalyst)
        } else if recipe.catalyst == id {
            Some(recipe.core)
        } else {
            None
        }
    })
}

/// Concrete stats for one perk level. Additive fields sum across owned perks,
/// multiplicative fields multiply, and boolean effects OR together.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PerkStats {
    pub pace_bonus: i8,
    pub finishing_bonus: i8,
    pub tackling_bonus: i8,
    pub passing_bonus: i8,
    pub vision_bonus: i8,
    pub crossing_bonus: i8,
    pub goalkeeping_bonus: i8,
    pub composure_bonus: i8,
    pub strength_bonus: i8,
    pub stamina_drain_mult: f32,
    pub high_press_drain_mult: f32,
    pub shot_frequency_mult: f32,
    pub long_shot_frequency_mult: f32,
    pub woodwork_goal_chance: f32,
    pub double_goal_chance: f32,
    pub crit_goal_chance: f32,
    pub lucky_save_chance: f32,
    pub save_rate_bonus: f32,
    pub on_target_bonus: f32,
    pub pressure_boost: f32,
    pub yellow_chip_bonus: u32,
    pub foul_chip_bonus: u32,
    pub card_chip_bonus: u32,
    pub red_card_negations: u8,
    pub chip_multiplier: f32,
    pub combo_per_pass_bonus: u32,
    pub combo_shield_blocks: u8,
    pub set_piece_xg_mult: f32,
    pub set_piece_rate_bonus: f32,
    pub header_nuke_chance: f32,
    pub sub_all_stats_bonus: i8,
    pub sub_xg_boost: f32,
    pub sub_stamina_pct: f32,
    pub sub_slots_bonus: u8,
    pub sub_crit_shot: bool,
    pub home_advantage_mult: f32,
    pub goal_stamina_restore: f32,
    pub foul_multiplier: f32,
    pub yellow_multiplier: f32,
    pub penalty_chaos_bonus: f32,
    pub underdog_surge: f32,
    pub clean_sheet_bonus_chips: u32,
    pub u21_all_stats_bonus: i8,
    pub last_minute_xg_bonus: f32,
    pub last_minute_combo_mult: u32,
    pub counter_big_chance: bool,
    pub combo_floor_x4: bool,
    pub every_5_passes_chips: u32,
    pub long_shot_combo_mult: u32,
    pub save_combo_bonus: u32,
    pub save_counter: bool,
    pub golden_touch: bool,
    pub enforcer_foul_buff: bool,
}

impl Default for PerkStats {
    fn default() -> Self {
        Self {
            pace_bonus: 0,
            finishing_bonus: 0,
            tackling_bonus: 0,
            passing_bonus: 0,
            vision_bonus: 0,
            crossing_bonus: 0,
            goalkeeping_bonus: 0,
            composure_bonus: 0,
            strength_bonus: 0,
            stamina_drain_mult: 1.0,
            high_press_drain_mult: 1.0,
            shot_frequency_mult: 1.0,
            long_shot_frequency_mult: 1.0,
            woodwork_goal_chance: 0.0,
            double_goal_chance: 0.0,
            crit_goal_chance: 0.0,
            lucky_save_chance: 0.0,
            save_rate_bonus: 0.0,
            on_target_bonus: 0.0,
            pressure_boost: 1.0,
            yellow_chip_bonus: 0,
            foul_chip_bonus: 0,
            card_chip_bonus: 0,
            red_card_negations: 0,
            chip_multiplier: 1.0,
            combo_per_pass_bonus: 0,
            combo_shield_blocks: 0,
            set_piece_xg_mult: 1.0,
            set_piece_rate_bonus: 0.0,
            header_nuke_chance: 0.0,
            sub_all_stats_bonus: 0,
            sub_xg_boost: 0.0,
            sub_stamina_pct: 100.0,
            sub_slots_bonus: 0,
            sub_crit_shot: false,
            home_advantage_mult: 1.0,
            goal_stamina_restore: 0.0,
            foul_multiplier: 1.0,
            yellow_multiplier: 1.0,
            penalty_chaos_bonus: 0.0,
            underdog_surge: 0.0,
            clean_sheet_bonus_chips: 0,
            u21_all_stats_bonus: 0,
            last_minute_xg_bonus: 0.0,
            last_minute_combo_mult: 1,
            counter_big_chance: false,
            combo_floor_x4: false,
            every_5_passes_chips: 0,
            long_shot_combo_mult: 1,
            save_combo_bonus: 0,
            save_counter: false,
            golden_touch: false,
            enforcer_foul_buff: false,
        }
    }
}

impl PerkStats {
    pub fn merge(&mut self, other: &PerkStats) {
        self.pace_bonus += other.pace_bonus;
        self.finishing_bonus += other.finishing_bonus;
        self.tackling_bonus += other.tackling_bonus;
        self.passing_bonus += other.passing_bonus;
        self.vision_bonus += other.vision_bonus;
        self.crossing_bonus += other.crossing_bonus;
        self.goalkeeping_bonus += other.goalkeeping_bonus;
        self.composure_bonus += other.composure_bonus;
        self.strength_bonus += other.strength_bonus;
        self.stamina_drain_mult *= other.stamina_drain_mult;
        self.high_press_drain_mult *= other.high_press_drain_mult;
        self.shot_frequency_mult *= other.shot_frequency_mult;
        self.long_shot_frequency_mult *= other.long_shot_frequency_mult;
        self.woodwork_goal_chance =
            (self.woodwork_goal_chance + other.woodwork_goal_chance).clamp(0.0, 1.0);
        self.double_goal_chance =
            (self.double_goal_chance + other.double_goal_chance).clamp(0.0, 1.0);
        self.crit_goal_chance = (self.crit_goal_chance + other.crit_goal_chance).clamp(0.0, 1.0);
        self.lucky_save_chance = (self.lucky_save_chance + other.lucky_save_chance).clamp(0.0, 1.0);
        self.save_rate_bonus = (self.save_rate_bonus + other.save_rate_bonus).clamp(0.0, 1.0);
        self.on_target_bonus = (self.on_target_bonus + other.on_target_bonus).clamp(0.0, 1.0);
        self.pressure_boost *= other.pressure_boost;
        self.yellow_chip_bonus += other.yellow_chip_bonus;
        self.foul_chip_bonus += other.foul_chip_bonus;
        self.card_chip_bonus += other.card_chip_bonus;
        self.red_card_negations = self.red_card_negations.max(other.red_card_negations);
        self.chip_multiplier *= other.chip_multiplier;
        self.combo_per_pass_bonus += other.combo_per_pass_bonus;
        self.combo_shield_blocks = self.combo_shield_blocks.max(other.combo_shield_blocks);
        self.set_piece_xg_mult *= other.set_piece_xg_mult;
        self.set_piece_rate_bonus =
            (self.set_piece_rate_bonus + other.set_piece_rate_bonus).clamp(0.0, 1.0);
        self.header_nuke_chance =
            (self.header_nuke_chance + other.header_nuke_chance).clamp(0.0, 1.0);
        self.sub_all_stats_bonus += other.sub_all_stats_bonus;
        self.sub_xg_boost = (self.sub_xg_boost + other.sub_xg_boost).clamp(0.0, 2.0);
        self.sub_stamina_pct = self.sub_stamina_pct.max(other.sub_stamina_pct);
        self.sub_slots_bonus += other.sub_slots_bonus;
        self.sub_crit_shot |= other.sub_crit_shot;
        self.home_advantage_mult *= other.home_advantage_mult;
        self.goal_stamina_restore =
            (self.goal_stamina_restore + other.goal_stamina_restore).clamp(0.0, 1.0);
        self.foul_multiplier *= other.foul_multiplier;
        self.yellow_multiplier *= other.yellow_multiplier;
        self.penalty_chaos_bonus += other.penalty_chaos_bonus;
        self.underdog_surge = (self.underdog_surge + other.underdog_surge).clamp(0.0, 2.0);
        self.clean_sheet_bonus_chips += other.clean_sheet_bonus_chips;
        self.u21_all_stats_bonus += other.u21_all_stats_bonus;
        self.last_minute_xg_bonus =
            (self.last_minute_xg_bonus + other.last_minute_xg_bonus).clamp(0.0, 2.0);
        self.last_minute_combo_mult = self
            .last_minute_combo_mult
            .max(other.last_minute_combo_mult);
        self.counter_big_chance |= other.counter_big_chance;
        self.combo_floor_x4 |= other.combo_floor_x4;
        self.every_5_passes_chips += other.every_5_passes_chips;
        self.long_shot_combo_mult = self.long_shot_combo_mult.max(other.long_shot_combo_mult);
        self.save_combo_bonus += other.save_combo_bonus;
        self.save_counter |= other.save_counter;
        self.golden_touch |= other.golden_touch;
        self.enforcer_foul_buff |= other.enforcer_foul_buff;
    }
}

pub fn max_level(id: PerkId) -> u8 {
    if id.is_evolved() {
        1
    } else {
        5
    }
}

/// Concrete scaling table. Base perks accept levels 1..=5; evolved perks are
/// always level 1.
pub fn perk_stats(id: PerkId, level: u8) -> PerkStats {
    let l = u32::from(level.clamp(1, max_level(id)));
    let lf = l as f32;
    let mut stats = PerkStats::default();
    match id {
        PerkId::RocketBoots => {
            stats.pace_bonus = l as i8;
        }
        PerkId::OverclockedLungs => {
            stats.high_press_drain_mult = (1.0 - 0.12 * lf).max(0.30);
        }
        PerkId::GhostStriker => {
            stats.woodwork_goal_chance = 0.12 * lf;
        }
        PerkId::LongShotCannon => {
            stats.finishing_bonus = l as i8;
            stats.long_shot_frequency_mult = 1.0 + 0.12 * lf;
        }
        PerkId::CardShark => {
            stats.tackling_bonus = l as i8;
            stats.yellow_chip_bonus = 60 * l;
        }
        PerkId::AnkleBreaker => {
            stats.tackling_bonus = l as i8;
            stats.foul_multiplier = 1.0 + 0.08 * lf;
        }
        PerkId::ToweringPresence => {
            stats.strength_bonus = l as i8;
            stats.set_piece_xg_mult = 1.0 + 0.12 * lf;
        }
        PerkId::PinpointDelivery => {
            stats.crossing_bonus = l as i8;
            stats.set_piece_rate_bonus = 0.06 * lf;
        }
        PerkId::TikiTakaEngine => {
            stats.passing_bonus = l as i8;
            stats.vision_bonus = l as i8;
            stats.combo_per_pass_bonus = l;
        }
        PerkId::ComboShield => {
            stats.combo_shield_blocks = l as u8;
        }
        PerkId::BrickWallGk => {
            stats.goalkeeping_bonus = l as i8;
            stats.save_rate_bonus = 0.04 * lf;
        }
        PerkId::ClutchComposure => {
            stats.composure_bonus = l as i8;
            stats.pressure_boost = 1.0 + 0.10 * lf;
        }
        PerkId::SuperSubSerum => {
            stats.sub_all_stats_bonus = l as i8;
        }
        PerkId::BenchMob => {
            stats.sub_slots_bonus = l as u8;
            stats.sub_xg_boost = 0.05 * lf;
        }
        PerkId::HighRoller => {
            stats.chip_multiplier = 1.0 + 0.10 * lf;
        }
        PerkId::LoadedDice => {
            stats.crit_goal_chance = 0.05 * lf;
            stats.lucky_save_chance = 0.03 * lf;
        }
        PerkId::GlassCannon => {
            stats.finishing_bonus = l as i8 + 1;
            stats.tackling_bonus = -(1 + (l.saturating_sub(1) / 2) as i8);
        }
        PerkId::TwelfthMan => {
            stats.home_advantage_mult = 1.0 + 0.05 * lf;
        }
        PerkId::VampireFang => {
            stats.goal_stamina_restore = 0.04 * lf;
        }
        PerkId::ChaosReferee => {
            stats.card_chip_bonus = 40 * l;
            stats.yellow_multiplier = 1.0 + 0.10 * lf;
            stats.penalty_chaos_bonus = 0.03 * lf;
        }
        PerkId::UnderdogGrit => {
            stats.underdog_surge = 0.08 * lf;
        }
        PerkId::CleanSheetVault => {
            stats.clean_sheet_bonus_chips = 150 * l;
        }
        PerkId::YouthSurge => {
            stats.u21_all_stats_bonus = l as i8;
        }
        PerkId::LastMinuteDrama => {
            stats.last_minute_xg_bonus = 0.10 * lf;
            stats.last_minute_combo_mult = 3;
        }
        PerkId::LightspeedBlitz => {
            stats.pace_bonus = 6;
            stats.stamina_drain_mult = 0.0;
            stats.counter_big_chance = true;
        }
        PerkId::AimbotProtocol => {
            stats.woodwork_goal_chance = 1.0;
            stats.finishing_bonus = 4;
            stats.on_target_bonus = 0.25;
            stats.long_shot_combo_mult = 2;
        }
        PerkId::TheEnforcer => {
            stats.tackling_bonus = 2;
            stats.strength_bonus = 2;
            stats.red_card_negations = 1;
            stats.foul_chip_bonus = 200;
            stats.enforcer_foul_buff = true;
        }
        PerkId::SiegeEngine => {
            stats.strength_bonus = 2;
            stats.crossing_bonus = 2;
            stats.set_piece_xg_mult = 1.80;
            stats.set_piece_rate_bonus = 0.35;
            stats.header_nuke_chance = 0.15;
        }
        PerkId::TikiTakaJackpot => {
            stats.passing_bonus = 4;
            stats.vision_bonus = 4;
            stats.combo_per_pass_bonus = 4;
            stats.combo_floor_x4 = true;
            stats.every_5_passes_chips = 120;
        }
        PerkId::TheOctopus => {
            stats.goalkeeping_bonus = 8;
            stats.composure_bonus = 2;
            stats.save_combo_bonus = 2;
            stats.save_counter = true;
        }
        PerkId::SixthManOverdrive => {
            stats.sub_all_stats_bonus = 8;
            stats.sub_stamina_pct = 150.0;
            stats.sub_crit_shot = true;
            stats.sub_slots_bonus = 1;
        }
        PerkId::GoldenTouch => {
            stats.double_goal_chance = 0.25;
            stats.golden_touch = true;
            stats.chip_multiplier = 1.25;
            stats.crit_goal_chance = 0.10;
        }
    }
    stats
}

/// Human-readable scaling line for the Codex card at the given level.
pub fn perk_level_summary(id: PerkId, level: u8) -> String {
    let stats = perk_stats(id, level);
    match id {
        PerkId::RocketBoots => format!("+{} Pace (ATT/WG)", stats.pace_bonus),
        PerkId::OverclockedLungs => format!(
            "-{:.0}% High Press stamina drain",
            (1.0 - stats.high_press_drain_mult) * 100.0
        ),
        PerkId::GhostStriker => format!(
            "{:.0}% woodwork bounces in",
            stats.woodwork_goal_chance * 100.0
        ),
        PerkId::LongShotCannon => format!(
            "+{} Finishing · +{:.0}% long-shot frequency",
            stats.finishing_bonus,
            (stats.long_shot_frequency_mult - 1.0) * 100.0
        ),
        PerkId::CardShark => format!(
            "+{} Tackling · yellow cards pay {} Chips",
            stats.tackling_bonus, stats.yellow_chip_bonus
        ),
        PerkId::AnkleBreaker => format!(
            "+{} Tackling · +{:.0}% foul rate",
            stats.tackling_bonus,
            (stats.foul_multiplier - 1.0) * 100.0
        ),
        PerkId::ToweringPresence => format!(
            "+{} Strength · +{:.0}% set-piece xG",
            stats.strength_bonus,
            (stats.set_piece_xg_mult - 1.0) * 100.0
        ),
        PerkId::PinpointDelivery => format!(
            "+{} Crossing · +{:.0}% set-piece chance",
            stats.crossing_bonus,
            stats.set_piece_rate_bonus * 100.0
        ),
        PerkId::TikiTakaEngine => format!(
            "+{} Passing & Vision · +{} Combo per pass",
            stats.passing_bonus, stats.combo_per_pass_bonus
        ),
        PerkId::ComboShield => format!(
            "Blocks {} combo break{} per half",
            stats.combo_shield_blocks,
            if stats.combo_shield_blocks == 1 {
                ""
            } else {
                "s"
            }
        ),
        PerkId::BrickWallGk => format!(
            "+{} Goalkeeping · +{:.0}% save rate",
            stats.goalkeeping_bonus,
            stats.save_rate_bonus * 100.0
        ),
        PerkId::ClutchComposure => format!(
            "+{} Composure · +{:.0}% Locked In pressure",
            stats.composure_bonus,
            (stats.pressure_boost - 1.0) * 100.0
        ),
        PerkId::SuperSubSerum => {
            format!("Subs enter with +{} all stats", stats.sub_all_stats_bonus)
        }
        PerkId::BenchMob => format!(
            "+{} sub slot{} · +{:.0}% fresh-legs xG",
            stats.sub_slots_bonus,
            if stats.sub_slots_bonus == 1 { "" } else { "s" },
            stats.sub_xg_boost * 100.0
        ),
        PerkId::HighRoller => format!("+{:.0}% Chip payout", (stats.chip_multiplier - 1.0) * 100.0),
        PerkId::LoadedDice => format!(
            "{:.0}% Crit Goal · {:.0}% Lucky Save",
            stats.crit_goal_chance * 100.0,
            stats.lucky_save_chance * 100.0
        ),
        PerkId::GlassCannon => format!(
            "+{} Finishing · {} Tackling",
            stats.finishing_bonus, stats.tackling_bonus
        ),
        PerkId::TwelfthMan => format!("Home advantage x{:.2}", stats.home_advantage_mult),
        PerkId::VampireFang => format!(
            "Goals restore {:.0}% squad stamina",
            stats.goal_stamina_restore * 100.0
        ),
        PerkId::ChaosReferee => format!(
            "Cards pay {} Chips · +{:.0}% yellow rate · chaos penalties",
            stats.card_chip_bonus,
            (stats.yellow_multiplier - 1.0) * 100.0
        ),
        PerkId::UnderdogGrit => {
            format!("+{:.0}% stats while trailing", stats.underdog_surge * 100.0)
        }
        PerkId::CleanSheetVault => {
            format!("+{} Chips per clean sheet", stats.clean_sheet_bonus_chips)
        }
        PerkId::YouthSurge => format!(
            "U21 players get +{} to every attribute",
            stats.u21_all_stats_bonus
        ),
        PerkId::LastMinuteDrama => format!(
            "+{:.0}% xG and x3 Combo from 80'",
            stats.last_minute_xg_bonus * 100.0
        ),
        PerkId::LightspeedBlitz => {
            "0% stamina drain · +6 Pace · counters are Big Chances".to_string()
        }
        PerkId::AimbotProtocol => {
            "100% woodwork in · +25% on target · long shots x2 Combo".to_string()
        }
        PerkId::TheEnforcer => {
            "Bribed Ref negates 1st red · fouls pay +200 Chips & buff".to_string()
        }
        PerkId::SiegeEngine => "Set-piece xG x1.8 · 15% HEADER NUKE".to_string(),
        PerkId::TikiTakaJackpot => "Combo floor x4 · every 5 passes rains 120 Chips".to_string(),
        PerkId::TheOctopus => "+8 GK · saves add +2 Combo and trigger a counter".to_string(),
        PerkId::SixthManOverdrive => {
            "Subs: +8 all stats · 150% stamina · next shot Crit".to_string()
        }
        PerkId::GoldenTouch => "25% Double Goals · goals trigger instant Fever Time".to_string(),
    }
}

/// A fully aggregated set of match modifiers for the user's team.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoMatchModifiers {
    pub user_side: TeamSide,
    pub match_number: u32,
    pub boss_kind: Option<BossKind>,
    pub boss_gimmick: Option<String>,
    pub boss_start_goal_advantage: u8,
    pub boss_keeper_boost: f32,
    pub boss_counter_bonus: f32,
    pub stats: PerkStats,
    pub active_perks: Vec<(PerkId, u8)>,
    pub u21_player_ids: Vec<crate::PlayerId>,
    pub u21_bonus: i8,
    #[serde(default)]
    pub archetype: Option<StarterArchetype>,
    #[serde(default)]
    pub run_modifiers: BTreeSet<RunModifier>,
    #[serde(default)]
    pub active_booster: Option<BoosterKind>,
}

impl CasinoMatchModifiers {
    pub fn from_run(
        run: &CasinoRun,
        boss_kind: Option<BossKind>,
        boss_gimmick: Option<String>,
        boss_start_goal_advantage: u8,
        boss_keeper_boost: f32,
        boss_counter_bonus: f32,
    ) -> Self {
        let stats = run.effective_perk_stats();
        let active_perks: Vec<(PerkId, u8)> = run
            .perks
            .iter()
            .filter(|(_, level)| **level > 0)
            .map(|(&perk, &level)| (perk, level))
            .collect();
        let u21_player_ids: Vec<crate::PlayerId> = run
            .starters
            .iter()
            .filter(|id| {
                run.squad
                    .iter()
                    .any(|player| player.id == **id && player.age <= 21)
            })
            .copied()
            .collect();
        Self {
            user_side: TeamSide::Home,
            match_number: run.match_number,
            boss_kind,
            boss_gimmick,
            boss_start_goal_advantage,
            boss_keeper_boost,
            boss_counter_bonus,
            stats,
            active_perks,
            u21_player_ids,
            u21_bonus: stats.u21_all_stats_bonus,
            archetype: Some(run.archetype),
            run_modifiers: run.run_modifiers.clone(),
            active_booster: run.active_booster,
        }
    }

    pub fn has_active(&self, id: PerkId) -> bool {
        self.active_perks.iter().any(|(perk, _)| *perk == id)
    }

    pub fn has_archetype(&self, archetype: StarterArchetype) -> bool {
        self.archetype == Some(archetype)
    }

    pub fn has_modifier(&self, modifier: RunModifier) -> bool {
        self.run_modifiers.contains(&modifier)
    }

    pub fn combo_gain_multiplier(&self) -> f32 {
        self.run_modifiers
            .iter()
            .map(|modifier| modifier.combo_multiplier())
            .product::<f32>()
            .max(1.0)
    }
}

/// Evolution-ready recipes from a perk-level map.
pub fn ready_evolutions(levels: &BTreeMap<PerkId, u8>) -> Vec<EvolutionRecipe> {
    EVOLUTION_RECIPES
        .into_iter()
        .filter(|recipe| {
            levels.get(&recipe.core).copied().unwrap_or(0) >= 5
                && levels.get(&recipe.catalyst).copied().unwrap_or(0) >= 1
                && levels.get(&recipe.evolved).copied().unwrap_or(0) == 0
        })
        .collect()
}

/// Perks unlocked by default or through a completed challenge.
pub fn perk_unlocked(id: PerkId, completed: &std::collections::BTreeSet<ChallengeId>) -> bool {
    if let Some(challenge) = perk_def(id).unlock_challenge {
        if completed.contains(&challenge) {
            return true;
        }
    } else {
        return true;
    }
    // Preserve rewards earned under legacy challenge IDs on existing saves.
    match id {
        PerkId::CardShark => completed.contains(&ChallengeId::DirtyDozen),
        PerkId::VampireFang => completed.contains(&ChallengeId::FirstBlood),
        _ => false,
    }
}

/// Rarity/emphasis used when a callout is raised for a perk proc.
pub fn perk_callout_intensity(id: PerkId) -> CalloutIntensity {
    if matches!(
        id,
        PerkId::GoldenTouch
            | PerkId::TheEnforcer
            | PerkId::TikiTakaJackpot
            | PerkId::LightspeedBlitz
            | PerkId::AimbotProtocol
            | PerkId::SiegeEngine
            | PerkId::SixthManOverdrive
    ) {
        CalloutIntensity::Jackpot
    } else if matches!(
        id,
        PerkId::GhostStriker
            | PerkId::TheOctopus
            | PerkId::UnderdogGrit
            | PerkId::LastMinuteDrama
            | PerkId::HighRoller
    ) {
        CalloutIntensity::Big
    } else {
        CalloutIntensity::Normal
    }
}
