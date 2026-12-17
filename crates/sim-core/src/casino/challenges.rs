//! Persistent Casino Mode challenges.
//!
//! Each challenge is evaluated after every match and at run end. Completion is
//! stored permanently in `casino_meta`; rewards unlock perks, archetypes, or a
//! permanent extra free shop reroll.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::archetypes::StarterArchetype;
use super::perks::PerkId;
use super::run::{CasinoMeta, CasinoRun};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeId {
    FirstBlood,
    HatTrickHero,
    ComboGod,
    DirtyDozen,
    Goalfest,
    ComebackKid,
    BrickWall,
    Evolutionist,
    BossSlayer,
    GiantKiller,
    HighRoller,
    CasinoChampion,
}

impl ChallengeId {
    pub const ALL: [Self; 12] = [
        Self::FirstBlood,
        Self::HatTrickHero,
        Self::ComboGod,
        Self::DirtyDozen,
        Self::Goalfest,
        Self::ComebackKid,
        Self::BrickWall,
        Self::Evolutionist,
        Self::BossSlayer,
        Self::GiantKiller,
        Self::HighRoller,
        Self::CasinoChampion,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::FirstBlood => "first_blood",
            Self::HatTrickHero => "hat_trick_hero",
            Self::ComboGod => "combo_god",
            Self::DirtyDozen => "dirty_dozen",
            Self::Goalfest => "goalfest",
            Self::ComebackKid => "comeback_kid",
            Self::BrickWall => "brick_wall",
            Self::Evolutionist => "evolutionist",
            Self::BossSlayer => "boss_slayer",
            Self::GiantKiller => "giant_killer",
            Self::HighRoller => "high_roller",
            Self::CasinoChampion => "casino_champion",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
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
    pub unlock_perk: Option<PerkId>,
    pub unlock_archetype: Option<StarterArchetype>,
    pub unlock_free_reroll: bool,
}

const CHALLENGE_DEFS: [ChallengeDef; 12] = [
    ChallengeDef {
        id: ChallengeId::FirstBlood,
        name: "First Blood",
        icon: "🩸",
        description: "Win 1 Casino match.",
        reward_label: "Unlocks Vampire Fang",
        unlock_perk: Some(PerkId::VampireFang),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::HatTrickHero,
        name: "Hat-Trick Hero",
        icon: "🎩",
        description: "One player scores 3+ goals in a match.",
        reward_label: "Unlocks Loaded Dice",
        unlock_perk: Some(PerkId::LoadedDice),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::ComboGod,
        name: "Combo God",
        icon: "🔥",
        description: "Reach x16 Combo in a match.",
        reward_label: "Unlocks Combo Shield",
        unlock_perk: Some(PerkId::ComboShield),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::DirtyDozen,
        name: "Dirty Dozen",
        icon: "🟨",
        description: "Win a match with 4+ yellow cards.",
        reward_label: "Unlocks Card Shark",
        unlock_perk: Some(PerkId::CardShark),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::Goalfest,
        name: "Goalfest",
        icon: "🥳",
        description: "Score 7+ goals in a single match.",
        reward_label: "Unlocks Glass Cannon",
        unlock_perk: Some(PerkId::GlassCannon),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::ComebackKid,
        name: "Comeback Kid",
        icon: "🐺",
        description: "Win after trailing by 2+ goals.",
        reward_label: "Unlocks Underdog Grit",
        unlock_perk: Some(PerkId::UnderdogGrit),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::BrickWall,
        name: "Brick Wall",
        icon: "🧱",
        description: "Keep 3 clean sheets in a single run.",
        reward_label: "Unlocks Clean Sheet Vault",
        unlock_perk: Some(PerkId::CleanSheetVault),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::Evolutionist,
        name: "Evolutionist",
        icon: "🧬",
        description: "Forge your first Evolved Perk.",
        reward_label: "+1 free Shop Reroll per shop",
        unlock_perk: None,
        unlock_archetype: None,
        unlock_free_reroll: true,
    },
    ChallengeDef {
        id: ChallengeId::BossSlayer,
        name: "Boss Slayer",
        icon: "🛡️",
        description: "Defeat the Match 5 Boss.",
        reward_label: "Unlocks Chaos Cult archetype",
        unlock_perk: None,
        unlock_archetype: Some(StarterArchetype::ChaosCult),
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::GiantKiller,
        name: "Giant Killer",
        icon: "🗡️",
        description: "Defeat the Match 10 Boss.",
        reward_label: "Unlocks Chaos Referee",
        unlock_perk: Some(PerkId::ChaosReferee),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::HighRoller,
        name: "High Roller",
        icon: "💎",
        description: "Hold 3,000+ Chips at once.",
        reward_label: "Unlocks High Roller",
        unlock_perk: Some(PerkId::HighRoller),
        unlock_archetype: None,
        unlock_free_reroll: false,
    },
    ChallengeDef {
        id: ChallengeId::CasinoChampion,
        name: "Casino Champion",
        icon: "👑",
        description: "Beat the Match 15 Boss.",
        reward_label: "Unlocks Wonderkid Factory + Hall of Fame Crown",
        unlock_perk: None,
        unlock_archetype: Some(StarterArchetype::WonderkidFactory),
        unlock_free_reroll: false,
    },
];

pub fn all_challenges() -> &'static [ChallengeDef] {
    &CHALLENGE_DEFS
}

pub fn challenge_def(id: ChallengeId) -> &'static ChallengeDef {
    CHALLENGE_DEFS
        .iter()
        .find(|def| def.id == id)
        .expect("every ChallengeId has a definition")
}

/// Progress fraction (0.0..=1.0) for the challenge card progress bar.
pub fn challenge_progress(id: ChallengeId, meta: &CasinoMeta, run: Option<&CasinoRun>) -> f32 {
    if meta.completed_challenges.contains(&id) {
        return 1.0;
    }
    let stats = &meta.lifetime_stats;
    let ratio = |value: u32, target: u32| -> f32 {
        if target == 0 {
            0.0
        } else {
            (value as f32 / target as f32).clamp(0.0, 1.0)
        }
    };
    match id {
        ChallengeId::FirstBlood => ratio(stats.match_wins, 1),
        ChallengeId::HatTrickHero => ratio(stats.max_goals_by_player, 3),
        ChallengeId::ComboGod => ratio(stats.best_peak_combo, 16),
        ChallengeId::DirtyDozen => ratio(stats.max_yellow_cards_in_win, 4),
        ChallengeId::Goalfest => ratio(stats.max_user_goals_in_match, 7),
        ChallengeId::ComebackKid => ratio(stats.wins_after_trailing_two, 1),
        ChallengeId::BrickWall => {
            let current = run.map_or(0, |run| run.clean_sheets_run);
            ratio(stats.best_clean_sheets_in_run.max(current), 3)
        }
        ChallengeId::Evolutionist => ratio(stats.evolutions_forged, 1),
        ChallengeId::BossSlayer => {
            if stats.bosses_beaten.contains(&5) {
                1.0
            } else {
                0.0
            }
        }
        ChallengeId::GiantKiller => {
            if stats.bosses_beaten.contains(&10) {
                1.0
            } else {
                0.0
            }
        }
        ChallengeId::HighRoller => {
            let current = run.map_or(0, |run| run.max_chips_held);
            ratio(stats.best_chips_held.max(current), 3_000)
        }
        ChallengeId::CasinoChampion => {
            if stats.bosses_beaten.contains(&15) {
                1.0
            } else {
                0.0
            }
        }
    }
}

/// Evaluate every challenge against lifetime stats and the active run.
/// Returns newly completed challenges in Codex order.
pub fn evaluate_challenges(meta: &mut CasinoMeta, run: Option<&CasinoRun>) -> Vec<ChallengeId> {
    let stats = &meta.lifetime_stats;
    let brick_wall = stats
        .best_clean_sheets_in_run
        .max(run.map_or(0, |r| r.clean_sheets_run))
        >= 3;
    let high_roller = stats
        .best_chips_held
        .max(run.map_or(0, |r| r.max_chips_held))
        >= 3_000;
    let mut completed = Vec::new();
    let checks: [(ChallengeId, bool); 12] = [
        (ChallengeId::FirstBlood, stats.match_wins >= 1),
        (ChallengeId::HatTrickHero, stats.max_goals_by_player >= 3),
        (ChallengeId::ComboGod, stats.best_peak_combo >= 16),
        (ChallengeId::DirtyDozen, stats.max_yellow_cards_in_win >= 4),
        (ChallengeId::Goalfest, stats.max_user_goals_in_match >= 7),
        (ChallengeId::ComebackKid, stats.wins_after_trailing_two >= 1),
        (ChallengeId::BrickWall, brick_wall),
        (ChallengeId::Evolutionist, stats.evolutions_forged >= 1),
        (ChallengeId::BossSlayer, stats.bosses_beaten.contains(&5)),
        (ChallengeId::GiantKiller, stats.bosses_beaten.contains(&10)),
        (ChallengeId::HighRoller, high_roller),
        (
            ChallengeId::CasinoChampion,
            stats.bosses_beaten.contains(&15),
        ),
    ];
    for (challenge, passed) in checks {
        if passed && !meta.completed_challenges.contains(&challenge) {
            meta.completed_challenges.insert(challenge);
            let def = challenge_def(challenge);
            if let Some(archetype) = def.unlock_archetype {
                meta.unlocked_archetypes.insert(archetype);
            }
            completed.push(challenge);
        }
    }
    completed
}

/// Evolutionist's permanent reward: one free shop reroll every shop.
pub fn has_free_shop_reroll(completed: &BTreeSet<ChallengeId>) -> bool {
    completed.contains(&ChallengeId::Evolutionist)
}
