//! Persistent Casino Mode challenges.
//!
//! Each challenge is evaluated after every match and at run end. Completion is
//! stored permanently in `casino_meta`; rewards unlock perks, archetypes,
//! permanent starting Chips, or extra free shop rerolls.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::archetypes::StarterArchetype;
use super::modifiers::RunModifier;
use super::perks::PerkId;
use super::run::{CasinoMeta, CasinoRun};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeGroup {
    Core,
    TeamMastery,
    HighStakes,
}

impl ChallengeGroup {
    pub const ALL: [Self; 3] = [Self::Core, Self::TeamMastery, Self::HighStakes];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Core => "core",
            Self::TeamMastery => "team_mastery",
            Self::HighStakes => "high_stakes",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Core => "Core",
            Self::TeamMastery => "Team Mastery",
            Self::HighStakes => "High-Stakes",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChallengeId {
    // Legacy IDs kept so old saves deserialize and retain their completions.
    FirstBlood,
    DirtyDozen,
    // Active 24 (10 Core)
    HatTrickHero,
    ComboGod,
    Goalfest,
    ComebackKid,
    BrickWall,
    Evolutionist,
    BossSlayer,
    GiantKiller,
    HighRoller,
    CasinoChampion,
    // Team Mastery (8)
    PaceMerchantsMastery,
    SetPieceBruisersMastery,
    HighRollersMastery,
    TikiTakaMastery,
    ChaosCultMastery,
    WonderkidFactoryMastery,
    TheFortressMastery,
    SixthManSyndicateMastery,
    // High-Stakes / Mastery (6)
    EvolutionMaster,
    EndlessAce,
    HyperRunner,
    HighStakesWinner,
    FlawlessChampion,
    SuddenDeathHero,
}

impl ChallengeId {
    pub const ALL: [Self; 24] = [
        Self::HatTrickHero,
        Self::ComboGod,
        Self::Goalfest,
        Self::ComebackKid,
        Self::BrickWall,
        Self::Evolutionist,
        Self::BossSlayer,
        Self::GiantKiller,
        Self::HighRoller,
        Self::CasinoChampion,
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

    pub const LEGACY: [Self; 2] = [Self::FirstBlood, Self::DirtyDozen];

    pub fn code(self) -> &'static str {
        match self {
            Self::FirstBlood => "first_blood",
            Self::DirtyDozen => "dirty_dozen",
            Self::HatTrickHero => "hat_trick_hero",
            Self::ComboGod => "combo_god",
            Self::Goalfest => "goalfest",
            Self::ComebackKid => "comeback_kid",
            Self::BrickWall => "brick_wall",
            Self::Evolutionist => "evolutionist",
            Self::BossSlayer => "boss_slayer",
            Self::GiantKiller => "giant_killer",
            Self::HighRoller => "high_roller",
            Self::CasinoChampion => "casino_champion",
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

    pub fn is_legacy(self) -> bool {
        Self::LEGACY.contains(&self)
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
    pub unlock_perk: Option<PerkId>,
    pub unlock_archetype: Option<StarterArchetype>,
    pub unlock_run_modifier: Option<RunModifier>,
    pub unlock_free_reroll: bool,
    pub starting_chips_bonus: u32,
}

const CHALLENGE_DEFS: [ChallengeDef; 24] = [
    ChallengeDef {
        id: ChallengeId::HatTrickHero,
        name: "Hat-Trick Hero",
        icon: "🎩",
        description: "One player scores 3+ goals in a match.",
        reward_label: "Unlocks Loaded Dice",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::LoadedDice),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::ComboGod,
        name: "Combo God",
        icon: "🔥",
        description: "Reach x32 Combo in a match.",
        reward_label: "Unlocks Combo Shield",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::ComboShield),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::Goalfest,
        name: "Goalfest",
        icon: "🥳",
        description: "Score 8+ goals in a single match.",
        reward_label: "Unlocks Glass Cannon",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::GlassCannon),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::ComebackKid,
        name: "Comeback Kid",
        icon: "🐺",
        description: "Win after trailing by 2+ goals.",
        reward_label: "Unlocks Underdog Grit",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::UnderdogGrit),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::BrickWall,
        name: "Brick Wall",
        icon: "🧱",
        description: "Keep 3 clean sheets in a single run.",
        reward_label: "Unlocks Clean Sheet Vault",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::CleanSheetVault),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::Evolutionist,
        name: "Evolutionist",
        icon: "🧬",
        description: "Forge your first Evolved Perk.",
        reward_label: "+1 free Shop Reroll per shop",
        group: ChallengeGroup::Core,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: true,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::BossSlayer,
        name: "Boss Slayer",
        icon: "🛡️",
        description: "Defeat the Match 5 Boss.",
        reward_label: "Unlocks Chaos Cult archetype",
        group: ChallengeGroup::Core,
        unlock_perk: None,
        unlock_archetype: Some(StarterArchetype::ChaosCult),
        unlock_run_modifier: Some(RunModifier::HyperMode),
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::GiantKiller,
        name: "Giant Killer",
        icon: "🗡️",
        description: "Defeat the Match 10 Boss.",
        reward_label: "Unlocks Chaos Referee",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::ChaosReferee),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::HighRoller,
        name: "High Roller",
        icon: "💎",
        description: "Hold 5,000+ Chips at once.",
        reward_label: "Unlocks High Roller + Greed Mode",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::HighRoller),
        unlock_archetype: None,
        unlock_run_modifier: Some(RunModifier::GreedMode),
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::CasinoChampion,
        name: "Casino Champion",
        icon: "👑",
        description: "Beat the Match 15 Boss.",
        reward_label: "Unlocks Wonderkid Factory + High Stakes + Hall of Fame Crown",
        group: ChallengeGroup::Core,
        unlock_perk: None,
        unlock_archetype: Some(StarterArchetype::WonderkidFactory),
        unlock_run_modifier: Some(RunModifier::HighStakes),
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::PaceMerchantsMastery,
        name: "Pace Merchant Legend",
        icon: "⚡",
        description: "Clear Match 15 with Pace Merchants.",
        reward_label: "Unlocks Vampire Fang",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: Some(PerkId::VampireFang),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::SetPieceBruisersMastery,
        name: "Set-Piece Overlord",
        icon: "🏰",
        description: "Clear Match 15 with Set-Piece Bruisers.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::HighRollersMastery,
        name: "House Always Wins",
        icon: "🎩",
        description: "Clear Match 15 with High-Rollers.",
        reward_label: "+1 free Shop Reroll per shop",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: true,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::TikiTakaMastery,
        name: "Tiki-Taka Perfection",
        icon: "🔄",
        description: "Clear Match 15 with Tiki-Taka Architects.",
        reward_label: "Unlocks The Fortress archetype",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: None,
        unlock_archetype: Some(StarterArchetype::TheFortress),
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::ChaosCultMastery,
        name: "Cult of Chaos",
        icon: "🟣",
        description: "Clear Match 15 with Chaos Cult.",
        reward_label: "Unlocks Sixth-Man Syndicate + Card Shark",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: Some(PerkId::CardShark),
        unlock_archetype: Some(StarterArchetype::SixthManSyndicate),
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::WonderkidFactoryMastery,
        name: "Wonderkid Academy",
        icon: "🌱",
        description: "Clear Match 15 with Wonderkid Factory.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::TheFortressMastery,
        name: "Unbreakable Fortress",
        icon: "🛡️",
        description: "Clear Match 15 with The Fortress.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::SixthManSyndicateMastery,
        name: "Syndicate Takeover",
        icon: "🔁",
        description: "Clear Match 15 with Sixth-Man Syndicate.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::TeamMastery,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::EvolutionMaster,
        name: "Evolution Master",
        icon: "🧬",
        description: "Forge 3 Evolutions in a single run.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::HighStakes,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::EndlessAce,
        name: "Endless Ace",
        icon: "♾️",
        description: "Reach Endless #5.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::HighStakes,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::HyperRunner,
        name: "Hyper Runner",
        icon: "⚡",
        description: "Clear Match 15 in a run with HYPER MODE enabled.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::HighStakes,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::HighStakesWinner,
        name: "High Stakes Winner",
        icon: "💀",
        description: "Clear Match 15 in a run with HIGH STAKES enabled.",
        reward_label: "+1 free Shop Reroll per shop",
        group: ChallengeGroup::HighStakes,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: true,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::FlawlessChampion,
        name: "Flawless Champion",
        icon: "🏆",
        description: "Win the Match 15 Boss without losing a single Heart.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::HighStakes,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
    ChallengeDef {
        id: ChallengeId::SuddenDeathHero,
        name: "Sudden Death Hero",
        icon: "🥅",
        description: "Win a Penalty Shootout in Sudden Death.",
        reward_label: "Permanent +50 starting Chips",
        group: ChallengeGroup::HighStakes,
        unlock_perk: None,
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 50,
    },
];

const LEGACY_DEFS: [ChallengeDef; 2] = [
    ChallengeDef {
        id: ChallengeId::FirstBlood,
        name: "First Blood",
        icon: "🩸",
        description: "Win 1 Casino match.",
        reward_label: "Unlocks Vampire Fang",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::VampireFang),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
    ChallengeDef {
        id: ChallengeId::DirtyDozen,
        name: "Dirty Dozen",
        icon: "🟨",
        description: "Win a match with 4+ yellow cards.",
        reward_label: "Unlocks Card Shark",
        group: ChallengeGroup::Core,
        unlock_perk: Some(PerkId::CardShark),
        unlock_archetype: None,
        unlock_run_modifier: None,
        unlock_free_reroll: false,
        starting_chips_bonus: 0,
    },
];

pub fn all_challenges() -> &'static [ChallengeDef] {
    &CHALLENGE_DEFS
}

pub fn challenge_def(id: ChallengeId) -> &'static ChallengeDef {
    CHALLENGE_DEFS
        .iter()
        .chain(LEGACY_DEFS.iter())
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
        ChallengeId::DirtyDozen => ratio(stats.max_yellow_cards_in_win, 4),
        ChallengeId::HatTrickHero => ratio(stats.max_goals_by_player, 3),
        ChallengeId::ComboGod => ratio(stats.best_peak_combo, 32),
        ChallengeId::Goalfest => ratio(stats.max_user_goals_in_match, 8),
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
            ratio(stats.best_chips_held.max(current), 5_000)
        }
        ChallengeId::CasinoChampion => {
            if stats.bosses_beaten.contains(&15) {
                1.0
            } else {
                0.0
            }
        }
        ChallengeId::PaceMerchantsMastery => {
            mastery_progress(StarterArchetype::PaceMerchants, meta, run)
        }
        ChallengeId::SetPieceBruisersMastery => {
            mastery_progress(StarterArchetype::SetPieceBruisers, meta, run)
        }
        ChallengeId::HighRollersMastery => {
            mastery_progress(StarterArchetype::HighRollers, meta, run)
        }
        ChallengeId::TikiTakaMastery => {
            mastery_progress(StarterArchetype::TikiTakaArchitects, meta, run)
        }
        ChallengeId::ChaosCultMastery => mastery_progress(StarterArchetype::ChaosCult, meta, run),
        ChallengeId::WonderkidFactoryMastery => {
            mastery_progress(StarterArchetype::WonderkidFactory, meta, run)
        }
        ChallengeId::TheFortressMastery => {
            mastery_progress(StarterArchetype::TheFortress, meta, run)
        }
        ChallengeId::SixthManSyndicateMastery => {
            mastery_progress(StarterArchetype::SixthManSyndicate, meta, run)
        }
        ChallengeId::EvolutionMaster => {
            let current = run.map_or(0, |run| run.evolutions_forged);
            ratio(stats.max_evolutions_in_run.max(current), 3)
        }
        ChallengeId::EndlessAce => {
            let best = stats
                .best_endless_match
                .max(run.map_or(0, |run| run.endless_reached));
            let endless_wins = best.saturating_sub(15);
            ratio(endless_wins, 5)
        }
        ChallengeId::HyperRunner => {
            if stats.hyper_runs_cleared > 0
                || run.is_some_and(|run| {
                    run.cleared_15 && run.run_modifiers.contains(&RunModifier::HyperMode)
                })
            {
                1.0
            } else {
                let best = run.map_or(0, |run| run.match_number.min(15));
                ratio(best, 15) * 0.5
            }
        }
        ChallengeId::HighStakesWinner => {
            if stats.high_stakes_runs_cleared > 0
                || run.is_some_and(|run| {
                    run.cleared_15 && run.run_modifiers.contains(&RunModifier::HighStakes)
                })
            {
                1.0
            } else {
                let best = run.map_or(0, |run| run.match_number.min(15));
                ratio(best, 15) * 0.5
            }
        }
        ChallengeId::FlawlessChampion => {
            if stats.flawless_15_clears > 0
                || run.is_some_and(|run| run.cleared_15 && run.hearts_lost == 0)
            {
                1.0
            } else {
                let best = run.map_or(0, |run| run.match_number.min(15));
                ratio(best, 15) * 0.5
            }
        }
        ChallengeId::SuddenDeathHero => ratio(stats.sudden_death_shootout_wins, 1),
    }
}

fn mastery_progress(
    archetype: StarterArchetype,
    meta: &CasinoMeta,
    run: Option<&CasinoRun>,
) -> f32 {
    if meta
        .lifetime_stats
        .cleared_archetypes_15
        .contains(&archetype)
        || run.is_some_and(|run| run.cleared_15 && run.archetype == archetype)
    {
        return 1.0;
    }
    run.filter(|run| run.archetype == archetype)
        .map_or(0.0, |run| {
            (run.match_number.min(15) as f32 / 15.0).clamp(0.0, 1.0)
        })
}

/// Evaluate every active challenge against lifetime stats and the active run.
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
        >= 5_000;
    let evolution_master = stats
        .max_evolutions_in_run
        .max(run.map_or(0, |r| r.evolutions_forged))
        >= 3;
    let endless_best = stats
        .best_endless_match
        .max(run.map_or(0, |r| r.endless_reached));
    let endless_five = endless_best >= 20;
    let hyper_runner = stats.hyper_runs_cleared > 0
        || run.is_some_and(|r| r.cleared_15 && r.run_modifiers.contains(&RunModifier::HyperMode));
    let high_stakes_winner = stats.high_stakes_runs_cleared > 0
        || run.is_some_and(|r| r.cleared_15 && r.run_modifiers.contains(&RunModifier::HighStakes));
    let flawless =
        stats.flawless_15_clears > 0 || run.is_some_and(|r| r.cleared_15 && r.hearts_lost == 0);
    let sudden_death = stats.sudden_death_shootout_wins >= 1;

    let mut checks: Vec<(ChallengeId, bool)> = vec![
        (ChallengeId::HatTrickHero, stats.max_goals_by_player >= 3),
        (ChallengeId::ComboGod, stats.best_peak_combo >= 32),
        (ChallengeId::Goalfest, stats.max_user_goals_in_match >= 8),
        (ChallengeId::ComebackKid, stats.wins_after_trailing_two >= 1),
        (ChallengeId::BrickWall, brick_wall),
        (
            ChallengeId::Evolutionist,
            stats.evolutions_forged >= 1 || run.is_some_and(|r| r.evolutions_forged >= 1),
        ),
        (ChallengeId::BossSlayer, stats.bosses_beaten.contains(&5)),
        (ChallengeId::GiantKiller, stats.bosses_beaten.contains(&10)),
        (ChallengeId::HighRoller, high_roller),
        (
            ChallengeId::CasinoChampion,
            stats.bosses_beaten.contains(&15),
        ),
    ];
    for archetype in StarterArchetype::ALL {
        let challenge = mastery_challenge_for(archetype);
        let cleared = stats.cleared_archetypes_15.contains(&archetype)
            || run.is_some_and(|r| r.cleared_15 && r.archetype == archetype);
        checks.push((challenge, cleared));
    }
    checks.extend([
        (ChallengeId::EvolutionMaster, evolution_master),
        (ChallengeId::EndlessAce, endless_five),
        (ChallengeId::HyperRunner, hyper_runner),
        (ChallengeId::HighStakesWinner, high_stakes_winner),
        (ChallengeId::FlawlessChampion, flawless),
        (ChallengeId::SuddenDeathHero, sudden_death),
    ]);

    let mut completed = Vec::new();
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
    // Legacy completion bookkeeping: old save IDs keep their permanent
    // completion/reward status without inflating the active 24-challenge list.
    if stats.match_wins >= 1 {
        meta.completed_challenges.insert(ChallengeId::FirstBlood);
    }
    if stats.max_yellow_cards_in_win >= 4 {
        meta.completed_challenges.insert(ChallengeId::DirtyDozen);
    }
    completed
}

pub const fn mastery_challenge_for(archetype: StarterArchetype) -> ChallengeId {
    match archetype {
        StarterArchetype::PaceMerchants => ChallengeId::PaceMerchantsMastery,
        StarterArchetype::SetPieceBruisers => ChallengeId::SetPieceBruisersMastery,
        StarterArchetype::HighRollers => ChallengeId::HighRollersMastery,
        StarterArchetype::TikiTakaArchitects => ChallengeId::TikiTakaMastery,
        StarterArchetype::ChaosCult => ChallengeId::ChaosCultMastery,
        StarterArchetype::WonderkidFactory => ChallengeId::WonderkidFactoryMastery,
        StarterArchetype::TheFortress => ChallengeId::TheFortressMastery,
        StarterArchetype::SixthManSyndicate => ChallengeId::SixthManSyndicateMastery,
    }
}

/// Permanent free shop rerolls granted by completed challenges.
pub fn free_shop_reroll_count(completed: &BTreeSet<ChallengeId>) -> u8 {
    all_challenges()
        .iter()
        .filter(|def| def.unlock_free_reroll && completed.contains(&def.id))
        .count() as u8
}

/// Legacy helper retained for older callers/tests.
pub fn has_free_shop_reroll(completed: &BTreeSet<ChallengeId>) -> bool {
    free_shop_reroll_count(completed) > 0
}
