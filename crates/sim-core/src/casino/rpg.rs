//! Character-centric Chaos Mode RPG definitions.
//!
//! Twelve footballer classes, twelve quirks, twenty-four trinkets, resolve
//! states, wounds, and positional blood bonds. These types are shared by the
//! run state, the match engine, the persistence layer, and the soak bots.

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position, PositionGroup};
use crate::rng::SplitMix64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerClass {
    Ironclad,
    HexKeeper,
    Butcher,
    Sentinel,
    Marauder,
    Puppeteer,
    Flagellant,
    Saboteur,
    Executioner,
    Highwayman,
    Juggernaut,
    Vessel,
}

impl PlayerClass {
    pub const ALL: [Self; 12] = [
        Self::Ironclad,
        Self::HexKeeper,
        Self::Butcher,
        Self::Sentinel,
        Self::Marauder,
        Self::Puppeteer,
        Self::Flagellant,
        Self::Saboteur,
        Self::Executioner,
        Self::Highwayman,
        Self::Juggernaut,
        Self::Vessel,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Ironclad => "ironclad",
            Self::HexKeeper => "hex_keeper",
            Self::Butcher => "butcher",
            Self::Sentinel => "sentinel",
            Self::Marauder => "marauder",
            Self::Puppeteer => "puppeteer",
            Self::Flagellant => "flagellant",
            Self::Saboteur => "saboteur",
            Self::Executioner => "executioner",
            Self::Highwayman => "highwayman",
            Self::Juggernaut => "juggernaut",
            Self::Vessel => "vessel",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Ironclad => "Ironclad",
            Self::HexKeeper => "Hex-Keeper",
            Self::Butcher => "Butcher",
            Self::Sentinel => "Sentinel",
            Self::Marauder => "Marauder",
            Self::Puppeteer => "Puppeteer",
            Self::Flagellant => "Flagellant",
            Self::Saboteur => "Saboteur",
            Self::Executioner => "Executioner",
            Self::Highwayman => "Highwayman",
            Self::Juggernaut => "Juggernaut",
            Self::Vessel => "Vessel",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Ironclad => "🛡️",
            Self::HexKeeper => "🧿",
            Self::Butcher => "🪓",
            Self::Sentinel => "🗿",
            Self::Marauder => "🐺",
            Self::Puppeteer => "🪆",
            Self::Flagellant => "⛓️",
            Self::Saboteur => "🗡️",
            Self::Executioner => "⚔️",
            Self::Highwayman => "🐎",
            Self::Juggernaut => "🦏",
            Self::Vessel => "🩸",
        }
    }

    pub const fn group_code(self) -> &'static str {
        match self {
            Self::Ironclad | Self::HexKeeper => "GK",
            Self::Butcher | Self::Sentinel | Self::Marauder => "DEF",
            Self::Puppeteer | Self::Flagellant | Self::Saboteur => "MID",
            Self::Executioner | Self::Highwayman | Self::Juggernaut | Self::Vessel => "ATT",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Ironclad => {
                "Saves clear -6 Stress from the backline and briefly boosts DEF Marking."
            }
            Self::HexKeeper => {
                "Slashes opponent 1v1 and penalty finishing and hexes missed shots."
            }
            Self::Butcher => {
                "Bone-crunching tackles shred target stamina and raise knock chance; slight foul uptick."
            }
            Self::Sentinel => {
                "Blocks shots and intercepts lethal blows aimed at adjacent Wounded teammates."
            }
            Self::Marauder => {
                "Overlapping transition bursts boost wing and cross xG."
            }
            Self::Puppeteer => {
                "Key passes grant the shooter +3 Finishing and Composure on that chance."
            }
            Self::Flagellant => {
                "Burns extra stamina each tick to dominate midfield and thrives at 50+ Stress."
            }
            Self::Saboteur => {
                "Baits fouls and cards while pushing rival stars into errors."
            }
            Self::Executioner => {
                "Heavy bonus xG against fatigued (<60% stamina) or shaken defences."
            }
            Self::Highwayman => {
                "Lethal pace and ruthless counter-attack conversion."
            }
            Self::Juggernaut => {
                "Dominant aerial and set-piece conversion with knockdown assists."
            }
            Self::Vessel => {
                "Fragile prodigy. Gains +1 to two key attributes after every match survived on the pitch."
            }
        }
    }

    pub fn fits(self, position: Position) -> bool {
        match position.group() {
            PositionGroup::Goalkeeper => matches!(self, Self::Ironclad | Self::HexKeeper),
            PositionGroup::Defence => {
                matches!(self, Self::Butcher | Self::Sentinel | Self::Marauder)
            }
            PositionGroup::Midfield => {
                matches!(self, Self::Puppeteer | Self::Flagellant | Self::Saboteur)
            }
            PositionGroup::Attack => matches!(
                self,
                Self::Executioner | Self::Highwayman | Self::Juggernaut | Self::Vessel
            ),
        }
    }
}

pub(crate) fn random_class_for_position(rng: &mut SplitMix64, position: Position) -> PlayerClass {
    let choices: &[PlayerClass] = match position.group() {
        PositionGroup::Goalkeeper => &[PlayerClass::Ironclad, PlayerClass::HexKeeper],
        PositionGroup::Defence => &[
            PlayerClass::Butcher,
            PlayerClass::Sentinel,
            PlayerClass::Marauder,
        ],
        PositionGroup::Midfield => &[
            PlayerClass::Puppeteer,
            PlayerClass::Flagellant,
            PlayerClass::Saboteur,
        ],
        PositionGroup::Attack => &[
            PlayerClass::Executioner,
            PlayerClass::Highwayman,
            PlayerClass::Juggernaut,
            PlayerClass::Vessel,
        ],
    };
    choices[rng.range_usize(0, choices.len() - 1)]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuirkId {
    Clutch,
    IronLungs,
    Bloodthirsty,
    FieldMarshal,
    DeadBallSavant,
    Stoic,
    GlassBones,
    HotHead,
    Selfish,
    Choker,
    Mercenary,
    FrailLungs,
}

impl QuirkId {
    pub const ALL: [Self; 12] = [
        Self::Clutch,
        Self::IronLungs,
        Self::Bloodthirsty,
        Self::FieldMarshal,
        Self::DeadBallSavant,
        Self::Stoic,
        Self::GlassBones,
        Self::HotHead,
        Self::Selfish,
        Self::Choker,
        Self::Mercenary,
        Self::FrailLungs,
    ];

    pub const POSITIVE: [Self; 6] = [
        Self::Clutch,
        Self::IronLungs,
        Self::Bloodthirsty,
        Self::FieldMarshal,
        Self::DeadBallSavant,
        Self::Stoic,
    ];

    pub const NEGATIVE: [Self; 6] = [
        Self::GlassBones,
        Self::HotHead,
        Self::Selfish,
        Self::Choker,
        Self::Mercenary,
        Self::FrailLungs,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Clutch => "clutch",
            Self::IronLungs => "iron_lungs",
            Self::Bloodthirsty => "bloodthirsty",
            Self::FieldMarshal => "field_marshal",
            Self::DeadBallSavant => "dead_ball_savant",
            Self::Stoic => "stoic",
            Self::GlassBones => "glass_bones",
            Self::HotHead => "hot_head",
            Self::Selfish => "selfish",
            Self::Choker => "choker",
            Self::Mercenary => "mercenary",
            Self::FrailLungs => "frail_lungs",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|quirk| quirk.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Clutch => "Clutch",
            Self::IronLungs => "Iron Lungs",
            Self::Bloodthirsty => "Bloodthirsty",
            Self::FieldMarshal => "Field Marshal",
            Self::DeadBallSavant => "Dead-Ball Savant",
            Self::Stoic => "Stoic",
            Self::GlassBones => "Glass Bones",
            Self::HotHead => "Hot Head",
            Self::Selfish => "Selfish",
            Self::Choker => "Choker",
            Self::Mercenary => "Mercenary",
            Self::FrailLungs => "Frail Lungs",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::Clutch => "🧊",
            Self::IronLungs => "🫁",
            Self::Bloodthirsty => "🩸",
            Self::FieldMarshal => "🎖️",
            Self::DeadBallSavant => "⚽",
            Self::Stoic => "🗿",
            Self::GlassBones => "🦴",
            Self::HotHead => "🔥",
            Self::Selfish => "🐍",
            Self::Choker => "😰",
            Self::Mercenary => "💰",
            Self::FrailLungs => "🌬️",
        }
    }

    pub const fn is_positive(self) -> bool {
        matches!(
            self,
            Self::Clutch
                | Self::IronLungs
                | Self::Bloodthirsty
                | Self::FieldMarshal
                | Self::DeadBallSavant
                | Self::Stoic
        )
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Clutch => {
                "Late-game composure surges when the score is tight (+8% xG after 75')."
            }
            Self::IronLungs => "Burns 20% less stamina across the match.",
            Self::Bloodthirsty => "Hunts goals when trailing or level late (+8% xG).",
            Self::FieldMarshal => "Organises the team (+3% attack and defence while on the pitch).",
            Self::DeadBallSavant => "Set pieces become weapons (+15% set-piece rate and +20% xG).",
            Self::Stoic => "Resists stress (-25% stress gain) and steadies Resolve (+8% Virtue).",
            Self::GlassBones => "Fragile frame: wound and knock chance rises sharply (+50%).",
            Self::HotHead => "Foul and card risk rises sharply (+50%).",
            Self::Selfish => "Takes speculative shots over passes (more shots, lower quality).",
            Self::Choker => "Big chances missed add extra Stress and finish slightly colder.",
            Self::Mercenary => "Only half recovers from a benched week; loyalty is for sale.",
            Self::FrailLungs => "Stamina drains 25% faster on the pitch.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrinketRarity {
    Common,
    Rare,
    Boss,
}

impl TrinketRarity {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Common => "common",
            Self::Rare => "rare",
            Self::Boss => "boss",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Rare => "Rare",
            Self::Boss => "Boss",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrinketId {
    IronShinpads,
    LuckyBoots,
    LeatherGloves,
    RustedCleats,
    Bandolier,
    PocketWatch,
    BrassWhistle,
    RaggedCharm,
    BloodiedBandage,
    CursedCleats,
    GravekeepersBell,
    JestersMask,
    WardensLedger,
    BoneDice,
    ReliquaryFlask,
    ExecutionersHood,
    CrownOfThorns,
    HeartOfThePitch,
    GuillotineBlade,
    MartyrsChains,
    WolfsbloodVial,
    SaintsVertebrae,
    AbyssalLedger,
    TorchbearersEmber,
}

impl TrinketId {
    pub const ALL: [Self; 24] = [
        Self::IronShinpads,
        Self::LuckyBoots,
        Self::LeatherGloves,
        Self::RustedCleats,
        Self::Bandolier,
        Self::PocketWatch,
        Self::BrassWhistle,
        Self::RaggedCharm,
        Self::BloodiedBandage,
        Self::CursedCleats,
        Self::GravekeepersBell,
        Self::JestersMask,
        Self::WardensLedger,
        Self::BoneDice,
        Self::ReliquaryFlask,
        Self::ExecutionersHood,
        Self::CrownOfThorns,
        Self::HeartOfThePitch,
        Self::GuillotineBlade,
        Self::MartyrsChains,
        Self::WolfsbloodVial,
        Self::SaintsVertebrae,
        Self::AbyssalLedger,
        Self::TorchbearersEmber,
    ];

    pub const COMMON: [Self; 8] = [
        Self::IronShinpads,
        Self::LuckyBoots,
        Self::LeatherGloves,
        Self::RustedCleats,
        Self::Bandolier,
        Self::PocketWatch,
        Self::BrassWhistle,
        Self::RaggedCharm,
    ];

    pub const RARE: [Self; 8] = [
        Self::BloodiedBandage,
        Self::CursedCleats,
        Self::GravekeepersBell,
        Self::JestersMask,
        Self::WardensLedger,
        Self::BoneDice,
        Self::ReliquaryFlask,
        Self::ExecutionersHood,
    ];

    pub const BOSS: [Self; 8] = [
        Self::CrownOfThorns,
        Self::HeartOfThePitch,
        Self::GuillotineBlade,
        Self::MartyrsChains,
        Self::WolfsbloodVial,
        Self::SaintsVertebrae,
        Self::AbyssalLedger,
        Self::TorchbearersEmber,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::IronShinpads => "iron_shinpads",
            Self::LuckyBoots => "lucky_boots",
            Self::LeatherGloves => "leather_gloves",
            Self::RustedCleats => "rusted_cleats",
            Self::Bandolier => "bandolier",
            Self::PocketWatch => "pocket_watch",
            Self::BrassWhistle => "brass_whistle",
            Self::RaggedCharm => "ragged_charm",
            Self::BloodiedBandage => "bloodied_bandage",
            Self::CursedCleats => "cursed_cleats",
            Self::GravekeepersBell => "gravekeepers_bell",
            Self::JestersMask => "jesters_mask",
            Self::WardensLedger => "wardens_ledger",
            Self::BoneDice => "bone_dice",
            Self::ReliquaryFlask => "reliquary_flask",
            Self::ExecutionersHood => "executioners_hood",
            Self::CrownOfThorns => "crown_of_thorns",
            Self::HeartOfThePitch => "heart_of_the_pitch",
            Self::GuillotineBlade => "guillotine_blade",
            Self::MartyrsChains => "martyrs_chains",
            Self::WolfsbloodVial => "wolfsblood_vial",
            Self::SaintsVertebrae => "saints_vertebrae",
            Self::AbyssalLedger => "abyssal_ledger",
            Self::TorchbearersEmber => "torchbearers_ember",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|trinket| trinket.code() == code)
    }

    pub const fn rarity(self) -> TrinketRarity {
        match self {
            Self::IronShinpads
            | Self::LuckyBoots
            | Self::LeatherGloves
            | Self::RustedCleats
            | Self::Bandolier
            | Self::PocketWatch
            | Self::BrassWhistle
            | Self::RaggedCharm => TrinketRarity::Common,
            Self::BloodiedBandage
            | Self::CursedCleats
            | Self::GravekeepersBell
            | Self::JestersMask
            | Self::WardensLedger
            | Self::BoneDice
            | Self::ReliquaryFlask
            | Self::ExecutionersHood => TrinketRarity::Rare,
            _ => TrinketRarity::Boss,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::IronShinpads => "Iron Shinpads",
            Self::LuckyBoots => "Lucky Boots",
            Self::LeatherGloves => "Leather Gloves",
            Self::RustedCleats => "Rusted Cleats",
            Self::Bandolier => "Bandolier",
            Self::PocketWatch => "Pocket Watch",
            Self::BrassWhistle => "Brass Whistle",
            Self::RaggedCharm => "Ragged Charm",
            Self::BloodiedBandage => "Bloodied Bandage",
            Self::CursedCleats => "Cursed Cleats",
            Self::GravekeepersBell => "Gravekeeper's Bell",
            Self::JestersMask => "Jester's Mask",
            Self::WardensLedger => "Warden's Ledger",
            Self::BoneDice => "Bone Dice",
            Self::ReliquaryFlask => "Reliquary Flask",
            Self::ExecutionersHood => "Executioner's Hood",
            Self::CrownOfThorns => "Crown of Thorns",
            Self::HeartOfThePitch => "Heart of the Pitch",
            Self::GuillotineBlade => "Guillotine Blade",
            Self::MartyrsChains => "Martyr's Chains",
            Self::WolfsbloodVial => "Wolfsblood Vial",
            Self::SaintsVertebrae => "Saint's Vertebrae",
            Self::AbyssalLedger => "Abyssal Ledger",
            Self::TorchbearersEmber => "Torchbearer's Ember",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            Self::IronShinpads => "🦵",
            Self::LuckyBoots => "👢",
            Self::LeatherGloves => "🧤",
            Self::RustedCleats => "🥾",
            Self::Bandolier => "🎽",
            Self::PocketWatch => "⌛",
            Self::BrassWhistle => "📯",
            Self::RaggedCharm => "🧿",
            Self::BloodiedBandage => "🩹",
            Self::CursedCleats => "☠️",
            Self::GravekeepersBell => "🔔",
            Self::JestersMask => "🎭",
            Self::WardensLedger => "📜",
            Self::BoneDice => "🎲",
            Self::ReliquaryFlask => "⚗️",
            Self::ExecutionersHood => "🪓",
            Self::CrownOfThorns => "👑",
            Self::HeartOfThePitch => "🫀",
            Self::GuillotineBlade => "🔪",
            Self::MartyrsChains => "⛓️",
            Self::WolfsbloodVial => "🐺",
            Self::SaintsVertebrae => "🦴",
            Self::AbyssalLedger => "📕",
            Self::TorchbearersEmber => "🔥",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::IronShinpads => "+2 Tackling, +1 Strength, -1 Pace.",
            Self::LuckyBoots => "+2 Pace, +1 Dribbling.",
            Self::LeatherGloves => "+2 Goalkeeping, +1 Decisions.",
            Self::RustedCleats => "+2 Finishing, -1 Composure.",
            Self::Bandolier => "+2 Strength, +1 Tackling.",
            Self::PocketWatch => "+2 Decisions, +1 Composure.",
            Self::BrassWhistle => "+2 Leadership; stress gain -15%.",
            Self::RaggedCharm => "+2 Composure, -1 Pace.",
            Self::BloodiedBandage => "+2 Stamina, +1 Work Rate; stamina drain -10%.",
            Self::CursedCleats => "+3 Finishing, -2 Composure.",
            Self::GravekeepersBell => "+2 Marking, +2 Tackling, -1 Pace.",
            Self::JestersMask => "+2 Dribbling, +1 Crossing, +1 Vision; stress gain +15%.",
            Self::WardensLedger => "+2 Decisions, +2 Leadership, -1 Stamina.",
            Self::BoneDice => "+2 Composure, +1 Finishing; Resolve Virtue +5%.",
            Self::ReliquaryFlask => "Resolve Virtue +12%; stress gain -20%; -1 Stamina.",
            Self::ExecutionersHood => "+2 Finishing, +1 Strength; foul risk +35%.",
            Self::CrownOfThorns => {
                "+3 Composure, +2 Leadership; Resolve Virtue +10%; stress gain +10%."
            }
            Self::HeartOfThePitch => "+3 Stamina, +2 Strength, +1 Work Rate, -2 Pace.",
            Self::GuillotineBlade => "+3 Finishing, +1 Strength; foul risk +25%.",
            Self::MartyrsChains => "+2 Tackling, +2 Marking, +2 Composure; injury risk +25%.",
            Self::WolfsbloodVial => "+3 Pace, +2 Finishing; stress gain +25%; foul risk +20%.",
            Self::SaintsVertebrae => "+3 Goalkeeping, +2 Marking, -2 Pace.",
            Self::AbyssalLedger => "+1 all attributes; stress gain +20%.",
            Self::TorchbearersEmber => "+25% Crown payouts; Resolve Virtue +8%; -1 Stamina.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrinketEffects {
    pub attr_bonuses: [i8; 15],
    pub stress_gain_mult: f32,
    pub virtue_bonus: f32,
    pub stamina_drain_mult: f32,
    pub foul_risk_mult: f32,
    pub injury_mult: f32,
    pub crown_bonus_pct: f32,
    pub stamina_recovery_bonus: f32,
    pub stress_recovery_bonus: f32,
}

impl Default for TrinketEffects {
    fn default() -> Self {
        Self {
            attr_bonuses: [0; 15],
            stress_gain_mult: 1.0,
            virtue_bonus: 0.0,
            stamina_drain_mult: 1.0,
            foul_risk_mult: 1.0,
            injury_mult: 1.0,
            crown_bonus_pct: 0.0,
            stamina_recovery_bonus: 0.0,
            stress_recovery_bonus: 0.0,
        }
    }
}

fn attr_bonus(mut effects: TrinketEffects, index: usize, delta: i8) -> TrinketEffects {
    effects.attr_bonuses[index] = effects.attr_bonuses[index].saturating_add(delta);
    effects
}

pub fn trinket_effects(id: TrinketId) -> TrinketEffects {
    let mut e = TrinketEffects::default();
    match id {
        TrinketId::IronShinpads => {
            e = attr_bonus(e, 3, 2);
            e = attr_bonus(e, 14, 1);
            e = attr_bonus(e, 12, -1);
        }
        TrinketId::LuckyBoots => {
            e = attr_bonus(e, 12, 2);
            e = attr_bonus(e, 2, 1);
        }
        TrinketId::LeatherGloves => {
            e = attr_bonus(e, 6, 2);
            e = attr_bonus(e, 7, 1);
        }
        TrinketId::RustedCleats => {
            e = attr_bonus(e, 0, 2);
            e = attr_bonus(e, 9, -1);
        }
        TrinketId::Bandolier => {
            e = attr_bonus(e, 14, 2);
            e = attr_bonus(e, 3, 1);
        }
        TrinketId::PocketWatch => {
            e = attr_bonus(e, 7, 2);
            e = attr_bonus(e, 9, 1);
        }
        TrinketId::BrassWhistle => {
            e = attr_bonus(e, 11, 2);
            e.stress_gain_mult *= 0.85;
        }
        TrinketId::RaggedCharm => {
            e = attr_bonus(e, 9, 2);
            e = attr_bonus(e, 12, -1);
        }
        TrinketId::BloodiedBandage => {
            e = attr_bonus(e, 13, 2);
            e = attr_bonus(e, 10, 1);
            e.stamina_drain_mult *= 0.90;
        }
        TrinketId::CursedCleats => {
            e = attr_bonus(e, 0, 3);
            e = attr_bonus(e, 9, -2);
        }
        TrinketId::GravekeepersBell => {
            e = attr_bonus(e, 4, 2);
            e = attr_bonus(e, 3, 2);
            e = attr_bonus(e, 12, -1);
        }
        TrinketId::JestersMask => {
            e = attr_bonus(e, 2, 2);
            e = attr_bonus(e, 5, 1);
            e = attr_bonus(e, 8, 1);
            e.stress_gain_mult *= 1.15;
        }
        TrinketId::WardensLedger => {
            e = attr_bonus(e, 7, 2);
            e = attr_bonus(e, 11, 2);
            e = attr_bonus(e, 13, -1);
        }
        TrinketId::BoneDice => {
            e = attr_bonus(e, 9, 2);
            e = attr_bonus(e, 0, 1);
            e.virtue_bonus += 0.05;
        }
        TrinketId::ReliquaryFlask => {
            e.virtue_bonus += 0.12;
            e.stress_gain_mult *= 0.80;
            e = attr_bonus(e, 13, -1);
        }
        TrinketId::ExecutionersHood => {
            e = attr_bonus(e, 0, 2);
            e = attr_bonus(e, 14, 1);
            e.foul_risk_mult *= 1.35;
        }
        TrinketId::CrownOfThorns => {
            e = attr_bonus(e, 9, 3);
            e = attr_bonus(e, 11, 2);
            e.virtue_bonus += 0.10;
            e.stress_gain_mult *= 1.10;
        }
        TrinketId::HeartOfThePitch => {
            e = attr_bonus(e, 13, 3);
            e = attr_bonus(e, 14, 2);
            e = attr_bonus(e, 10, 1);
            e = attr_bonus(e, 12, -2);
        }
        TrinketId::GuillotineBlade => {
            e = attr_bonus(e, 0, 3);
            e = attr_bonus(e, 14, 1);
            e.foul_risk_mult *= 1.25;
        }
        TrinketId::MartyrsChains => {
            e = attr_bonus(e, 3, 2);
            e = attr_bonus(e, 4, 2);
            e = attr_bonus(e, 9, 2);
            e.injury_mult *= 1.25;
        }
        TrinketId::WolfsbloodVial => {
            e = attr_bonus(e, 12, 3);
            e = attr_bonus(e, 0, 2);
            e.stress_gain_mult *= 1.25;
            e.foul_risk_mult *= 1.20;
        }
        TrinketId::SaintsVertebrae => {
            e = attr_bonus(e, 6, 3);
            e = attr_bonus(e, 4, 2);
            e = attr_bonus(e, 12, -2);
        }
        TrinketId::AbyssalLedger => {
            for index in 0..15 {
                e = attr_bonus(e, index, 1);
            }
            e.stress_gain_mult *= 1.20;
        }
        TrinketId::TorchbearersEmber => {
            e = attr_bonus(e, 13, -1);
            e.crown_bonus_pct += 0.25;
            e.virtue_bonus += 0.08;
        }
    }
    e
}

pub fn trinket_price(id: TrinketId) -> u32 {
    match id.rarity() {
        TrinketRarity::Common => 120,
        TrinketRarity::Rare => 260,
        TrinketRarity::Boss => 520,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VirtueKind {
    Unbreakable,
    Bloodlust,
    IronGeneral,
}

impl VirtueKind {
    pub const ALL: [Self; 3] = [Self::Unbreakable, Self::Bloodlust, Self::IronGeneral];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Unbreakable => "unbreakable",
            Self::Bloodlust => "bloodlust",
            Self::IronGeneral => "iron_general",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Unbreakable => "Unbreakable",
            Self::Bloodlust => "Bloodlust",
            Self::IronGeneral => "Iron General",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Unbreakable => "+3 core attributes; shrugs off pressure and knocks.",
            Self::Bloodlust => "+3 core attributes; hunts blood and goals.",
            Self::IronGeneral => "+3 core attributes; steadies the whole line.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfflictionKind {
    Rattled,
    Reckless,
    Selfish,
}

impl AfflictionKind {
    pub const ALL: [Self; 3] = [Self::Rattled, Self::Reckless, Self::Selfish];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Rattled => "rattled",
            Self::Reckless => "reckless",
            Self::Selfish => "selfish",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Rattled => "Rattled",
            Self::Reckless => "Reckless",
            Self::Selfish => "Selfish",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Rattled => "-2 Composure and Finishing for the rest of the match.",
            Self::Reckless => "Foul and card risk climb sharply.",
            Self::Selfish => "Forces low-xG shots over passes.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolveState {
    Virtuous(VirtueKind),
    Afflicted(AfflictionKind),
}

impl ResolveState {
    pub fn label(self) -> String {
        match self {
            Self::Virtuous(kind) => kind.name().to_string(),
            Self::Afflicted(kind) => kind.name().to_string(),
        }
    }

    pub fn is_virtuous(self) -> bool {
        matches!(self, Self::Virtuous(_))
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(rename_all = "snake_case")]
pub enum WoundState {
    #[default]
    Healthy,
    Battered,
    Wounded,
}

impl WoundState {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Healthy => "healthy",
            Self::Battered => "battered",
            Self::Wounded => "wounded",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Healthy => "Healthy",
            Self::Battered => "Battered",
            Self::Wounded => "Wounded · Death's Door",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Healthy => 0,
            Self::Battered => 1,
            Self::Wounded => 2,
        }
    }

    pub const fn is_wounded(self) -> bool {
        matches!(self, Self::Wounded)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BloodBondKind {
    Guillotine,
    IronAbattoir,
    GallowsCross,
    Inquisition,
    SwornBrethren,
}

impl BloodBondKind {
    pub const NAMED: [Self; 4] = [
        Self::Guillotine,
        Self::IronAbattoir,
        Self::GallowsCross,
        Self::Inquisition,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Guillotine => "guillotine",
            Self::IronAbattoir => "iron_abattoir",
            Self::GallowsCross => "gallows_cross",
            Self::Inquisition => "inquisition",
            Self::SwornBrethren => "sworn_brethren",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        [
            Self::Guillotine,
            Self::IronAbattoir,
            Self::GallowsCross,
            Self::Inquisition,
            Self::SwornBrethren,
        ]
        .into_iter()
        .find(|bond| bond.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Guillotine => "The Guillotine",
            Self::IronAbattoir => "Iron Abattoir",
            Self::GallowsCross => "Gallows Cross",
            Self::Inquisition => "Inquisition",
            Self::SwornBrethren => "Sworn Brethren",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Guillotine => {
                "Puppeteer + Executioner: +6% team xG and sharper key-pass executions."
            }
            Self::IronAbattoir => {
                "Butcher + Sentinel: +8% defence, harder tackles, and stronger shot blocks."
            }
            Self::GallowsCross => {
                "Marauder + Juggernaut: +8% crossing/set-piece xG and dominant headers."
            }
            Self::Inquisition => {
                "Flagellant + Saboteur: +5% team control and +15% opponent foul/card pressure."
            }
            Self::SwornBrethren => {
                "3+ adjacent countrymen: +4% attack/defence, +5% Virtue, -10% Stress gain."
            }
        }
    }
}

/// Attribute indices shared by the UI, class growth, veteran stars, and tests.
/// Order: Fin, Pas, Dri, Tac, Mar, Cro, GK, Dec, Vis, Com, Wor, Lea, Pac, Sta, Str.
pub fn position_core_attributes(position: Position) -> [usize; 4] {
    match position {
        Position::Goalkeeper => [6, 7, 9, 11],
        Position::CentreBack => [3, 4, 14, 7],
        Position::LeftBack | Position::RightBack => [3, 5, 12, 4],
        Position::DefensiveMidfielder => [3, 4, 1, 14],
        Position::CentreMidfielder => [1, 8, 13, 7],
        Position::AttackingMidfielder => [1, 8, 2, 9],
        Position::LeftWing | Position::RightWing => [12, 2, 5, 0],
        Position::Striker => [0, 12, 9, 14],
    }
}

pub fn position_key_attributes(position: Position) -> [usize; 3] {
    let core = position_core_attributes(position);
    [core[0], core[1], core[2]]
}

pub fn attribute_name(index: usize) -> &'static str {
    const NAMES: [&str; 15] = [
        "Finishing",
        "Passing",
        "Dribbling",
        "Tackling",
        "Marking",
        "Crossing",
        "Goalkeeping",
        "Decisions",
        "Vision",
        "Composure",
        "Work rate",
        "Leadership",
        "Pace",
        "Stamina",
        "Strength",
    ];
    NAMES.get(index).copied().unwrap_or("Attribute")
}

pub fn get_attribute(attrs: &Attributes, index: usize) -> u8 {
    attrs.values().get(index).copied().unwrap_or(1)
}

pub fn set_attribute(attrs: &mut Attributes, index: usize, value: u8) {
    let mut values = attrs.values();
    if let Some(slot) = values.get_mut(index) {
        *slot = value.clamp(1, 20);
        *attrs = Attributes::from_values(values);
    }
}

pub fn bump_attribute(attrs: &mut Attributes, index: usize, delta: i32) {
    let current = i32::from(get_attribute(attrs, index));
    set_attribute(attrs, index, (current + delta).clamp(1, 20) as u8);
}

pub fn apply_core_bonus(attrs: &mut Attributes, position: Position, delta: i32) {
    for index in position_core_attributes(position) {
        bump_attribute(attrs, index, delta);
    }
}

pub fn off_bonus(attrs: &mut Attributes, index: usize, delta: i8) {
    bump_attribute(attrs, index, i32::from(delta));
}

/// Deterministic roll for a new recruit's class while ensuring Vessel appears
/// in the early tiers as required by the Tavern design.
pub(crate) fn roll_recruit_class(
    rng: &mut SplitMix64,
    position: Position,
    tier: u8,
    allow_vessel: bool,
) -> PlayerClass {
    if allow_vessel && position.group() == PositionGroup::Attack && tier <= 2 && rng.chance(28) {
        return PlayerClass::Vessel;
    }
    random_class_for_position(rng, position)
}
