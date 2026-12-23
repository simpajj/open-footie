//! Chaos Mode IPC DTOs.
//!
//! `sim-core::casino` owns the simulation and persistence payloads. This module
//! flattens them into camelCase views the React UI can consume directly.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

use sim_core::attributes::Attributes;
use sim_core::casino::{
    all_challenges, archetype_def, callout_kind_code, challenge_def, challenge_progress,
    trinket_effects, CasinoMatchCallout, CasinoMatchSetup, CasinoMatchSummary, CasinoMeta,
    CasinoPlayer, CasinoRun, FallenPlayerRecord, PayoutBreakdown, PlayerClass, QuirkId,
    RunModifier, RunPhase, StarterArchetype, SurgeonTreatment, TavernRecruit, TrinketId,
    TrinketOffer,
};
use sim_core::{PenaltyKickOutcome, PenaltyShootoutDetail, TeamSide};

use crate::live_dto::{tactics_view, LiveTacticsView};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoAttributesView {
    pub finishing: u8,
    pub passing: u8,
    pub dribbling: u8,
    pub tackling: u8,
    pub marking: u8,
    pub crossing: u8,
    pub goalkeeping: u8,
    pub decisions: u8,
    pub vision: u8,
    pub composure: u8,
    pub work_rate: u8,
    pub leadership: u8,
    pub pace: u8,
    pub stamina: u8,
    pub strength: u8,
}

impl From<Attributes> for CasinoAttributesView {
    fn from(attrs: Attributes) -> Self {
        Self {
            finishing: attrs.finishing,
            passing: attrs.passing,
            dribbling: attrs.dribbling,
            tackling: attrs.tackling,
            marking: attrs.marking,
            crossing: attrs.crossing,
            goalkeeping: attrs.goalkeeping,
            decisions: attrs.decisions,
            vision: attrs.vision,
            composure: attrs.composure,
            work_rate: attrs.work_rate,
            leadership: attrs.leadership,
            pace: attrs.pace,
            stamina: attrs.stamina,
            strength: attrs.strength,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoClassView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub group: String,
    pub description: String,
}

pub fn class_view(class: PlayerClass) -> CasinoClassView {
    CasinoClassView {
        id: class.code().to_string(),
        name: class.name().to_string(),
        icon: class.icon().to_string(),
        group: class.group_code().to_string(),
        description: class.description().to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoQuirkView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub positive: bool,
}

pub fn quirk_view(quirk: QuirkId) -> CasinoQuirkView {
    CasinoQuirkView {
        id: quirk.code().to_string(),
        name: quirk.name().to_string(),
        icon: quirk.icon().to_string(),
        description: quirk.description().to_string(),
        positive: quirk.is_positive(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoTrinketView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub rarity: String,
    pub rarity_label: String,
    pub description: String,
    pub crown_bonus_pct: f32,
    pub virtue_bonus: f32,
    pub stress_gain_mult: f32,
}

pub fn trinket_view(trinket: TrinketId) -> CasinoTrinketView {
    let effects = trinket_effects(trinket);
    CasinoTrinketView {
        id: trinket.code().to_string(),
        name: trinket.name().to_string(),
        icon: trinket.icon().to_string(),
        rarity: trinket.rarity().code().to_string(),
        rarity_label: trinket.rarity().label().to_string(),
        description: trinket.description().to_string(),
        crown_bonus_pct: effects.crown_bonus_pct,
        virtue_bonus: effects.virtue_bonus,
        stress_gain_mult: effects.stress_gain_mult,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoTrinketOfferView {
    pub trinket: CasinoTrinketView,
    pub cost: u32,
    pub affordable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPlayerView {
    pub id: u32,
    pub name: String,
    pub age: u8,
    pub nation: String,
    pub position: String,
    pub position_label: String,
    pub position_group: String,
    pub secondary_positions: Vec<String>,
    pub overall: u8,
    pub stamina: f32,
    pub max_stamina: f32,
    pub is_starter: bool,
    pub is_u21: bool,
    pub is_dreg: bool,
    pub class: Option<CasinoClassView>,
    pub quirks: Vec<CasinoQuirkView>,
    pub trinket: Option<CasinoTrinketView>,
    pub veteran_stars: u8,
    pub stress: u8,
    pub resolve_state: Option<String>,
    pub resolve_label: Option<String>,
    pub wound: String,
    pub wound_label: String,
    pub scars: u8,
    pub matches_survived: u16,
    pub attributes: CasinoAttributesView,
}

pub fn player_view(player: &CasinoPlayer, starters: &[u32]) -> CasinoPlayerView {
    let position = player.position;
    let resolve_state = player.meta.resolve_state;
    CasinoPlayerView {
        id: player.id,
        name: player.name.clone(),
        age: player.age,
        nation: player.nation.clone(),
        position: position.code().to_string(),
        position_label: position.label().to_string(),
        position_group: match position.group() {
            sim_core::PositionGroup::Goalkeeper => "GK",
            sim_core::PositionGroup::Defence => "DEF",
            sim_core::PositionGroup::Midfield => "MID",
            sim_core::PositionGroup::Attack => "ATT",
        }
        .to_string(),
        secondary_positions: player
            .secondary_positions
            .iter()
            .map(|pos| pos.code().to_string())
            .collect(),
        overall: player.overall(),
        stamina: (player.stamina * 10.0).round() / 10.0,
        max_stamina: player.max_stamina,
        is_starter: starters.contains(&player.id),
        is_u21: player.is_u21(),
        is_dreg: player.meta.is_dreg,
        class: player.meta.class.map(class_view),
        quirks: player.meta.quirks.iter().copied().map(quirk_view).collect(),
        trinket: player.meta.trinket.map(trinket_view),
        veteran_stars: player.meta.veteran_stars,
        stress: player.meta.stress,
        resolve_state: resolve_state.map(|state| match state {
            sim_core::casino::ResolveState::Virtuous(_) => "virtuous".to_string(),
            sim_core::casino::ResolveState::Afflicted(_) => "afflicted".to_string(),
        }),
        resolve_label: resolve_state.map(|state| state.label()),
        wound: player.meta.wound.code().to_string(),
        wound_label: player.meta.wound.label().to_string(),
        scars: player.meta.scars,
        matches_survived: player.meta.matches_survived,
        attributes: player.attributes.into(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoRecruitView {
    pub player: CasinoPlayerView,
    pub fee: u32,
    pub affordable: bool,
    pub locked: bool,
}

fn recruit_view(recruit: &TavernRecruit, chips: u32, starters: &[u32]) -> CasinoRecruitView {
    CasinoRecruitView {
        player: player_view(&recruit.player, starters),
        fee: recruit.fee,
        affordable: chips >= recruit.fee,
        locked: recruit.locked,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoBloodBondView {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub player_ids: Vec<u32>,
    pub player_names: Vec<String>,
    pub slot_indices: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoBountyView {
    pub id: String,
    pub name: String,
    pub description: String,
    pub reward_crowns: u32,
    pub reward_trinket: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoFallenView {
    pub player_id: u32,
    pub name: String,
    pub position: String,
    pub position_label: String,
    pub class_name: Option<String>,
    pub class_icon: Option<String>,
    pub trinket_name: Option<String>,
    pub veteran_stars: u8,
    pub match_number: u32,
    pub cause: String,
}

fn fallen_view(record: &FallenPlayerRecord) -> CasinoFallenView {
    CasinoFallenView {
        player_id: record.player_id,
        name: record.name.clone(),
        position: record.position.code().to_string(),
        position_label: record.position.label().to_string(),
        class_name: record.class.map(|class| class.name().to_string()),
        class_icon: record.class.map(|class| class.icon().to_string()),
        trinket_name: record.trinket.map(|trinket| trinket.name().to_string()),
        veteran_stars: record.veteran_stars,
        match_number: record.match_number,
        cause: record.cause.clone(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoCompendiumClassView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub group: String,
    pub description: String,
    pub discovered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoCompendiumTrinketView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub rarity: String,
    pub rarity_label: String,
    pub description: String,
    pub discovered: bool,
    pub owned_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoCompendiumQuirkView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub positive: bool,
    pub discovered: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoCompendiumView {
    pub classes: Vec<CasinoCompendiumClassView>,
    pub trinkets: Vec<CasinoCompendiumTrinketView>,
    pub quirks: Vec<CasinoCompendiumQuirkView>,
    pub discovered_classes: u32,
    pub classes_total: u32,
    pub discovered_trinkets: u32,
    pub trinkets_total: u32,
    pub discovered_quirks: u32,
    pub quirks_total: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoArchetypeView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub tagline: String,
    pub description: String,
    pub passive_name: String,
    pub passive_description: String,
    pub starting_chips: u32,
    pub starter_class: String,
    pub starter_class_name: String,
    pub starter_class_icon: String,
    pub starter_trinket: String,
    pub starter_trinket_name: String,
    pub starter_trinket_icon: String,
    pub unlocked: bool,
    pub unlock_challenge: Option<String>,
    pub unlock_challenge_name: Option<String>,
    pub primary_color: String,
    pub secondary_color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoChallengeView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub reward_label: String,
    pub group: String,
    pub group_label: String,
    pub completed: bool,
    pub progress: f32,
    pub progress_pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoRunModifierView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub unlock_hint: String,
    pub score_multiplier: f32,
    pub unlocked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoHallOfFameView {
    pub score: u32,
    pub archetype: String,
    pub archetype_name: String,
    pub archetype_icon: String,
    pub matches_won: u32,
    pub match_number: u32,
    pub endless_reached: u32,
    pub chips: u32,
    pub evolutions: u32,
    pub hearts_left: u8,
    pub cleared_15: bool,
    pub crown: bool,
    pub seed: u64,
    pub run_modifiers: Vec<String>,
    pub score_multiplier: f32,
    pub memorial_count: u32,
    pub tavern_tier: u8,
    pub dregs_promoted: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoLifetimeStatsView {
    pub runs_started: u32,
    pub runs_completed: u32,
    pub runs_cleared_15: u32,
    pub matches_played: u32,
    pub match_wins: u32,
    pub goals_scored: u64,
    pub chips_earned: u64,
    pub best_endless_match: u32,
    pub best_chips_held: u32,
    pub best_peak_combo: u32,
    pub evolutions_forged: u32,
    pub bosses_beaten: Vec<u32>,
    pub blood_bonds_triggered: u32,
    pub deaths_door_survived: u32,
    pub virtue_wins: u32,
    pub total_claims: u32,
    pub total_virtues: u32,
    pub total_afflictions: u32,
    pub total_dregs_promoted: u32,
    pub total_bounties_completed: u32,
    pub total_trinkets_found: u32,
    pub max_tavern_tier: u8,
    pub vessels_grown: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoRunSummaryView {
    pub archetype: String,
    pub archetype_name: String,
    pub archetype_icon: String,
    pub archetype_passive_name: String,
    pub archetype_passive_description: String,
    pub run_modifiers: Vec<String>,
    pub score_multiplier: f32,
    pub match_number: u32,
    pub match_label: String,
    pub is_endless: bool,
    pub is_boss: bool,
    pub hearts: u8,
    pub chips: u32,
    pub wins: u32,
    pub matches_played: u32,
    pub evolutions_forged: u32,
    pub dregs_promoted: u32,
    pub bounties_completed: u32,
    pub tavern_tier: u8,
    pub phase: String,
    pub cleared_15: bool,
    pub boss_title: Option<String>,
    pub boss_gimmick: Option<String>,
    pub opponent_name: String,
    pub opponent_rating: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoHubView {
    pub active_run: Option<CasinoRunSummaryView>,
    pub compendium: CasinoCompendiumView,
    pub challenges: Vec<CasinoChallengeView>,
    pub completed_challenges: u32,
    pub challenge_total: u32,
    pub completed_challenge_ids: Vec<String>,
    pub archetypes: Vec<CasinoArchetypeView>,
    pub modifiers: Vec<CasinoRunModifierView>,
    pub hall_of_fame: Vec<CasinoHallOfFameView>,
    pub lifetime: CasinoLifetimeStatsView,
    pub starting_chips_bonus: u32,
}

pub fn phase_code(phase: RunPhase) -> &'static str {
    match phase {
        RunPhase::PreMatch => "pre_match",
        RunPhase::PostMatch => "post_match",
        RunPhase::AwaitingEndlessChoice => "awaiting_endless_choice",
        RunPhase::RunOver => "run_over",
    }
}

fn compendium_view(meta: &CasinoMeta, run: Option<&CasinoRun>) -> CasinoCompendiumView {
    let classes: Vec<CasinoCompendiumClassView> = PlayerClass::ALL
        .into_iter()
        .map(|class| CasinoCompendiumClassView {
            id: class.code().to_string(),
            name: class.name().to_string(),
            icon: class.icon().to_string(),
            group: class.group_code().to_string(),
            description: class.description().to_string(),
            discovered: meta.discovered_classes.contains(&class),
        })
        .collect();
    let trinkets: Vec<CasinoCompendiumTrinketView> = TrinketId::ALL
        .into_iter()
        .map(|trinket| {
            let owned = run.map_or(0, |run| {
                run.squad
                    .iter()
                    .filter(|player| player.meta.trinket == Some(trinket))
                    .count()
                    + run
                        .trinket_stash
                        .iter()
                        .filter(|entry| **entry == trinket)
                        .count()
                    + run
                        .peddler_offers
                        .iter()
                        .filter(|offer| offer.id == trinket)
                        .count()
            }) as u32;
            CasinoCompendiumTrinketView {
                id: trinket.code().to_string(),
                name: trinket.name().to_string(),
                icon: trinket.icon().to_string(),
                rarity: trinket.rarity().code().to_string(),
                rarity_label: trinket.rarity().label().to_string(),
                description: trinket.description().to_string(),
                discovered: meta.discovered_trinkets.contains(&trinket),
                owned_count: owned,
            }
        })
        .collect();
    let quirks: Vec<CasinoCompendiumQuirkView> = QuirkId::ALL
        .into_iter()
        .map(|quirk| CasinoCompendiumQuirkView {
            id: quirk.code().to_string(),
            name: quirk.name().to_string(),
            icon: quirk.icon().to_string(),
            description: quirk.description().to_string(),
            positive: quirk.is_positive(),
            discovered: meta.discovered_quirks.contains(&quirk),
        })
        .collect();
    CasinoCompendiumView {
        discovered_classes: classes.iter().filter(|entry| entry.discovered).count() as u32,
        classes_total: classes.len() as u32,
        discovered_trinkets: trinkets.iter().filter(|entry| entry.discovered).count() as u32,
        trinkets_total: trinkets.len() as u32,
        discovered_quirks: quirks.iter().filter(|entry| entry.discovered).count() as u32,
        quirks_total: quirks.len() as u32,
        classes,
        trinkets,
        quirks,
    }
}

fn run_summary(run: &CasinoRun) -> CasinoRunSummaryView {
    let def = archetype_def(run.archetype);
    let opponent = run.current_opponent();
    CasinoRunSummaryView {
        archetype: run.archetype.code().to_string(),
        archetype_name: def.name.to_string(),
        archetype_icon: def.icon.to_string(),
        archetype_passive_name: def.passive_name.to_string(),
        archetype_passive_description: def.passive_description.to_string(),
        run_modifiers: run
            .run_modifiers
            .iter()
            .map(|modifier| modifier.code().to_string())
            .collect(),
        score_multiplier: run.score_multiplier(),
        match_number: run.match_number,
        match_label: run.match_label(),
        is_endless: run.is_endless(),
        is_boss: opponent.boss_kind.is_some(),
        hearts: run.hearts,
        chips: run.chips,
        wins: run.wins,
        matches_played: run.matches_played,
        evolutions_forged: 0,
        dregs_promoted: run.dregs_promoted,
        bounties_completed: run.bounties_completed,
        tavern_tier: run.tavern_tier,
        phase: phase_code(run.phase).to_string(),
        cleared_15: run.cleared_15,
        boss_title: opponent.boss_title,
        boss_gimmick: opponent.boss_gimmick,
        opponent_name: opponent.name,
        opponent_rating: (opponent.rating * 10.0).round() / 10.0,
    }
}

pub fn hub_view(meta: &CasinoMeta, run: Option<&CasinoRun>) -> CasinoHubView {
    let compendium = compendium_view(meta, run);
    let challenges: Vec<CasinoChallengeView> = all_challenges()
        .iter()
        .map(|def| {
            let progress = challenge_progress(def.id, meta, run);
            CasinoChallengeView {
                id: def.id.code().to_string(),
                name: def.name.to_string(),
                icon: def.icon.to_string(),
                description: def.description.to_string(),
                reward_label: def.reward_label.to_string(),
                group: def.group.code().to_string(),
                group_label: def.group.label().to_string(),
                completed: meta.completed_challenges.contains(&def.id),
                progress,
                progress_pct: (progress * 100.0).round().clamp(0.0, 100.0) as u8,
            }
        })
        .collect();
    let completed_challenges = challenges.iter().filter(|entry| entry.completed).count() as u32;
    let completed_challenge_ids: Vec<String> = meta
        .completed_challenges
        .iter()
        .map(|challenge| challenge.code().to_string())
        .collect();
    let archetypes: Vec<CasinoArchetypeView> = StarterArchetype::ALL
        .into_iter()
        .map(|archetype| {
            let def = archetype_def(archetype);
            let unlock = def.unlock_challenge;
            CasinoArchetypeView {
                id: archetype.code().to_string(),
                name: def.name.to_string(),
                icon: def.icon.to_string(),
                tagline: def.tagline.to_string(),
                description: def.description.to_string(),
                passive_name: def.passive_name.to_string(),
                passive_description: def.passive_description.to_string(),
                starting_chips: def.starting_chips,
                starter_class: def.starter_class.code().to_string(),
                starter_class_name: def.starter_class.name().to_string(),
                starter_class_icon: def.starter_class.icon().to_string(),
                starter_trinket: def.starter_trinket.code().to_string(),
                starter_trinket_name: def.starter_trinket.name().to_string(),
                starter_trinket_icon: def.starter_trinket.icon().to_string(),
                unlocked: meta.archetype_available(archetype),
                unlock_challenge: unlock.map(|value| value.code().to_string()),
                unlock_challenge_name: unlock.map(|value| challenge_def(value).name.to_string()),
                primary_color: def.primary_color.to_string(),
                secondary_color: def.secondary_color.to_string(),
            }
        })
        .collect();
    let modifiers: Vec<CasinoRunModifierView> = RunModifier::ALL
        .into_iter()
        .map(|modifier| CasinoRunModifierView {
            id: modifier.code().to_string(),
            name: modifier.name().to_string(),
            icon: modifier.icon().to_string(),
            description: modifier.description().to_string(),
            unlock_hint: modifier.unlock_hint().to_string(),
            score_multiplier: modifier.score_multiplier(),
            unlocked: meta.modifier_unlocked(modifier),
        })
        .collect();
    let hall_of_fame: Vec<CasinoHallOfFameView> = meta
        .hall_of_fame
        .iter()
        .map(|entry| {
            let def = archetype_def(entry.archetype);
            CasinoHallOfFameView {
                score: entry.score,
                archetype: entry.archetype.canonical().code().to_string(),
                archetype_name: def.name.to_string(),
                archetype_icon: def.icon.to_string(),
                matches_won: entry.matches_won,
                match_number: entry.match_number,
                endless_reached: entry.endless_reached,
                chips: entry.chips,
                evolutions: 0,
                hearts_left: entry.hearts_left,
                cleared_15: entry.cleared_15,
                crown: entry.crown,
                seed: entry.seed,
                run_modifiers: entry
                    .run_modifiers
                    .iter()
                    .map(|modifier| modifier.code().to_string())
                    .collect(),
                score_multiplier: entry.score_multiplier,
                memorial_count: entry.memorial_count,
                tavern_tier: entry.tavern_tier,
                dregs_promoted: entry.dregs_promoted,
            }
        })
        .collect();
    let stats = &meta.lifetime_stats;
    CasinoHubView {
        active_run: run.map(run_summary),
        compendium,
        challenges,
        completed_challenges,
        challenge_total: all_challenges().len() as u32,
        completed_challenge_ids,
        archetypes,
        modifiers,
        hall_of_fame,
        lifetime: CasinoLifetimeStatsView {
            runs_started: stats.runs_started,
            runs_completed: stats.runs_completed,
            runs_cleared_15: stats.runs_cleared_15,
            matches_played: stats.matches_played,
            match_wins: stats.match_wins,
            goals_scored: stats.goals_scored,
            chips_earned: stats.chips_earned,
            best_endless_match: stats.best_endless_match,
            best_chips_held: stats.best_chips_held,
            best_peak_combo: stats.best_peak_combo,
            evolutions_forged: 0,
            bosses_beaten: stats.bosses_beaten.iter().copied().collect(),
            blood_bonds_triggered: stats.blood_bonds_triggered,
            deaths_door_survived: stats.deaths_door_survived,
            virtue_wins: stats.virtue_wins,
            total_claims: stats.total_claims,
            total_virtues: stats.total_virtues,
            total_afflictions: stats.total_afflictions,
            total_dregs_promoted: stats.total_dregs_promoted,
            total_bounties_completed: stats.total_bounties_completed,
            total_trinkets_found: stats.total_trinkets_found,
            max_tavern_tier: stats.max_tavern_tier,
            vessels_grown: stats.vessels_grown,
        },
        starting_chips_bonus: meta.starting_chips_bonus(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPayoutView {
    pub base_purse: u32,
    pub win_bonus: u32,
    pub goal_diff_bonus: u32,
    pub clean_sheet_bonus: u32,
    pub boss_bounty: u32,
    pub bounty_bonus: u32,
    pub crown_bonus: u32,
    pub total: u32,
}

impl From<&PayoutBreakdown> for CasinoPayoutView {
    fn from(payout: &PayoutBreakdown) -> Self {
        Self {
            base_purse: payout.base_purse,
            win_bonus: payout.win_bonus,
            goal_diff_bonus: payout.goal_diff_bonus,
            clean_sheet_bonus: payout.clean_sheet_bonus,
            boss_bounty: payout.boss_bounty,
            bounty_bonus: payout.bounty_bonus,
            crown_bonus: payout.crown_bonus,
            total: payout.total,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPenaltyKickView {
    pub round: u8,
    pub side: String,
    pub kicker_name: String,
    pub keeper_name: String,
    pub outcome: String,
    pub perk_proc: Option<String>,
    pub home_score_after: u8,
    pub away_score_after: u8,
    pub is_sudden_death: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoShootoutView {
    pub home_penalties: u8,
    pub away_penalties: u8,
    pub winner: String,
    pub sudden_death: bool,
    pub kicks: Vec<CasinoPenaltyKickView>,
}

pub fn shootout_view(detail: &PenaltyShootoutDetail) -> CasinoShootoutView {
    CasinoShootoutView {
        home_penalties: detail.home_penalties,
        away_penalties: detail.away_penalties,
        winner: side_code(detail.winner).to_string(),
        sudden_death: detail.sudden_death,
        kicks: detail
            .kicks
            .iter()
            .map(|kick| CasinoPenaltyKickView {
                round: kick.round,
                side: side_code(kick.side).to_string(),
                kicker_name: kick.kicker_name.clone(),
                keeper_name: kick.keeper_name.clone(),
                outcome: match kick.outcome {
                    PenaltyKickOutcome::Goal => "goal",
                    PenaltyKickOutcome::Saved => "saved",
                    PenaltyKickOutcome::Woodwork => "woodwork",
                    PenaltyKickOutcome::Missed => "missed",
                }
                .to_string(),
                perk_proc: kick.perk_proc.clone(),
                home_score_after: kick.home_score_after,
                away_score_after: kick.away_score_after,
                is_sudden_death: kick.is_sudden_death,
            })
            .collect(),
    }
}

fn side_code(side: TeamSide) -> &'static str {
    match side {
        TeamSide::Home => "home",
        TeamSide::Away => "away",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoClassProcView {
    pub class_id: String,
    pub class_name: String,
    pub class_icon: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoBondProcView {
    pub bond_id: String,
    pub bond_name: String,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoMatchSummaryView {
    pub match_number: u32,
    pub is_endless: bool,
    pub is_boss: bool,
    pub opponent_name: String,
    pub boss_title: Option<String>,
    pub home_goals: u8,
    pub away_goals: u8,
    pub won: bool,
    pub shootout_home: Option<u8>,
    pub shootout_away: Option<u8>,
    pub shootout_detail: Option<CasinoShootoutView>,
    pub user_yellow_cards: u8,
    pub user_red_cards: u8,
    pub user_goals: u8,
    pub opponent_goals: u8,
    pub clean_sheet: bool,
    pub max_user_deficit: u8,
    pub top_scorer_name: String,
    pub top_scorer_goals: u8,
    pub class_procs: Vec<CasinoClassProcView>,
    pub bond_procs: Vec<CasinoBondProcView>,
    pub resolve_tests: u32,
    pub virtues: u32,
    pub afflictions: u32,
    pub wounds_inflicted: u32,
    pub claims: Vec<CasinoFallenView>,
    pub dreg_starters: u8,
    pub bounty_selected: Option<String>,
    pub bounty_completed: bool,
    pub bounty_trinket: Option<String>,
}

fn match_summary_view(summary: &CasinoMatchSummary) -> CasinoMatchSummaryView {
    let class_procs: Vec<CasinoClassProcView> = summary
        .class_procs
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(class, count)| CasinoClassProcView {
            class_id: class.code().to_string(),
            class_name: class.name().to_string(),
            class_icon: class.icon().to_string(),
            count: *count,
        })
        .collect();
    let bond_procs: Vec<CasinoBondProcView> = summary
        .bond_procs
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(bond, count)| CasinoBondProcView {
            bond_id: bond.code().to_string(),
            bond_name: bond.name().to_string(),
            count: *count,
        })
        .collect();
    CasinoMatchSummaryView {
        match_number: summary.match_number,
        is_endless: summary.is_endless,
        is_boss: summary.is_boss,
        opponent_name: summary.opponent_name.clone(),
        boss_title: summary.boss_title.clone(),
        home_goals: summary.home_goals,
        away_goals: summary.away_goals,
        won: summary.won,
        shootout_home: summary.shootout_home,
        shootout_away: summary.shootout_away,
        shootout_detail: summary.shootout_detail.as_ref().map(shootout_view),
        user_yellow_cards: summary.user_yellow_cards,
        user_red_cards: summary.user_red_cards,
        user_goals: summary.user_goals,
        opponent_goals: summary.opponent_goals,
        clean_sheet: summary.clean_sheet,
        max_user_deficit: summary.max_user_deficit,
        top_scorer_name: summary.top_scorer_name.clone(),
        top_scorer_goals: summary.top_scorer_goals,
        class_procs,
        bond_procs,
        resolve_tests: summary.resolve_tests,
        virtues: summary.virtues,
        afflictions: summary.afflictions,
        wounds_inflicted: summary.wounds_inflicted,
        claims: summary.claims.iter().map(fallen_view).collect(),
        dreg_starters: summary.dreg_starters,
        bounty_selected: summary.bounty_selected.map(|kind| kind.code().to_string()),
        bounty_completed: summary.bounty_completed,
        bounty_trinket: summary.bounty_trinket.map(|id| id.code().to_string()),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoChallengeUnlockView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub reward_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoOpponentView {
    pub name: String,
    pub short_name: String,
    pub rating: f32,
    pub is_boss: bool,
    pub boss_title: Option<String>,
    pub boss_gimmick: Option<String>,
    pub match_number: u32,
    pub match_label: String,
    pub is_endless: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoRunView {
    pub phase: String,
    pub run: CasinoRunSummaryView,
    pub opponent: Option<CasinoOpponentView>,
    pub squad: Vec<CasinoPlayerView>,
    pub starters: Vec<u32>,
    pub tactics: LiveTacticsView,
    pub blood_bonds: Vec<CasinoBloodBondView>,
    pub bounty_offers: Vec<CasinoBountyView>,
    pub selected_bounty: Option<String>,
    pub tavern_tier: u8,
    pub tavern_upgrade_cost: u32,
    pub tavern_refresh_cost: u32,
    pub tavern_recruits: Vec<CasinoRecruitView>,
    pub trinket_stash: Vec<CasinoTrinketView>,
    pub peddler_offers: Vec<CasinoTrinketOfferView>,
    pub pending_boss_trinkets: Vec<CasinoTrinketView>,
    pub altar_used_this_visit: bool,
    pub torches_relit: u8,
    pub can_relight_torch: bool,
    pub surgeon_heal_cost: u32,
    pub surgeon_calm_cost: u32,
    pub surgeon_purge_cost: u32,
    pub surgeon_relight_cost: u32,
    pub last_payout: Option<CasinoPayoutView>,
    pub last_match: Option<CasinoMatchSummaryView>,
    pub last_challenges_completed: Vec<CasinoChallengeUnlockView>,
    pub memorial: Vec<CasinoFallenView>,
    pub chips_earned: u32,
    pub chips_spent: u32,
    pub cleared_15: bool,
    pub run_over: bool,
    pub squad_cap: u8,
    pub dregs_promoted: u32,
    pub bounties_completed: u32,
    pub can_upgrade_tavern: bool,
    pub can_refresh_tavern: bool,
}

pub fn run_view(run: &CasinoRun, _meta: &CasinoMeta) -> CasinoRunView {
    let summary = run_summary(run);
    let opponent = if run.phase == RunPhase::PreMatch {
        let setup = run.current_opponent();
        Some(CasinoOpponentView {
            name: setup.name,
            short_name: setup.short_name,
            rating: (setup.rating * 10.0).round() / 10.0,
            is_boss: setup.boss_kind.is_some(),
            boss_title: setup.boss_title,
            boss_gimmick: setup.boss_gimmick,
            match_number: run.match_number,
            match_label: run.match_label(),
            is_endless: run.is_endless(),
        })
    } else {
        None
    };
    let squad: Vec<CasinoPlayerView> = run
        .squad
        .iter()
        .map(|player| player_view(player, &run.starters))
        .collect();
    let blood_bonds: Vec<CasinoBloodBondView> = run
        .active_blood_bonds()
        .into_iter()
        .map(|bond| CasinoBloodBondView {
            kind: bond.kind.code().to_string(),
            name: bond.kind.name().to_string(),
            description: bond.kind.description().to_string(),
            player_ids: bond.player_ids.clone(),
            player_names: bond
                .player_ids
                .iter()
                .filter_map(|id| run.player(*id).map(|player| player.name.clone()))
                .collect(),
            slot_indices: bond.slot_indices.iter().map(|slot| *slot as u32).collect(),
        })
        .collect();
    let bounty_offers: Vec<CasinoBountyView> = run
        .bounty_offers
        .iter()
        .map(|kind| CasinoBountyView {
            id: kind.code().to_string(),
            name: kind.name().to_string(),
            description: kind.description().to_string(),
            reward_crowns: kind.reward_crowns(),
            reward_trinket: kind
                .reward_trinket()
                .map(|rarity| rarity.label().to_string()),
            selected: run.selected_bounty == Some(*kind),
        })
        .collect();
    let tavern_recruits: Vec<CasinoRecruitView> = run
        .tavern_recruits
        .iter()
        .map(|recruit| recruit_view(recruit, run.chips, &run.starters))
        .collect();
    let mut trinket_stash: Vec<CasinoTrinketView> = run
        .trinket_stash
        .iter()
        .copied()
        .map(trinket_view)
        .collect();
    trinket_stash.sort_by(|first, second| first.name.cmp(&second.name));
    let peddler_offers: Vec<CasinoTrinketOfferView> = run
        .peddler_offers
        .iter()
        .map(|offer: &TrinketOffer| CasinoTrinketOfferView {
            trinket: trinket_view(offer.id),
            cost: offer.cost,
            affordable: run.chips >= offer.cost,
        })
        .collect();
    let pending_boss_trinkets: Vec<CasinoTrinketView> = run
        .pending_boss_trinkets
        .iter()
        .copied()
        .map(trinket_view)
        .collect();
    let last_challenges_completed: Vec<CasinoChallengeUnlockView> = run
        .last_challenges_completed
        .iter()
        .map(|challenge| {
            let def = challenge_def(*challenge);
            CasinoChallengeUnlockView {
                id: challenge.code().to_string(),
                name: def.name.to_string(),
                icon: def.icon.to_string(),
                reward_label: def.reward_label.to_string(),
            }
        })
        .collect();
    let memorial: Vec<CasinoFallenView> = run.memorial.iter().map(fallen_view).collect();
    CasinoRunView {
        phase: phase_code(run.phase).to_string(),
        run: summary,
        opponent,
        squad,
        starters: run.starters.clone(),
        tactics: tactics_view(run.tactics),
        blood_bonds,
        bounty_offers,
        selected_bounty: run.selected_bounty.map(|kind| kind.code().to_string()),
        tavern_tier: run.tavern_tier,
        tavern_upgrade_cost: run.tavern_upgrade_cost(),
        tavern_refresh_cost: run.tavern_refresh_cost(),
        tavern_recruits,
        trinket_stash,
        peddler_offers,
        pending_boss_trinkets,
        altar_used_this_visit: run.altar_used_this_visit,
        torches_relit: run.torches_relit,
        can_relight_torch: run.hearts < 3
            && run.torches_relit == 0
            && !run.run_modifiers.contains(&RunModifier::NoSafetyNet),
        surgeon_heal_cost: run.surgeon_cost(SurgeonTreatment::Heal),
        surgeon_calm_cost: run.surgeon_cost(SurgeonTreatment::Calm),
        surgeon_purge_cost: run.surgeon_cost(SurgeonTreatment::Purge),
        surgeon_relight_cost: run.surgeon_cost(SurgeonTreatment::RelightTorch),
        last_payout: run.last_payout.as_ref().map(CasinoPayoutView::from),
        last_match: run.last_match.as_ref().map(match_summary_view),
        last_challenges_completed,
        memorial,
        chips_earned: run.chips_earned,
        chips_spent: run.chips_spent,
        cleared_15: run.cleared_15,
        run_over: run.phase == RunPhase::RunOver,
        squad_cap: 18,
        dregs_promoted: run.dregs_promoted,
        bounties_completed: run.bounties_completed,
        can_upgrade_tavern: run.tavern_tier < 4 && run.in_hub(),
        can_refresh_tavern: run.in_hub(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChaosMatchCalloutView {
    pub id: u32,
    pub minute: u8,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub player_id: Option<u32>,
    pub player_name: Option<String>,
    pub class_id: Option<String>,
    pub class_name: Option<String>,
    pub bond_id: Option<String>,
    pub bond_name: Option<String>,
    pub stress_delta: i32,
    pub intensity: String,
}

impl ChaosMatchCalloutView {
    pub fn from_callout(callout: &CasinoMatchCallout) -> Self {
        Self {
            id: callout.id,
            minute: callout.minute,
            kind: callout_kind_code(callout.kind).to_string(),
            title: callout.title.clone(),
            subtitle: callout.subtitle.clone(),
            player_id: callout.player_id,
            player_name: callout.player_name.clone(),
            class_id: callout.class.map(|class| class.code().to_string()),
            class_name: callout.class.map(|class| class.name().to_string()),
            bond_id: callout.bond.map(|bond| bond.code().to_string()),
            bond_name: callout.bond.map(|bond| bond.name().to_string()),
            stress_delta: callout.stress_delta,
            intensity: match callout.intensity {
                sim_core::casino::CalloutIntensity::Normal => "normal",
                sim_core::casino::CalloutIntensity::Big => "big",
                sim_core::casino::CalloutIntensity::Grim => "grim",
            }
            .to_string(),
        }
    }
}

/// Typed event emitted while stepping a live Chaos match.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
#[serde(rename_all = "camelCase")]
#[tauri_specta(event_name = "casino://chaos-callout")]
pub struct ChaosMatchCalloutEvent {
    pub id: u32,
    pub minute: u8,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub player_id: Option<u32>,
    pub player_name: Option<String>,
    pub class_id: Option<String>,
    pub class_name: Option<String>,
    pub bond_id: Option<String>,
    pub bond_name: Option<String>,
    pub stress_delta: i32,
    pub intensity: String,
}

impl From<ChaosMatchCalloutView> for ChaosMatchCalloutEvent {
    fn from(view: ChaosMatchCalloutView) -> Self {
        Self {
            id: view.id,
            minute: view.minute,
            kind: view.kind,
            title: view.title,
            subtitle: view.subtitle,
            player_id: view.player_id,
            player_name: view.player_name,
            class_id: view.class_id,
            class_name: view.class_name,
            bond_id: view.bond_id,
            bond_name: view.bond_name,
            stress_delta: view.stress_delta,
            intensity: view.intensity,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoLiveView {
    pub match_number: u32,
    pub is_endless: bool,
    pub is_boss: bool,
    pub boss_title: Option<String>,
    pub boss_gimmick: Option<String>,
    pub hearts: u8,
    pub chips: u32,
    pub resolve_tests: u32,
    pub virtues: u32,
    pub afflictions: u32,
    pub claims: u32,
    pub callouts: Vec<ChaosMatchCalloutView>,
    pub blood_bonds: Vec<CasinoBloodBondView>,
}

pub fn casino_live_overlay(
    run: &CasinoRun,
    match_setup: &CasinoMatchSetup,
    session: &sim_core::MatchSession,
) -> CasinoLiveView {
    let live = session.casino_live();
    let callouts: Vec<ChaosMatchCalloutView> = session
        .casino_callouts()
        .iter()
        .map(ChaosMatchCalloutView::from_callout)
        .collect();
    let (resolve_tests, virtues, afflictions, claims) = match live {
        Some(state) => (
            state.resolve_tests,
            state.virtues,
            state.afflictions,
            state.claims,
        ),
        None => (0, 0, 0, 0),
    };
    let blood_bonds = run
        .active_blood_bonds()
        .into_iter()
        .map(|bond| CasinoBloodBondView {
            kind: bond.kind.code().to_string(),
            name: bond.kind.name().to_string(),
            description: bond.kind.description().to_string(),
            player_ids: bond.player_ids.clone(),
            player_names: bond
                .player_ids
                .iter()
                .filter_map(|id| run.player(*id).map(|player| player.name.clone()))
                .collect(),
            slot_indices: bond.slot_indices.iter().map(|slot| *slot as u32).collect(),
        })
        .collect();
    CasinoLiveView {
        match_number: match_setup.match_number,
        is_endless: match_setup.is_endless,
        is_boss: match_setup.is_boss,
        boss_title: match_setup.opponent_title.clone(),
        boss_gimmick: match_setup.boss_gimmick.clone(),
        hearts: run.hearts,
        chips: run.chips,
        resolve_tests,
        virtues,
        afflictions,
        claims,
        callouts,
        blood_bonds,
    }
}
