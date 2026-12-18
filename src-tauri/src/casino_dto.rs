//! Casino Mode IPC DTOs.
//!
//! `sim-core::casino` owns the simulation and persistence payloads. This module
//! flattens them into camelCase views the React UI can consume directly.

use serde::{Deserialize, Serialize};
use specta::Type;

use sim_core::attributes::Attributes;
use sim_core::casino::{
    all_challenges, archetype_def, challenge_def, challenge_progress, draft_card, perk_card_info,
    perk_def, perk_level_summary, CasinoMatchSetup, CasinoMatchSummary, CasinoMeta, CasinoPlayer,
    CasinoRun, PackReplacementPreview, PackTier, PayoutBreakdown, PerkId, RunModifier, RunPhase,
    StarterArchetype, TonicKind,
};
use sim_core::{PenaltyKickOutcome, PenaltyShootoutDetail, PositionGroup, TeamSide};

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
pub struct CasinoPlayerView {
    pub id: u32,
    pub name: String,
    pub position: String,
    pub position_label: String,
    pub position_group: String,
    pub age: u8,
    pub overall: u8,
    pub stamina: f32,
    pub max_stamina: f32,
    pub is_starter: bool,
    pub is_u21: bool,
    pub mutation_label: Option<String>,
    pub attributes: CasinoAttributesView,
}

pub fn player_view(player: &CasinoPlayer, starters: &[u32]) -> CasinoPlayerView {
    let position = player.position;
    CasinoPlayerView {
        id: player.id,
        name: player.name.clone(),
        position: position.code().to_string(),
        position_label: position.label().to_string(),
        position_group: match position.group() {
            PositionGroup::Goalkeeper => "GK",
            PositionGroup::Defence => "DEF",
            PositionGroup::Midfield => "MID",
            PositionGroup::Attack => "ATT",
        }
        .to_string(),
        age: player.age,
        overall: player.overall(),
        stamina: (player.stamina * 10.0).round() / 10.0,
        max_stamina: player.max_stamina,
        is_starter: starters.contains(&player.id),
        is_u21: player.is_u21(),
        mutation_label: player.mutation_label.clone(),
        attributes: player.attributes.into(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPerkCardView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub rarity: String,
    pub rarity_label: String,
    pub max_level: u8,
    pub owned_level: u8,
    pub unlocked: bool,
    pub discovered: bool,
    pub is_evolved: bool,
    pub level_summary: String,
    pub evolution_hint: Option<String>,
    pub recipe_core: Option<String>,
    pub recipe_catalyst: Option<String>,
    pub recipe_core_name: Option<String>,
    pub recipe_catalyst_name: Option<String>,
    pub evolution_partner: Option<String>,
    pub evolution_partner_name: Option<String>,
    pub evolves_into: Option<String>,
    pub evolves_into_name: Option<String>,
    pub unlock_challenge: Option<String>,
    pub unlock_challenge_name: Option<String>,
}

pub fn perk_card_view(
    run: Option<&CasinoRun>,
    meta: &CasinoMeta,
    id: PerkId,
) -> CasinoPerkCardView {
    let info = perk_card_info(run, meta, id);
    let def = perk_def(id);
    let core_name = info.recipe_core.map(|core| perk_def(core).name.to_string());
    let catalyst_name = info
        .recipe_catalyst
        .map(|catalyst| perk_def(catalyst).name.to_string());
    let partner_name = info
        .evolution_partner
        .map(|partner| perk_def(partner).name.to_string());
    let evolves_into_name = info
        .evolves_into
        .map(|evolved| perk_def(evolved).name.to_string());
    let unlock_challenge_name = info
        .unlock_challenge
        .map(|challenge| challenge_def(challenge).name.to_string());
    CasinoPerkCardView {
        id: id.code().to_string(),
        name: info.name.to_string(),
        icon: info.icon.to_string(),
        description: info.description.to_string(),
        rarity: info.rarity.code().to_string(),
        rarity_label: info.rarity.label().to_string(),
        max_level: info.max_level,
        owned_level: info.owned_level,
        unlocked: info.unlocked,
        discovered: info.discovered,
        is_evolved: def.id.is_evolved(),
        level_summary: info.level_summary,
        evolution_hint: info.evolution_hint,
        recipe_core: info.recipe_core.map(|value| value.code().to_string()),
        recipe_catalyst: info.recipe_catalyst.map(|value| value.code().to_string()),
        recipe_core_name: core_name,
        recipe_catalyst_name: catalyst_name,
        evolution_partner: info.evolution_partner.map(|value| value.code().to_string()),
        evolution_partner_name: partner_name,
        evolves_into: info.evolves_into.map(|value| value.code().to_string()),
        evolves_into_name,
        unlock_challenge: info.unlock_challenge.map(|value| value.code().to_string()),
        unlock_challenge_name,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPerkBadgeView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub level: u8,
    pub max_level: u8,
    pub rarity: String,
    pub rarity_label: String,
    pub description: String,
    pub level_summary: String,
}

pub fn perk_badge(perk: PerkId, level: u8) -> CasinoPerkBadgeView {
    let def = perk_def(perk);
    CasinoPerkBadgeView {
        id: perk.code().to_string(),
        name: def.name.to_string(),
        icon: def.icon.to_string(),
        level,
        max_level: def.max_level,
        rarity: def.rarity.code().to_string(),
        rarity_label: def.rarity.label().to_string(),
        description: def.description.to_string(),
        level_summary: perk_level_summary(perk, level.max(1)),
    }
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
    pub starter_perk: String,
    pub starter_perk_name: String,
    pub starter_perk_icon: String,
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
pub struct CasinoBoosterView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub cost: u32,
    pub affordable: bool,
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
    pub codex: Vec<CasinoPerkCardView>,
    pub discovered_count: u32,
    pub codex_total: u32,
    pub challenges: Vec<CasinoChallengeView>,
    pub completed_challenges: u32,
    pub challenge_total: u32,
    pub completed_challenge_ids: Vec<String>,
    pub archetypes: Vec<CasinoArchetypeView>,
    pub modifiers: Vec<CasinoRunModifierView>,
    pub hall_of_fame: Vec<CasinoHallOfFameView>,
    pub lifetime: CasinoLifetimeStatsView,
    pub free_rerolls: u8,
    pub starting_chips_bonus: u32,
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
        evolutions_forged: run.evolutions_forged,
        phase: phase_code(run.phase).to_string(),
        cleared_15: run.cleared_15,
        boss_title: opponent.boss_title,
        boss_gimmick: opponent.boss_gimmick,
        opponent_name: opponent.name,
        opponent_rating: (opponent.rating * 10.0).round() / 10.0,
    }
}

pub fn phase_code(phase: RunPhase) -> &'static str {
    match phase {
        RunPhase::PreMatch => "pre_match",
        RunPhase::PostMatch => "post_match",
        RunPhase::AwaitingEndlessChoice => "awaiting_endless_choice",
        RunPhase::RunOver => "run_over",
    }
}

pub fn hub_view(meta: &CasinoMeta, run: Option<&CasinoRun>) -> CasinoHubView {
    let codex: Vec<CasinoPerkCardView> = PerkId::ALL
        .into_iter()
        .map(|perk| perk_card_view(run, meta, perk))
        .collect();
    let discovered_count = PerkId::ALL
        .into_iter()
        .filter(|perk| meta.discovered_perks.contains(perk))
        .count() as u32;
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
                starter_perk: def.starter_perk.code().to_string(),
                starter_perk_name: perk_def(def.starter_perk).name.to_string(),
                starter_perk_icon: perk_def(def.starter_perk).icon.to_string(),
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
                archetype: entry.archetype.code().to_string(),
                archetype_name: def.name.to_string(),
                archetype_icon: def.icon.to_string(),
                matches_won: entry.matches_won,
                match_number: entry.match_number,
                endless_reached: entry.endless_reached,
                chips: entry.chips,
                evolutions: entry.evolutions,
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
            }
        })
        .collect();
    let stats = &meta.lifetime_stats;
    CasinoHubView {
        active_run: run.map(run_summary),
        codex,
        discovered_count,
        codex_total: PerkId::ALL.len() as u32,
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
            evolutions_forged: stats.evolutions_forged,
            bosses_beaten: stats.bosses_beaten.iter().copied().collect(),
        },
        free_rerolls: meta.free_shop_rerolls(),
        starting_chips_bonus: meta.starting_chips_bonus(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoDraftCardView {
    pub perk_id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub rarity: String,
    pub rarity_label: String,
    pub max_level: u8,
    pub current_level: u8,
    pub offered_level: u8,
    pub is_new: bool,
    pub is_evolution: bool,
    pub ingredients: Vec<String>,
    pub ingredient_icons: Vec<String>,
    pub ingredient_names: Vec<String>,
    pub level_summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPackReplacementView {
    pub fills_bench: bool,
    pub replaces_player_id: Option<u32>,
    pub replaces_name: Option<String>,
    pub replaces_position: Option<String>,
    pub replaces_position_label: Option<String>,
    pub replaces_overall: Option<u8>,
    pub replaces_is_starter: bool,
    pub new_overall: u8,
    pub overall_delta: i16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPendingPackPlayerView {
    pub player: CasinoPlayerView,
    pub replacement: CasinoPackReplacementView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPendingPackView {
    pub tier: String,
    pub tier_name: String,
    pub players: Vec<CasinoPendingPackPlayerView>,
}

fn pack_replacement_view(preview: &PackReplacementPreview) -> CasinoPackReplacementView {
    CasinoPackReplacementView {
        fills_bench: preview.fills_bench,
        replaces_player_id: preview.replaces_player_id,
        replaces_name: preview.replaces_name.clone(),
        replaces_position: preview.replaces_position.map(|pos| pos.code().to_string()),
        replaces_position_label: preview.replaces_position.map(|pos| pos.label().to_string()),
        replaces_overall: preview.replaces_overall,
        replaces_is_starter: preview.replaces_is_starter,
        new_overall: preview.new_overall,
        overall_delta: preview.overall_delta,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPackTierView {
    pub tier: String,
    pub name: String,
    pub cost: u32,
    pub affordable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoPayoutView {
    pub base_win_bonus: u32,
    pub goals_bonus: u32,
    pub clean_sheet_bonus: u32,
    pub boss_bonus: u32,
    pub combo_bonus: u32,
    pub live_chips: u32,
    pub high_roller_bonus: u32,
    pub fortress_bonus_chips: u32,
    pub total: u32,
}

impl From<&PayoutBreakdown> for CasinoPayoutView {
    fn from(payout: &PayoutBreakdown) -> Self {
        Self {
            base_win_bonus: payout.base_win_bonus,
            goals_bonus: payout.goals_bonus,
            clean_sheet_bonus: payout.clean_sheet_bonus,
            boss_bonus: payout.boss_bonus,
            combo_bonus: payout.combo_bonus,
            live_chips: payout.live_chips,
            high_roller_bonus: payout.high_roller_bonus,
            fortress_bonus_chips: payout.fortress_bonus_chips,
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
pub struct CasinoProcCountView {
    pub perk_id: String,
    pub perk_name: String,
    pub perk_icon: String,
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
    pub user_goals: u8,
    pub opponent_goals: u8,
    pub clean_sheet: bool,
    pub peak_combo: u32,
    pub fever_triggers: u32,
    pub chips_earned_live: u32,
    pub max_user_deficit: u8,
    pub top_scorer_name: String,
    pub top_scorer_goals: u8,
    pub proc_counts: Vec<CasinoProcCountView>,
}

fn match_summary_view(summary: &CasinoMatchSummary) -> CasinoMatchSummaryView {
    let proc_counts: Vec<CasinoProcCountView> = summary
        .proc_counts
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(perk, count)| {
            let def = perk_def(*perk);
            CasinoProcCountView {
                perk_id: perk.code().to_string(),
                perk_name: def.name.to_string(),
                perk_icon: def.icon.to_string(),
                count: *count,
            }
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
        user_goals: summary.user_goals,
        opponent_goals: summary.opponent_goals,
        clean_sheet: summary.clean_sheet,
        peak_combo: summary.peak_combo,
        fever_triggers: summary.fever_triggers,
        chips_earned_live: summary.chips_earned_live,
        max_user_deficit: summary.max_user_deficit,
        top_scorer_name: summary.top_scorer_name.clone(),
        top_scorer_goals: summary.top_scorer_goals,
        proc_counts,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoAttributeChangeView {
    pub attribute: String,
    pub before: u8,
    pub after: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoMutationResultView {
    pub player_id: u32,
    pub player_name: String,
    pub outcome: String,
    pub title: String,
    pub detail: String,
    pub changes: Vec<CasinoAttributeChangeView>,
    pub cost: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoStatClinicResultView {
    pub player_id: u32,
    pub player_name: String,
    pub changes: Vec<CasinoAttributeChangeView>,
    pub cost: u32,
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
    pub perks: Vec<CasinoPerkBadgeView>,
    pub draft_offers: Vec<CasinoDraftCardView>,
    pub draft_picked: bool,
    pub pending_pack: Option<CasinoPendingPackView>,
    pub can_reroll: bool,
    pub reroll_free: bool,
    pub reroll_cost: u32,
    pub free_rerolls_left: u8,
    pub packs: Vec<CasinoPackTierView>,
    pub last_payout: Option<CasinoPayoutView>,
    pub last_match: Option<CasinoMatchSummaryView>,
    pub last_mutation: Option<CasinoMutationResultView>,
    pub last_challenges_completed: Vec<CasinoChallengeUnlockView>,
    pub clean_sheets_run: u32,
    pub chips_earned: u32,
    pub chips_spent: u32,
    pub peak_combo_run: u32,
    pub total_fever_triggers: u32,
    pub cleared_15: bool,
    pub run_over: bool,
    pub mutation_cost: u32,
    pub insured_mutation_cost: u32,
    pub cleanse_curse_cost: u32,
    pub perk_upgrade_cost: u32,
    pub stat_clinic_cost: u32,
    pub perk_level_tokens: u32,
    pub boosters: Vec<CasinoBoosterView>,
    pub active_booster: Option<CasinoBoosterView>,
    pub last_clinic: Option<CasinoStatClinicResultView>,
    pub tonic_stamina_cost: u32,
    pub tonic_heart_cost: u32,
    pub can_buy_heart: bool,
    pub stamina_tonic_helpful: bool,
    pub evolutions_forged: u32,
    pub max_chips_held: u32,
}

pub fn run_view(run: &CasinoRun, meta: &CasinoMeta) -> CasinoRunView {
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
    let perks: Vec<CasinoPerkBadgeView> = run
        .perks
        .iter()
        .filter(|(_, level)| **level > 0)
        .map(|(perk, level)| perk_badge(*perk, *level))
        .collect();
    let draft_offers: Vec<CasinoDraftCardView> = run
        .draft_offers
        .iter()
        .map(|perk| draft_card_view(run, meta, *perk))
        .collect();
    let pending_pack = run.pending_pack.as_ref().map(|pack| CasinoPendingPackView {
        tier: pack.tier.code().to_string(),
        tier_name: pack.tier.name().to_string(),
        players: pack
            .players
            .iter()
            .map(|player| CasinoPendingPackPlayerView {
                player: player_view(player, &run.starters),
                replacement: pack_replacement_view(&run.replacement_preview_for(player)),
            })
            .collect(),
    });
    let (reroll_free, reroll_cost) = run.shop_reroll_quote();
    let packs: Vec<CasinoPackTierView> = PackTier::ALL
        .into_iter()
        .map(|tier| {
            let cost = run.pack_cost(tier);
            CasinoPackTierView {
                tier: tier.code().to_string(),
                name: tier.name().to_string(),
                cost,
                affordable: run.chips >= cost,
            }
        })
        .collect();
    let last_mutation = run
        .last_mutation
        .as_ref()
        .map(|result| CasinoMutationResultView {
            player_id: result.player_id,
            player_name: result.player_name.clone(),
            outcome: result.outcome.code().to_string(),
            title: result.title.clone(),
            detail: result.detail.clone(),
            changes: result
                .changes
                .iter()
                .map(|change| CasinoAttributeChangeView {
                    attribute: change.attribute.clone(),
                    before: change.before,
                    after: change.after,
                })
                .collect(),
            cost: result.cost,
        });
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
    let last_clinic = run
        .last_clinic
        .as_ref()
        .map(|result| CasinoStatClinicResultView {
            player_id: result.player_id,
            player_name: result.player_name.clone(),
            changes: result
                .changes
                .iter()
                .map(|change| CasinoAttributeChangeView {
                    attribute: change.attribute.clone(),
                    before: change.before,
                    after: change.after,
                })
                .collect(),
            cost: result.cost,
        });
    let boosters: Vec<CasinoBoosterView> = run
        .booster_offers()
        .into_iter()
        .map(|kind| {
            let cost = run.booster_cost(kind);
            CasinoBoosterView {
                id: kind.code().to_string(),
                name: kind.name().to_string(),
                icon: kind.icon().to_string(),
                description: kind.description().to_string(),
                cost,
                affordable: run.chips >= cost,
            }
        })
        .collect();
    let active_booster = run.active_booster.map(|kind| CasinoBoosterView {
        id: kind.code().to_string(),
        name: kind.name().to_string(),
        icon: kind.icon().to_string(),
        description: kind.description().to_string(),
        cost: run.booster_cost(kind),
        affordable: false,
    });
    let stamina_tonic_helpful = run
        .squad
        .iter()
        .any(|player| player.stamina + 5.0 < player.max_stamina);
    CasinoRunView {
        phase: phase_code(run.phase).to_string(),
        run: summary,
        opponent,
        squad,
        starters: run.starters.clone(),
        tactics: tactics_view(run.tactics),
        perks,
        draft_offers,
        draft_picked: run.draft_picked,
        pending_pack,
        can_reroll: run.phase == RunPhase::PostMatch && !run.draft_picked,
        reroll_free,
        reroll_cost,
        free_rerolls_left: run.free_rerolls_left,
        packs,
        last_payout: run.last_payout.as_ref().map(CasinoPayoutView::from),
        last_match: run.last_match.as_ref().map(match_summary_view),
        last_mutation,
        last_challenges_completed,
        clean_sheets_run: run.clean_sheets_run,
        chips_earned: run.chips_earned,
        chips_spent: run.chips_spent,
        peak_combo_run: run.peak_combo_run,
        total_fever_triggers: run.total_fever_triggers,
        cleared_15: run.cleared_15,
        run_over: run.phase == RunPhase::RunOver,
        mutation_cost: run.mutation_cost(),
        insured_mutation_cost: run.insured_mutation_cost(),
        cleanse_curse_cost: run.cleanse_curse_cost(),
        perk_upgrade_cost: run.perk_upgrade_cost(),
        stat_clinic_cost: run.stat_clinic_cost(),
        perk_level_tokens: run.perk_level_tokens,
        boosters,
        active_booster,
        last_clinic,
        tonic_stamina_cost: run.tonic_cost(TonicKind::Stamina),
        tonic_heart_cost: run.tonic_cost(TonicKind::Heart),
        can_buy_heart: run.hearts < 3 && !run.run_modifiers.contains(&RunModifier::NoSafetyNet),
        stamina_tonic_helpful,
        evolutions_forged: run.evolutions_forged,
        max_chips_held: run.max_chips_held,
    }
}

fn draft_card_view(run: &CasinoRun, _meta: &CasinoMeta, perk: PerkId) -> CasinoDraftCardView {
    let card = draft_card(run, perk);
    let ingredient_icons = card
        .ingredients
        .iter()
        .map(|ingredient| perk_def(*ingredient).icon.to_string())
        .collect();
    let ingredient_names = card
        .ingredients
        .iter()
        .map(|ingredient| perk_def(*ingredient).name.to_string())
        .collect();
    CasinoDraftCardView {
        perk_id: perk.code().to_string(),
        name: card.name.to_string(),
        icon: card.icon.to_string(),
        description: card.description.to_string(),
        rarity: card.rarity.code().to_string(),
        rarity_label: card.rarity.label().to_string(),
        max_level: card.max_level,
        current_level: card.current_level,
        offered_level: card.offered_level,
        is_new: card.is_new,
        is_evolution: card.is_evolution,
        ingredients: card
            .ingredients
            .iter()
            .map(|ingredient| ingredient.code().to_string())
            .collect(),
        ingredient_icons,
        ingredient_names,
        level_summary: card.level_summary,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CasinoCalloutView {
    pub id: u32,
    pub minute: u8,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub perk_id: Option<String>,
    pub chips_delta: i32,
    pub intensity: String,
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
    pub combo: u32,
    pub combo_points: u32,
    pub peak_combo: u32,
    pub fever_minutes_left: u8,
    pub chips_earned_live: u32,
    pub callouts: Vec<CasinoCalloutView>,
    pub perks: Vec<CasinoPerkBadgeView>,
}

pub fn casino_live_overlay(
    run: &CasinoRun,
    match_setup: &CasinoMatchSetup,
    session: &sim_core::MatchSession,
) -> CasinoLiveView {
    let live = session.casino_live();
    let (combo, combo_points, peak_combo, fever_minutes_left, chips_earned_live, callouts) =
        match live {
            Some(live) => (
                live.combo_multiplier,
                live.combo_points,
                live.peak_combo_multiplier,
                live.fever_minutes_left,
                live.chips_earned,
                live.callouts
                    .iter()
                    .map(|callout| CasinoCalloutView {
                        id: callout.id,
                        minute: callout.minute,
                        kind: format!("{:?}", callout.kind).to_ascii_lowercase(),
                        title: callout.title.clone(),
                        subtitle: callout.subtitle.clone(),
                        perk_id: callout.perk_id.map(|perk| perk.code().to_string()),
                        chips_delta: callout.chips_delta,
                        intensity: match callout.intensity {
                            sim_core::casino::CalloutIntensity::Normal => "normal",
                            sim_core::casino::CalloutIntensity::Big => "big",
                            sim_core::casino::CalloutIntensity::Jackpot => "jackpot",
                        }
                        .to_string(),
                    })
                    .collect(),
            ),
            None => (1, 0, 1, 0, 0, Vec::new()),
        };
    let perks: Vec<CasinoPerkBadgeView> = run
        .perks
        .iter()
        .filter(|(_, level)| **level > 0)
        .map(|(perk, level)| perk_badge(*perk, *level))
        .collect();
    CasinoLiveView {
        match_number: match_setup.match_number,
        is_endless: match_setup.is_endless,
        is_boss: match_setup.is_boss,
        boss_title: match_setup.opponent_title.clone(),
        boss_gimmick: match_setup.boss_gimmick.clone(),
        hearts: run.hearts,
        chips: run.chips,
        combo,
        combo_points,
        peak_combo,
        fever_minutes_left,
        chips_earned_live,
        callouts,
        perks,
    }
}
