//! Persistent Chaos Mode challenges (24 active deeds).

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::archetypes::StarterArchetype;
use super::modifiers::RunModifier;
use super::rpg::PlayerClass;
use super::run::{CasinoMeta, CasinoRun};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeGroup {
    Core,
    ClassMastery,
    GuildMastery,
}

impl ChallengeGroup {
    pub const ALL: [Self; 3] = [Self::Core, Self::ClassMastery, Self::GuildMastery];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::ClassMastery => "class_mastery",
            Self::GuildMastery => "guild_mastery",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Core => "Core Rites",
            Self::ClassMastery => "Class Masteries",
            Self::GuildMastery => "Guild Clears",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeId {
    // Active 24 (10 core)
    FirstBlood,
    BossSlayer,
    GiantKiller,
    CasinoChampion,
    BloodBond,
    SwornBrethren,
    DeathsDoor,
    VirtueComeback,
    DregPromotion,
    VesselBloom,
    // Class masteries (8)
    IroncladMastery,
    ButcherMastery,
    PuppeteerMastery,
    FlagellantMastery,
    ExecutionerMastery,
    HighwaymanMastery,
    JuggernautMastery,
    VesselMastery,
    // Guild clears (6)
    PenalLegionMastery,
    FallenAcademyMastery,
    IronBrotherhoodMastery,
    BloodCultMastery,
    GildedMercenariesMastery,
    WatchmenMastery,
    // Legacy old save codes retained for deserialization.
    DirtyDozen,
    HatTrickHero,
    ComboGod,
    Goalfest,
    ComebackKid,
    BrickWall,
    Evolutionist,
    HighRoller,
    PaceMerchantsMastery,
    SetPieceBruisersMastery,
    HighRollersMastery,
    TikiTakaMastery,
    ChaosCultMastery,
    WonderkidFactoryMastery,
    TheFortressMastery,
    SixthManSyndicateMastery,
    EvolutionMaster,
    EndlessAce,
    HyperRunner,
    HighStakesWinner,
    FlawlessChampion,
    SuddenDeathHero,
}

impl ChallengeId {
    pub const ALL: [Self; 24] = [
        Self::FirstBlood,
        Self::BossSlayer,
        Self::GiantKiller,
        Self::CasinoChampion,
        Self::BloodBond,
        Self::SwornBrethren,
        Self::DeathsDoor,
        Self::VirtueComeback,
        Self::DregPromotion,
        Self::VesselBloom,
        Self::IroncladMastery,
        Self::ButcherMastery,
        Self::PuppeteerMastery,
        Self::FlagellantMastery,
        Self::ExecutionerMastery,
        Self::HighwaymanMastery,
        Self::JuggernautMastery,
        Self::VesselMastery,
        Self::PenalLegionMastery,
        Self::FallenAcademyMastery,
        Self::IronBrotherhoodMastery,
        Self::BloodCultMastery,
        Self::GildedMercenariesMastery,
        Self::WatchmenMastery,
    ];

    pub const LEGACY: [Self; 22] = [
        Self::DirtyDozen,
        Self::HatTrickHero,
        Self::ComboGod,
        Self::Goalfest,
        Self::ComebackKid,
        Self::BrickWall,
        Self::Evolutionist,
        Self::HighRoller,
        Self::PaceMerchantsMastery,
        Self::SetPieceBruisersMastery,
        Self::HighRollersMastery,
        Self::TikiTakaMastery,
        Self::ChaosCultMastery,
        Self::WonderkidFactoryMastery,
        Self::TheFortressMastery,
        Self::SixthManSyndicateMastery,
        Self::EvolutionMaster,
        Self::EndlessAce,
        Self::HyperRunner,
        Self::HighStakesWinner,
        Self::FlawlessChampion,
        Self::SuddenDeathHero,
    ];

    pub fn is_legacy(self) -> bool {
        Self::LEGACY.contains(&self)
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::FirstBlood => "first_blood",
            Self::BossSlayer => "boss_slayer",
            Self::GiantKiller => "giant_killer",
            Self::CasinoChampion => "casino_champion",
            Self::BloodBond => "blood_bond",
            Self::SwornBrethren => "sworn_brethren",
            Self::DeathsDoor => "deaths_door",
            Self::VirtueComeback => "virtue_comeback",
            Self::DregPromotion => "dreg_promotion",
            Self::VesselBloom => "vessel_bloom",
            Self::IroncladMastery => "ironclad_mastery",
            Self::ButcherMastery => "butcher_mastery",
            Self::PuppeteerMastery => "puppeteer_mastery",
            Self::FlagellantMastery => "flagellant_mastery",
            Self::ExecutionerMastery => "executioner_mastery",
            Self::HighwaymanMastery => "highwayman_mastery",
            Self::JuggernautMastery => "juggernaut_mastery",
            Self::VesselMastery => "vessel_mastery",
            Self::PenalLegionMastery => "penal_legion_mastery",
            Self::FallenAcademyMastery => "fallen_academy_mastery",
            Self::IronBrotherhoodMastery => "iron_brotherhood_mastery",
            Self::BloodCultMastery => "blood_cult_mastery",
            Self::GildedMercenariesMastery => "gilded_mercenaries_mastery",
            Self::WatchmenMastery => "watchmen_mastery",
            Self::DirtyDozen => "dirty_dozen",
            Self::HatTrickHero => "hat_trick_hero",
            Self::ComboGod => "combo_god",
            Self::Goalfest => "goalfest",
            Self::ComebackKid => "comeback_kid",
            Self::BrickWall => "brick_wall",
            Self::Evolutionist => "evolutionist",
            Self::HighRoller => "high_roller",
            Self::PaceMerchantsMastery => "pace_merchants_mastery",
            Self::SetPieceBruisersMastery => "set_piece_bruisers_mastery",
            Self::HighRollersMastery => "high_rollers_mastery",
            Self::TikiTakaMastery => "tiki_taka_mastery",
            Self::ChaosCultMastery => "chaos_cult_mastery",
            Self::WonderkidFactoryMastery => "wonderkid_factory_mastery",
            Self::TheFortressMastery => "the_fortress_mastery",
            Self::SixthManSyndicateMastery => "sixth_man_syndicate_mastery",
            Self::EvolutionMaster => "evolution_master",
            Self::EndlessAce => "endless_ace",
            Self::HyperRunner => "hyper_runner",
            Self::HighStakesWinner => "high_stakes_winner",
            Self::FlawlessChampion => "flawless_champion",
            Self::SuddenDeathHero => "sudden_death_hero",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .chain(Self::LEGACY)
            .find(|challenge| challenge.code() == code)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ChallengeDef {
    pub id: ChallengeId,
    pub name: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
    pub reward_label: &'static str,
    pub group: ChallengeGroup,
    pub unlock_archetype: Option<StarterArchetype>,
    pub unlock_run_modifier: Option<RunModifier>,
    pub starting_crowns_bonus: u32,
}

const CHALLENGE_DEFS: [ChallengeDef; 24] = [
    ChallengeDef {
        id: ChallengeId::FirstBlood,
        name: "First Blood",
        icon: "🩸",
        description: "Win your first Chaos Mode match.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::BossSlayer,
        name: "Boss Slayer",
        icon: "🛡️",
        description: "Defeat the Match 5 Boss.",
        reward_label: "Unlocks Blood Cult + HYPER MODE",
        group: ChallengeGroup::Core,
        unlock_archetype: Some(StarterArchetype::BloodCult),
        unlock_run_modifier: Some(RunModifier::HyperMode),
        starting_crowns_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::GiantKiller,
        name: "Giant Killer",
        icon: "🗡️",
        description: "Defeat the Match 10 Boss.",
        reward_label: "Permanent +50 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::CasinoChampion,
        name: "Abyss Champion",
        icon: "👑",
        description: "Defeat the Match 15 Boss.",
        reward_label: "Unlocks Watchmen + HIGH STAKES",
        group: ChallengeGroup::Core,
        unlock_archetype: Some(StarterArchetype::Watchmen),
        unlock_run_modifier: Some(RunModifier::HighStakes),
        starting_crowns_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::BloodBond,
        name: "Blood Bond",
        icon: "🔗",
        description: "Activate a named positional Blood Bond in a match.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::SwornBrethren,
        name: "Sworn Brethren",
        icon: "🤝",
        description: "Activate Sworn Brethren (3+ adjacent countrymen).",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::DeathsDoor,
        name: "Death's Door",
        icon: "💀",
        description: "Survive a match with a Wounded player still alive.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::VirtueComeback,
        name: "Virtuous Comeback",
        icon: "✦",
        description: "Win a match in which a player triggered a Virtue.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::DregPromotion,
        name: "Dreg Ascendant",
        icon: "⛓️",
        description: "Awaken a Class on a surviving Dreg at the Blood Altar.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::VesselBloom,
        name: "Vessel Blooms",
        icon: "🩸",
        description: "Let a Vessel survive a match on the pitch and grow.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::Core,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::IroncladMastery,
        name: "Ironclad Mastery",
        icon: "🛡️",
        description: "Trigger Ironclad saves 3 times in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::ButcherMastery,
        name: "Butcher Mastery",
        icon: "🪓",
        description: "Trigger Butcher tackles 3 times in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::PuppeteerMastery,
        name: "Puppeteer Mastery",
        icon: "🪆",
        description: "Trigger Puppeteer key passes 3 times in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::FlagellantMastery,
        name: "Flagellant Mastery",
        icon: "⛓️",
        description: "Trigger Flagellant dominance 3 times in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::ExecutionerMastery,
        name: "Executioner Mastery",
        icon: "⚔️",
        description: "Trigger Executioner finishes 3 times in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::HighwaymanMastery,
        name: "Highwayman Mastery",
        icon: "🐎",
        description: "Trigger Highwayman counters 3 times in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::JuggernautMastery,
        name: "Juggernaut Mastery",
        icon: "🦏",
        description: "Trigger Juggernaut aerial dominance 3 times in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::VesselMastery,
        name: "Vessel Mastery",
        icon: "🌱",
        description: "Trigger a Vessel's growth in a single run.",
        reward_label: "Permanent +25 starting Crowns",
        group: ChallengeGroup::ClassMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 25,
    },
    ChallengeDef {
        id: ChallengeId::PenalLegionMastery,
        name: "Legion Legend",
        icon: "⛓️",
        description: "Clear Match 15 with the Penal Legion.",
        reward_label: "Permanent +50 starting Crowns",
        group: ChallengeGroup::GuildMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::FallenAcademyMastery,
        name: "Academy Ascendant",
        icon: "🎓",
        description: "Clear Match 15 with the Fallen Academy.",
        reward_label: "Permanent +50 starting Crowns",
        group: ChallengeGroup::GuildMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::IronBrotherhoodMastery,
        name: "Brotherhood Eternal",
        icon: "⚔️",
        description: "Clear Match 15 with the Iron Brotherhood.",
        reward_label: "Permanent +50 starting Crowns",
        group: ChallengeGroup::GuildMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::BloodCultMastery,
        name: "Cult Ascension",
        icon: "🩸",
        description: "Clear Match 15 with the Blood Cult.",
        reward_label: "Permanent +50 starting Crowns",
        group: ChallengeGroup::GuildMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::GildedMercenariesMastery,
        name: "Gilded Legend",
        icon: "💰",
        description: "Clear Match 15 with the Gilded Mercenaries.",
        reward_label: "Permanent +50 starting Crowns",
        group: ChallengeGroup::GuildMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::WatchmenMastery,
        name: "Vigil Eternal",
        icon: "🛡️",
        description: "Clear Match 15 with the Watchmen.",
        reward_label: "Permanent +50 starting Crowns",
        group: ChallengeGroup::GuildMastery,
        unlock_archetype: None,
        unlock_run_modifier: None,
        starting_crowns_bonus: 50,
    },
];

const LEGACY_FALLBACK: ChallengeDef = ChallengeDef {
    id: ChallengeId::FirstBlood,
    name: "Legacy Deed",
    icon: "🕯️",
    description: "A deed completed before the Chaos redesign.",
    reward_label: "Preserved in your Hall of Fame",
    group: ChallengeGroup::Core,
    unlock_archetype: None,
    unlock_run_modifier: None,
    starting_crowns_bonus: 0,
};

pub fn all_challenges() -> &'static [ChallengeDef] {
    &CHALLENGE_DEFS
}

pub fn challenge_def(id: ChallengeId) -> &'static ChallengeDef {
    CHALLENGE_DEFS
        .iter()
        .find(|def| def.id == id)
        .unwrap_or(&LEGACY_FALLBACK)
}

fn ratio(value: u32, target: u32) -> f32 {
    if target == 0 {
        0.0
    } else {
        (value as f32 / target as f32).clamp(0.0, 1.0)
    }
}

fn class_mastery_class(id: ChallengeId) -> Option<(PlayerClass, u32)> {
    match id {
        ChallengeId::IroncladMastery => Some((PlayerClass::Ironclad, 3)),
        ChallengeId::ButcherMastery => Some((PlayerClass::Butcher, 3)),
        ChallengeId::PuppeteerMastery => Some((PlayerClass::Puppeteer, 3)),
        ChallengeId::FlagellantMastery => Some((PlayerClass::Flagellant, 3)),
        ChallengeId::ExecutionerMastery => Some((PlayerClass::Executioner, 3)),
        ChallengeId::HighwaymanMastery => Some((PlayerClass::Highwayman, 3)),
        ChallengeId::JuggernautMastery => Some((PlayerClass::Juggernaut, 3)),
        ChallengeId::VesselMastery => Some((PlayerClass::Vessel, 1)),
        _ => None,
    }
}

fn guild_mastery_archetype(id: ChallengeId) -> Option<StarterArchetype> {
    match id {
        ChallengeId::PenalLegionMastery => Some(StarterArchetype::PenalLegion),
        ChallengeId::FallenAcademyMastery => Some(StarterArchetype::FallenAcademy),
        ChallengeId::IronBrotherhoodMastery => Some(StarterArchetype::IronBrotherhood),
        ChallengeId::BloodCultMastery => Some(StarterArchetype::BloodCult),
        ChallengeId::GildedMercenariesMastery => Some(StarterArchetype::GildedMercenaries),
        ChallengeId::WatchmenMastery => Some(StarterArchetype::Watchmen),
        _ => None,
    }
}

pub fn challenge_completed(id: ChallengeId, meta: &CasinoMeta, run: Option<&CasinoRun>) -> bool {
    let stats = &meta.lifetime_stats;
    if let Some((class, target)) = class_mastery_class(id) {
        let count = run
            .map(|run| run.class_proc_totals.get(&class).copied().unwrap_or(0))
            .unwrap_or(0);
        return count >= target;
    }
    if let Some(guild) = guild_mastery_archetype(id) {
        return stats.cleared_archetypes_15.contains(&guild.canonical());
    }
    match id {
        ChallengeId::FirstBlood => stats.match_wins >= 1,
        ChallengeId::BossSlayer => stats.bosses_beaten.contains(&5),
        ChallengeId::GiantKiller => stats.bosses_beaten.contains(&10),
        ChallengeId::CasinoChampion => stats.bosses_beaten.contains(&15),
        ChallengeId::BloodBond => stats.blood_bonds_triggered >= 1,
        ChallengeId::SwornBrethren => stats.sworn_brethren_triggered >= 1,
        ChallengeId::DeathsDoor => stats.deaths_door_survived >= 1,
        ChallengeId::VirtueComeback => stats.virtue_wins >= 1,
        ChallengeId::DregPromotion => stats.total_dregs_promoted >= 1,
        ChallengeId::VesselBloom => stats.vessels_grown >= 1,
        _ => false,
    }
}

pub fn challenge_progress(id: ChallengeId, meta: &CasinoMeta, run: Option<&CasinoRun>) -> f32 {
    if meta.completed_challenges.contains(&id) {
        return 1.0;
    }
    if let Some((class, target)) = class_mastery_class(id) {
        let count = run
            .map(|run| run.class_proc_totals.get(&class).copied().unwrap_or(0))
            .unwrap_or(0);
        return ratio(count, target);
    }
    if let Some(guild) = guild_mastery_archetype(id) {
        return if meta
            .lifetime_stats
            .cleared_archetypes_15
            .contains(&guild.canonical())
        {
            1.0
        } else {
            0.0
        };
    }
    let stats = &meta.lifetime_stats;
    match id {
        ChallengeId::FirstBlood => ratio(stats.match_wins, 1),
        ChallengeId::BossSlayer => f32::from(stats.bosses_beaten.contains(&5)),
        ChallengeId::GiantKiller => f32::from(stats.bosses_beaten.contains(&10)),
        ChallengeId::CasinoChampion => f32::from(stats.bosses_beaten.contains(&15)),
        ChallengeId::BloodBond => ratio(stats.blood_bonds_triggered, 1),
        ChallengeId::SwornBrethren => ratio(stats.sworn_brethren_triggered, 1),
        ChallengeId::DeathsDoor => ratio(stats.deaths_door_survived, 1),
        ChallengeId::VirtueComeback => ratio(stats.virtue_wins, 1),
        ChallengeId::DregPromotion => ratio(stats.total_dregs_promoted, 1),
        ChallengeId::VesselBloom => ratio(stats.vessels_grown, 1),
        _ => 0.0,
    }
}

pub fn evaluate_challenges(meta: &mut CasinoMeta, run: Option<&CasinoRun>) -> Vec<ChallengeId> {
    let mut newly = Vec::new();
    for id in ChallengeId::ALL {
        if meta.completed_challenges.contains(&id) {
            continue;
        }
        if challenge_completed(id, meta, run) {
            meta.completed_challenges.insert(id);
            newly.push(id);
        }
    }
    // Unlock guilds/modifiers from completed challenges.
    for challenge in CHALLENGE_DEFS {
        if meta.completed_challenges.contains(&challenge.id) {
            if let Some(guild) = challenge.unlock_archetype {
                meta.unlocked_archetypes.insert(guild);
            }
        }
    }
    if let Some(run) = run {
        if run.dregs_promoted > 0
            && !meta
                .completed_challenges
                .contains(&ChallengeId::DregPromotion)
        {
            meta.completed_challenges.insert(ChallengeId::DregPromotion);
            meta.lifetime_stats.total_dregs_promoted += run.dregs_promoted;
            newly.push(ChallengeId::DregPromotion);
        }
    }
    // Ensure lifetime promotion/trinket discovery totals stay in sync.
    meta.lifetime_stats.total_trinkets_found = meta
        .lifetime_stats
        .total_trinkets_found
        .max(meta.discovered_trinkets.len() as u32);
    newly.sort();
    newly.dedup();
    newly
}

pub fn free_shop_reroll_count(_completed: &BTreeSet<ChallengeId>) -> u8 {
    0
}
