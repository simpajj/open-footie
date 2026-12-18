//! The isolated Casino run state machine.
//!
//! A run owns its squad, perks, hearts, Chips, match counter, draft offers,
//! pending Mystery Pack, and persistent Codex/Challenge bookkeeping. Nothing in
//! this module imports `career.rs`; it only talks to the match engine.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{AttributeDeltas, Attributes, Position, PositionGroup};
use crate::match_engine::{
    MatchConfig, MatchPlayer, MatchPlayerState, MatchReport, MatchTeam, PenaltyShootoutDetail,
    Tactics, TeamSide,
};
use crate::rng::SplitMix64;
use crate::PlayerId;

use super::archetypes::{
    archetype_def, archetype_unlocked, generate_starter_squad, StarterArchetype,
};
use super::challenges::{evaluate_challenges, has_free_shop_reroll, ChallengeId};
use super::engine::{CalloutIntensity, CasinoLiveState};
use super::opponent::{build_opponent, BossKind, OpponentSetup};
use super::perks::{
    max_level as perk_max_level, perk_def, perk_level_summary, perk_stats, perk_unlocked,
    ready_evolutions, CasinoMatchModifiers, PerkId, PerkRarity,
};

pub use super::opponent::BossKind as BossKindExport;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoPlayer {
    pub id: PlayerId,
    pub name: String,
    pub position: Position,
    pub attributes: Attributes,
    pub age: u8,
    /// Remaining condition, 0–100 (capped by `max_stamina`).
    pub stamina: f32,
    /// Effective stamina ceiling, 100 normally, reduced by Cursed Knees.
    pub max_stamina: f32,
    pub mutation_label: Option<String>,
}

impl CasinoPlayer {
    pub fn is_u21(&self) -> bool {
        self.age <= 21
    }

    pub fn overall(&self) -> u8 {
        self.attributes.position_ability(self.position)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPhase {
    PreMatch,
    PostMatch,
    AwaitingEndlessChoice,
    RunOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackTier {
    Bronze,
    Gold,
    Mythic,
}

impl PackTier {
    pub const ALL: [Self; 3] = [Self::Bronze, Self::Gold, Self::Mythic];

    pub fn code(self) -> &'static str {
        match self {
            Self::Bronze => "bronze",
            Self::Gold => "gold",
            Self::Mythic => "mythic",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "bronze" => Some(Self::Bronze),
            "gold" => Some(Self::Gold),
            "mythic" => Some(Self::Mythic),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Bronze => "Bronze Pack",
            Self::Gold => "Gold Pack",
            Self::Mythic => "Mythic Pack",
        }
    }

    pub fn cost(self) -> u32 {
        match self {
            Self::Bronze => 150,
            Self::Gold => 350,
            Self::Mythic => 700,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingPack {
    pub tier: PackTier,
    pub players: Vec<CasinoPlayer>,
}

/// Preview of exactly what signing a pack player will do to the squad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackReplacementPreview {
    pub fills_bench: bool,
    pub replaces_player_id: Option<PlayerId>,
    pub replaces_name: Option<String>,
    pub replaces_position: Option<Position>,
    pub replaces_overall: Option<u8>,
    pub replaces_is_starter: bool,
    pub new_overall: u8,
    pub overall_delta: i16,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayoutBreakdown {
    pub base_win_bonus: u32,
    pub goals_bonus: u32,
    pub clean_sheet_bonus: u32,
    pub boss_bonus: u32,
    pub combo_bonus: u32,
    pub live_chips: u32,
    pub high_roller_bonus: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoMatchSummary {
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
    pub shootout_detail: Option<PenaltyShootoutDetail>,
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
    pub proc_counts: BTreeMap<PerkId, u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MutationOutcome {
    PlusFive,
    StatClone,
    RoleFlip,
    Supercharge,
    CursedKnees,
}

impl MutationOutcome {
    pub fn code(self) -> &'static str {
        match self {
            Self::PlusFive => "plus_five",
            Self::StatClone => "stat_clone",
            Self::RoleFlip => "role_flip",
            Self::Supercharge => "supercharge",
            Self::CursedKnees => "cursed_knees",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::PlusFive => "+5 Random Attribute",
            Self::StatClone => "Stat Clone",
            Self::RoleFlip => "Role Flip",
            Self::Supercharge => "Supercharge",
            Self::CursedKnees => "Cursed Knees",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AttributeChange {
    pub attribute: String,
    pub before: u8,
    pub after: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MutationResult {
    pub player_id: PlayerId,
    pub player_name: String,
    pub outcome: MutationOutcome,
    pub title: String,
    pub detail: String,
    pub changes: Vec<AttributeChange>,
    pub cost: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CasinoLifetimeStats {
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
    pub max_goals_by_player: u32,
    pub max_user_goals_in_match: u32,
    pub max_yellow_cards_in_win: u32,
    pub best_clean_sheets_in_run: u32,
    pub evolutions_forged: u32,
    pub wins_after_trailing_two: u32,
    pub bosses_beaten: BTreeSet<u32>,
    pub total_fever_triggers: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CasinoHallOfFameEntry {
    pub score: u32,
    pub archetype: StarterArchetype,
    pub matches_won: u32,
    pub match_number: u32,
    pub endless_reached: u32,
    pub chips: u32,
    pub evolutions: u32,
    pub hearts_left: u8,
    pub cleared_15: bool,
    pub crown: bool,
    pub seed: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoMeta {
    pub discovered_perks: BTreeSet<PerkId>,
    pub completed_challenges: BTreeSet<ChallengeId>,
    pub unlocked_archetypes: BTreeSet<StarterArchetype>,
    pub lifetime_stats: CasinoLifetimeStats,
    pub hall_of_fame: Vec<CasinoHallOfFameEntry>,
}

impl Default for CasinoMeta {
    fn default() -> Self {
        let mut unlocked_archetypes = BTreeSet::new();
        for archetype in super::archetypes::default_archetypes() {
            unlocked_archetypes.insert(archetype);
        }
        Self {
            discovered_perks: BTreeSet::new(),
            completed_challenges: BTreeSet::new(),
            unlocked_archetypes,
            lifetime_stats: CasinoLifetimeStats::default(),
            hall_of_fame: Vec::new(),
        }
    }
}

impl CasinoMeta {
    /// Ensure default archetypes are present even on older payloads.
    pub fn normalize(&mut self) {
        for archetype in super::archetypes::default_archetypes() {
            self.unlocked_archetypes.insert(archetype);
        }
        for challenge in &self.completed_challenges {
            let def = super::challenges::challenge_def(*challenge);
            if let Some(archetype) = def.unlock_archetype {
                self.unlocked_archetypes.insert(archetype);
            }
        }
    }

    pub fn archetype_available(&self, archetype: StarterArchetype) -> bool {
        archetype_unlocked(archetype, &self.completed_challenges)
            || self.unlocked_archetypes.contains(&archetype)
    }

    pub fn free_shop_rerolls(&self) -> u8 {
        u8::from(has_free_shop_reroll(&self.completed_challenges))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoRun {
    pub seed: u64,
    rng_counter: u64,
    pub archetype: StarterArchetype,
    pub hearts: u8,
    pub chips: u32,
    pub max_chips_held: u32,
    /// Match about to be played (1..=15, then 16+ in Endless Mode).
    pub match_number: u32,
    pub matches_played: u32,
    pub wins: u32,
    pub phase: RunPhase,
    pub squad: Vec<CasinoPlayer>,
    pub starters: Vec<PlayerId>,
    pub tactics: Tactics,
    pub perks: BTreeMap<PerkId, u8>,
    pub draft_offers: Vec<PerkId>,
    pub draft_picked: bool,
    pub pending_pack: Option<PendingPack>,
    pub free_rerolls_left: u8,
    pub rerolls_used_this_shop: u32,
    pub last_payout: Option<PayoutBreakdown>,
    pub last_match: Option<CasinoMatchSummary>,
    pub last_mutation: Option<MutationResult>,
    pub last_challenges_completed: Vec<ChallengeId>,
    pub next_player_id: PlayerId,
    pub clean_sheets_run: u32,
    pub evolutions_forged: u32,
    pub peak_combo_run: u32,
    pub total_fever_triggers: u32,
    pub chips_earned: u32,
    pub chips_spent: u32,
    pub proc_totals: BTreeMap<PerkId, u32>,
    pub cleared_15: bool,
    pub endless_reached: u32,
}

impl CasinoRun {
    pub fn is_endless(&self) -> bool {
        self.match_number > 15
    }

    pub fn is_boss_match(&self) -> bool {
        self.match_number >= 5 && self.match_number % 5 == 0
    }

    pub fn match_label(&self) -> String {
        if self.match_number > 15 {
            format!("Endless #{}", self.match_number - 15)
        } else {
            format!("Match {} / 15", self.match_number)
        }
    }

    pub fn current_opponent(&self) -> OpponentSetup {
        build_opponent(self.seed, self.match_number)
    }

    fn rng(&mut self) -> SplitMix64 {
        self.rng_counter = self.rng_counter.wrapping_add(1);
        let seed = self.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ self.rng_counter.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ 0x94D0_49BB_1331_11EB;
        SplitMix64::new(seed)
    }

    pub fn player(&self, id: PlayerId) -> Option<&CasinoPlayer> {
        self.squad.iter().find(|player| player.id == id)
    }

    pub fn match_setup(&self) -> Result<CasinoMatchSetup, String> {
        let opponent = self.current_opponent();
        let modifiers = CasinoMatchModifiers::from_run(
            self,
            opponent.boss_kind,
            opponent.boss_gimmick.clone(),
            opponent.start_goal_advantage,
            opponent.keeper_boost,
            opponent.counter_bonus,
        );
        let home_team = self.build_user_team()?;
        let match_seed = self
            .seed
            .wrapping_add(u64::from(self.match_number).wrapping_mul(0xD1B5_4A32_D192_ED03));
        let config = MatchConfig::new(match_seed, home_team, opponent.team.clone())
            .with_casino(Some(modifiers.clone()));
        let arch = archetype_def(self.archetype);
        let (away_primary, away_secondary) = away_palette(self.match_number, opponent.boss_kind);
        Ok(CasinoMatchSetup {
            match_number: self.match_number,
            is_endless: self.is_endless(),
            is_boss: opponent.boss_kind.is_some(),
            opponent_name: opponent.name.clone(),
            opponent_short: opponent.short_name.clone(),
            opponent_title: opponent.boss_title.clone(),
            boss_gimmick: opponent.boss_gimmick.clone(),
            opponent_rating: opponent.rating,
            home_name: arch.name.to_string(),
            home_short: home_short(self.archetype).to_string(),
            away_name: opponent.name,
            away_short: opponent.short_name,
            home_primary: arch.primary_color.to_string(),
            home_secondary: arch.secondary_color.to_string(),
            away_primary,
            away_secondary,
            config,
        })
    }

    pub fn build_user_team(&self) -> Result<MatchTeam, String> {
        let players: Vec<MatchPlayer> = self
            .squad
            .iter()
            .map(|player| MatchPlayer {
                id: player.id,
                name: player.name.clone(),
                position: player.position,
                secondary_positions: Vec::new(),
                attributes: player.attributes,
                form: 10,
                morale: 14,
                fitness: player.stamina.clamp(1.0, 100.0).round().clamp(1.0, 100.0) as u8,
                injury_proneness: 10,
                traits: Vec::new(),
            })
            .collect();
        let starters = if self.valid_lineup(&self.starters) {
            self.starters.clone()
        } else {
            auto_starters(&self.squad, self.tactics)
        };
        MatchTeam::new(
            1,
            archetype_def(self.archetype).name.to_string(),
            self.tactics,
            players,
            starters,
        )
        .map_err(|error| error.to_string())
    }

    pub fn valid_lineup(&self, lineup: &[PlayerId]) -> bool {
        if lineup.len() != 11 {
            return false;
        }
        let unique: BTreeSet<PlayerId> = lineup.iter().copied().collect();
        unique.len() == 11 && lineup.iter().all(|id| self.player(*id).is_some())
    }

    /// Change pre-match tactics or lineup.
    pub fn update_lineup_tactics(
        &mut self,
        tactics: Option<Tactics>,
        lineup: Option<Vec<PlayerId>>,
    ) -> Result<(), String> {
        if self.phase != RunPhase::PreMatch {
            return Err("lineup changes are only allowed before kick-off".to_string());
        }
        let mut formation_changed = false;
        if let Some(next) = tactics {
            if let Some(provided) = lineup {
                if !self.valid_lineup(&provided) {
                    return Err("starting XI must contain 11 unique squad players".to_string());
                }
                self.starters = provided;
            } else if next.formation != self.tactics.formation {
                formation_changed = true;
            }
            self.tactics = next;
        } else if let Some(provided) = lineup {
            if !self.valid_lineup(&provided) {
                return Err("starting XI must contain 11 unique squad players".to_string());
            }
            self.starters = provided;
        }
        if formation_changed {
            self.starters = auto_starters(&self.squad, self.tactics);
        }
        // Refresh the exact 11-player order for the formation slots.
        if !self.valid_lineup(&self.starters) {
            self.starters = auto_starters(&self.squad, self.tactics);
        }
        Ok(())
    }

    fn ensure_shop_open(&self) -> Result<(), String> {
        if self.phase != RunPhase::PostMatch {
            return Err("the Casino Shop is only open after a match".to_string());
        }
        if !self.draft_picked {
            return Err("pick your Level-Up Draft perk first".to_string());
        }
        Ok(())
    }

    pub fn shop_reroll_quote(&self) -> (bool, u32) {
        if self.free_rerolls_left > 0 {
            (true, 0)
        } else {
            (false, 100 + 80 * self.rerolls_used_this_shop)
        }
    }

    pub fn reroll_draft(&mut self, meta: &mut CasinoMeta) -> Result<(), String> {
        if self.phase != RunPhase::PostMatch {
            return Err("there is no shop open".to_string());
        }
        if self.draft_picked {
            return Err(
                "draft already picked; reroll is only available while choosing".to_string(),
            );
        }
        let (free, cost) = self.shop_reroll_quote();
        if !free {
            if self.chips < cost {
                return Err(format!("not enough Chips for a reroll ({cost} needed)"));
            }
            self.chips -= cost;
            self.chips_spent = self.chips_spent.saturating_add(cost);
        } else {
            self.free_rerolls_left -= 1;
        }
        self.rerolls_used_this_shop += 1;
        self.draft_offers.clear();
        self.generate_draft_offers(meta);
        Ok(())
    }

    pub fn pick_draft_perk(
        &mut self,
        meta: &mut CasinoMeta,
        perk_id: PerkId,
    ) -> Result<Vec<ChallengeId>, String> {
        if self.phase != RunPhase::PostMatch || self.draft_picked {
            return Err("no draft offer is pending".to_string());
        }
        if !self.draft_offers.contains(&perk_id) {
            return Err("that perk is not in the current draft".to_string());
        }
        let def = perk_def(perk_id);
        if def.max_level > 1 && !perk_unlocked(perk_id, &meta.completed_challenges) {
            return Err(format!("{} is still locked by a challenge", def.name));
        }
        if perk_id.is_evolved() {
            let recipe = super::perks::recipe_for_evolved(perk_id)
                .ok_or_else(|| "unknown evolution recipe".to_string())?;
            let core_level = self.perks.get(&recipe.core).copied().unwrap_or(0);
            let catalyst_level = self.perks.get(&recipe.catalyst).copied().unwrap_or(0);
            if core_level < 5 || catalyst_level < 1 {
                return Err("evolution requirements are not met".to_string());
            }
            self.perks.remove(&recipe.core);
            self.perks.remove(&recipe.catalyst);
            self.perks.insert(perk_id, 1);
            self.evolutions_forged += 1;
            meta.lifetime_stats.evolutions_forged += 1;
        } else {
            let level = self.perks.get(&perk_id).copied().unwrap_or(0);
            if level >= def.max_level {
                return Err(format!("{} is already at max level", def.name));
            }
            self.perks.insert(perk_id, level + 1);
        }
        meta.discovered_perks.insert(perk_id);
        self.draft_offers.clear();
        self.draft_picked = true;
        let newly = evaluate_challenges(meta, Some(self));
        for challenge in &newly {
            if !self.last_challenges_completed.contains(challenge) {
                self.last_challenges_completed.push(*challenge);
            }
        }
        Ok(newly)
    }

    /// Generate 3 draft offers weighted toward upgrades, evolution partners,
    /// and ready evolutions (ready evolutions are always guaranteed a slot).
    pub fn generate_draft_offers(&mut self, meta: &mut CasinoMeta) {
        self.draft_offers.clear();
        let ready = ready_evolutions(&self.perks);
        let mut candidates: Vec<(PerkId, f32)> = Vec::new();
        for id in PerkId::ALL {
            if id.is_evolved() {
                continue;
            }
            if !perk_unlocked(id, &meta.completed_challenges) {
                continue;
            }
            // If the evolution is already forged, its base components retire.
            if let Some(recipe) = super::perks::evolution_for_base(id) {
                if self.perks.contains_key(&recipe.evolved) {
                    continue;
                }
            }
            let level = self.perks.get(&id).copied().unwrap_or(0);
            if level >= perk_max_level(id) {
                continue;
            }
            let weight = if level > 0 {
                if level == 4
                    && super::perks::evolution_partner(id)
                        .is_some_and(|partner| self.perks.contains_key(&partner))
                {
                    9.0
                } else {
                    4.0 + level as f32 * 0.3
                }
            } else {
                let partner_owned = super::perks::evolution_partner(id)
                    .is_some_and(|partner| self.perks.contains_key(&partner));
                if partner_owned {
                    3.5
                } else {
                    2.0
                }
            };
            // Prefer missing evolution partners when a core/partner is level 5.
            let catalyst_ready = super::perks::evolution_for_base(id).is_some_and(|recipe| {
                let partner = if recipe.core == id {
                    recipe.catalyst
                } else {
                    recipe.core
                };
                self.perks.get(&partner).copied().unwrap_or(0) >= 5
            });
            let weight = if catalyst_ready && level == 0 {
                weight + 3.0
            } else {
                weight
            };
            candidates.push((id, weight));
        }
        let mut offers = Vec::new();
        if let Some(evolution) = ready.first() {
            offers.push(evolution.evolved);
        }
        // Weighted sampling without replacement.
        let mut rng = self.rng();
        while offers.len() < 3 && !candidates.is_empty() {
            let total: f32 = candidates.iter().map(|(_, weight)| *weight).sum();
            if total <= 0.0 {
                break;
            }
            let mut roll = rng.next_f32() * total;
            let mut chosen = 0usize;
            for (index, (_, weight)) in candidates.iter().enumerate() {
                if roll < *weight {
                    chosen = index;
                    break;
                }
                roll -= *weight;
            }
            let (id, _) = candidates.remove(chosen);
            if !offers.contains(&id) {
                offers.push(id);
            }
        }
        for id in &offers {
            meta.discovered_perks.insert(*id);
        }
        self.draft_offers = offers;
        if self.draft_offers.is_empty() {
            self.draft_picked = true;
        }
    }

    pub fn buy_pack(&mut self, meta: &mut CasinoMeta, tier: PackTier) -> Result<(), String> {
        self.ensure_shop_open()?;
        if self.pending_pack.is_some() {
            return Err("choose a player from the open pack first".to_string());
        }
        let cost = tier.cost();
        if self.chips < cost {
            return Err(format!(
                "not enough Chips for {} ({cost} needed)",
                tier.name()
            ));
        }
        self.chips -= cost;
        self.chips_spent = self.chips_spent.saturating_add(cost);
        let mut rng = self.rng();
        let players =
            generate_pack_players(&mut rng, tier, self.match_number, &mut self.next_player_id);
        self.pending_pack = Some(PendingPack { tier, players });
        let _ = meta;
        Ok(())
    }

    pub fn pick_pack_player(&mut self, index: usize) -> Result<CasinoPlayer, String> {
        if self.phase != RunPhase::PostMatch {
            return Err("no shop is open".to_string());
        }
        let pack = self
            .pending_pack
            .take()
            .ok_or_else(|| "no Mystery Pack is waiting".to_string())?;
        let chosen = pack
            .players
            .get(index)
            .cloned()
            .ok_or_else(|| "invalid pack player index".to_string())?;
        self.add_or_replace_player(chosen.clone());
        Ok(chosen)
    }

    /// Index that `add_or_replace_player` will replace for this incoming
    /// player, using the exact same role -> group -> anywhere fallback order.
    fn replacement_target_index(&self, player: &CasinoPlayer) -> Option<usize> {
        let mut weakest: Option<(usize, u8)> = None;
        for (index, existing) in self.squad.iter().enumerate() {
            if existing.position == player.position {
                let ability = existing.overall();
                if weakest.is_none_or(|(_, best)| ability < best) {
                    weakest = Some((index, ability));
                }
            }
        }
        if weakest.is_none() {
            for (index, existing) in self.squad.iter().enumerate() {
                if existing.position.group() != player.position.group() {
                    continue;
                }
                let ability = existing.overall();
                if weakest.is_none_or(|(_, best)| ability < best) {
                    weakest = Some((index, ability));
                }
            }
        }
        if weakest.is_none() {
            for (index, existing) in self.squad.iter().enumerate() {
                let ability = existing.overall();
                if weakest.is_none_or(|(_, best)| ability < best) {
                    weakest = Some((index, ability));
                }
            }
        }
        weakest.map(|(index, _)| index)
    }

    /// Compute the exact replacement preview for a candidate pack player.
    pub fn replacement_preview_for(&self, player: &CasinoPlayer) -> PackReplacementPreview {
        let new_overall = player.overall();
        if self.squad.len() < 18 {
            return PackReplacementPreview {
                fills_bench: true,
                replaces_player_id: None,
                replaces_name: None,
                replaces_position: None,
                replaces_overall: None,
                replaces_is_starter: false,
                new_overall,
                overall_delta: 0,
            };
        }
        let Some(index) = self.replacement_target_index(player) else {
            return PackReplacementPreview {
                fills_bench: true,
                replaces_player_id: None,
                replaces_name: None,
                replaces_position: None,
                replaces_overall: None,
                replaces_is_starter: false,
                new_overall,
                overall_delta: 0,
            };
        };
        let existing = &self.squad[index];
        let old_overall = existing.overall();
        PackReplacementPreview {
            fills_bench: false,
            replaces_player_id: Some(existing.id),
            replaces_name: Some(existing.name.clone()),
            replaces_position: Some(existing.position),
            replaces_overall: Some(old_overall),
            replaces_is_starter: self.starters.contains(&existing.id),
            new_overall,
            overall_delta: i16::from(new_overall) - i16::from(old_overall),
        }
    }

    fn add_or_replace_player(&mut self, player: CasinoPlayer) {
        if self.squad.len() < 18 {
            self.squad.push(player);
            return;
        }
        let Some(index) = self.replacement_target_index(&player) else {
            return;
        };
        let old_id = self.squad[index].id;
        self.squad[index] = player.clone();
        if let Some(slot) = self.starters.iter().position(|id| *id == old_id) {
            self.starters[slot] = player.id;
        }
        if !self.valid_lineup(&self.starters) {
            self.starters = auto_starters(&self.squad, self.tactics);
        }
    }

    pub fn spin_mutation(
        &mut self,
        meta: &mut CasinoMeta,
        player_id: PlayerId,
    ) -> Result<MutationResult, String> {
        self.ensure_shop_open()?;
        const COST: u32 = 100;
        if self.chips < COST {
            return Err(format!(
                "not enough Chips for the Mutation Wheel ({COST} needed)"
            ));
        }
        let player_index = self
            .squad
            .iter()
            .position(|player| player.id == player_id)
            .ok_or_else(|| "player is not in the squad".to_string())?;
        let team_max = team_attribute_max(&self.squad);
        self.chips -= COST;
        self.chips_spent = self.chips_spent.saturating_add(COST);
        let mut rng = self.rng();
        let roll = rng.next_f32();
        let (outcome, changes, detail) = if roll < 0.30 {
            let attr = rng.range_usize(0, 14);
            let before = get_attribute(&self.squad[player_index].attributes, attr);
            let after = (before + 5).min(20);
            let mut attrs = self.squad[player_index].attributes;
            set_attribute(&mut attrs, attr, after);
            self.squad[player_index].attributes = attrs;
            (
                MutationOutcome::PlusFive,
                vec![AttributeChange {
                    attribute: attribute_name(attr).to_string(),
                    before,
                    after,
                }],
                format!("{} gained +5 {}", attribute_name(attr), "")
                    .trim_end()
                    .to_string(),
            )
        } else if roll < 0.50 {
            let current = self.squad[player_index].attributes;
            let mut best_attr = 0usize;
            let mut best_gap = i32::MIN;
            for attr in 0..15 {
                let gap = i32::from(team_max[attr]) - i32::from(get_attribute(&current, attr));
                if gap > best_gap {
                    best_gap = gap;
                    best_attr = attr;
                }
            }
            if best_gap <= 0 {
                best_attr = rng.range_usize(0, 14);
            }
            let before = get_attribute(&current, best_attr);
            let after = team_max[best_attr].max(before);
            let mut attrs = current;
            set_attribute(&mut attrs, best_attr, after);
            self.squad[player_index].attributes = attrs;
            (
                MutationOutcome::StatClone,
                vec![AttributeChange {
                    attribute: attribute_name(best_attr).to_string(),
                    before,
                    after,
                }],
                format!(
                    "Cloned the squad's highest {} ({}) onto {}",
                    attribute_name(best_attr),
                    after,
                    self.squad[player_index].name
                ),
            )
        } else if roll < 0.70 {
            let pairs: [(usize, usize); 5] = [
                (3, 0),   // tackling <-> finishing
                (4, 2),   // marking <-> dribbling
                (1, 5),   // passing <-> crossing
                (12, 14), // pace <-> strength
                (9, 7),   // composure <-> decisions
            ];
            let pair = pairs[rng.range_usize(0, pairs.len() - 1)];
            let current = self.squad[player_index].attributes;
            let first_before = get_attribute(&current, pair.0);
            let second_before = get_attribute(&current, pair.1);
            let mut attrs = current;
            set_attribute(&mut attrs, pair.0, second_before);
            set_attribute(&mut attrs, pair.1, first_before);
            self.squad[player_index].attributes = attrs;
            (
                MutationOutcome::RoleFlip,
                vec![
                    AttributeChange {
                        attribute: attribute_name(pair.0).to_string(),
                        before: first_before,
                        after: second_before,
                    },
                    AttributeChange {
                        attribute: attribute_name(pair.1).to_string(),
                        before: second_before,
                        after: first_before,
                    },
                ],
                format!(
                    "Swapped {} and {}",
                    attribute_name(pair.0),
                    attribute_name(pair.1)
                ),
            )
        } else if roll < 0.88 {
            let current = self.squad[player_index].attributes;
            let mut attrs = current;
            let mut changes = Vec::new();
            for attr in 0..15 {
                let before = get_attribute(&current, attr);
                let after = (before + 3).min(20);
                if after != before {
                    changes.push(AttributeChange {
                        attribute: attribute_name(attr).to_string(),
                        before,
                        after,
                    });
                }
                set_attribute(&mut attrs, attr, after);
            }
            self.squad[player_index].attributes = attrs;
            (
                MutationOutcome::Supercharge,
                changes,
                format!(
                    "Supercharged {} (+3 all attributes)",
                    self.squad[player_index].name
                ),
            )
        } else {
            let before = self.squad[player_index].max_stamina;
            let after = (before * 0.9).max(50.0);
            self.squad[player_index].max_stamina = after;
            self.squad[player_index].stamina = self.squad[player_index].stamina.min(after);
            (
                MutationOutcome::CursedKnees,
                Vec::new(),
                format!("Cursed Knees: max stamina {:.0}% -> {:.0}%", before, after),
            )
        };
        let player_name = self.squad[player_index].name.clone();
        self.squad[player_index].mutation_label = Some(outcome.name().to_string());
        let result = MutationResult {
            player_id,
            player_name,
            outcome,
            title: format!("🎡 {}", outcome.name()),
            detail,
            changes,
            cost: COST,
        };
        self.last_mutation = Some(result.clone());
        let _ = meta;
        Ok(result)
    }

    pub fn buy_tonic(&mut self, meta: &mut CasinoMeta, tonic: TonicKind) -> Result<(), String> {
        self.ensure_shop_open()?;
        let cost = tonic.cost();
        if self.chips < cost {
            return Err(format!(
                "not enough Chips for {} ({cost} needed)",
                tonic.name()
            ));
        }
        match tonic {
            TonicKind::Stamina => {
                for player in &mut self.squad {
                    player.stamina = player.max_stamina;
                }
            }
            TonicKind::Heart => {
                if self.hearts >= 3 {
                    return Err("already at full Hearts (3)".to_string());
                }
                self.hearts += 1;
            }
        }
        self.chips -= cost;
        self.chips_spent = self.chips_spent.saturating_add(cost);
        let _ = meta;
        Ok(())
    }

    /// Bank the 15-match Gauntlet victory, record it to the Hall of Fame, and end.
    pub fn bank_and_end(&mut self, meta: &mut CasinoMeta) -> Result<(), String> {
        if self.phase != RunPhase::AwaitingEndlessChoice {
            return Err("there is no Gauntlet victory waiting to be banked".to_string());
        }
        self.phase = RunPhase::RunOver;
        self.draft_offers.clear();
        self.draft_picked = true;
        self.pending_pack = None;
        record_hall_of_fame(meta, self);
        evaluate_challenges(meta, Some(self));
        Ok(())
    }

    /// Accept the Gauntlet victory and continue into the Match 15 draft/shop
    /// before Endless #1 (Match 16+).
    pub fn enter_endless(&mut self, meta: &mut CasinoMeta) -> Result<(), String> {
        if self.phase != RunPhase::AwaitingEndlessChoice {
            return Err("there is no Gauntlet victory waiting for an Endless choice".to_string());
        }
        self.phase = RunPhase::PostMatch;
        self.draft_picked = false;
        self.pending_pack = None;
        self.rerolls_used_this_shop = 0;
        self.free_rerolls_left = meta.free_shop_rerolls();
        self.last_mutation = None;
        if self.draft_offers.is_empty() {
            self.generate_draft_offers(meta);
        }
        Ok(())
    }

    pub fn advance_next_match(&mut self, meta: &mut CasinoMeta) -> Result<(), String> {
        if self.phase != RunPhase::PostMatch {
            return Err("no post-match shop is open".to_string());
        }
        if !self.draft_picked {
            return Err("pick your Level-Up Draft perk first".to_string());
        }
        if self.pending_pack.is_some() {
            return Err("choose a player from the open Mystery Pack first".to_string());
        }
        if self.match_number >= 15 && self.cleared_15 && self.hearts == 0 {
            return Err("the run is over".to_string());
        }
        if self.hearts == 0 {
            return Err("the run is over".to_string());
        }
        for player in &mut self.squad {
            player.stamina = (player.stamina + 15.0).min(player.max_stamina);
        }
        self.match_number += 1;
        self.phase = RunPhase::PreMatch;
        self.draft_offers.clear();
        self.draft_picked = false;
        self.pending_pack = None;
        self.rerolls_used_this_shop = 0;
        self.free_rerolls_left = 0;
        self.last_mutation = None;
        self.last_challenges_completed.clear();
        let _ = meta;
        Ok(())
    }

    pub fn finish_match(
        &mut self,
        meta: &mut CasinoMeta,
        report: &MatchReport,
        live: Option<&CasinoLiveState>,
        final_states: Option<&[MatchPlayerState]>,
    ) -> FinishOutcome {
        let opponent = build_opponent(self.seed, self.match_number);
        let user_side = TeamSide::Home;
        let user_goals = report.home_goals;
        let opponent_goals = report.away_goals;
        let winner = report.winner().unwrap_or(TeamSide::Away);
        let won = winner == user_side;
        let clean_sheet = opponent_goals == 0;
        let peak_combo = live.map_or(1, |state| state.peak_combo_multiplier.max(1));
        let fever_triggers = live.map_or(0, |state| state.fever_triggers);
        let live_chips = live.map_or(0, |state| state.chips_earned);
        let max_user_deficit = live.map_or(0, |state| state.max_user_deficit);
        let user_yellow_cards = report.stats.home.yellow_cards.min(u16::from(u8::MAX)) as u8;

        let mut scorer_tally: BTreeMap<PlayerId, u8> = BTreeMap::new();
        for event in &report.events {
            if let crate::MatchEvent::Goal { ctx, scorer, .. } = event {
                if ctx.side == Some(user_side) {
                    *scorer_tally.entry(*scorer).or_insert(0) += 1;
                }
            }
        }
        let (top_scorer_id, top_scorer_goals) = scorer_tally
            .iter()
            .max_by(|(first_id, first), (second_id, second)| {
                first.cmp(second).then_with(|| second_id.cmp(first_id))
            })
            .map(|(id, goals)| (*id, *goals))
            .unwrap_or((0, 0));
        let top_scorer_name = self
            .player(top_scorer_id)
            .map(|player| player.name.clone())
            .unwrap_or_else(|| "Nobody".to_string());

        // Build proc counts from the live match plus run-level guarantees.
        let mut proc_counts = live.map_or(BTreeMap::new(), |state| state.proc_counts.clone());
        let stats = {
            let mut aggregated = super::perks::PerkStats::default();
            for (&id, &level) in &self.perks {
                if level > 0 {
                    aggregated.merge(&perk_stats(id, level));
                }
            }
            aggregated
        };
        if self.perks.contains_key(&PerkId::HighRoller) {
            proc_counts.entry(PerkId::HighRoller).or_insert(0);
        }
        if self.perks.contains_key(&PerkId::TwelfthMan) {
            *proc_counts.entry(PerkId::TwelfthMan).or_insert(0) =
                (*proc_counts.get(&PerkId::TwelfthMan).unwrap_or(&0)).max(1);
        }
        if self.perks.contains_key(&PerkId::LastMinuteDrama) {
            *proc_counts.entry(PerkId::LastMinuteDrama).or_insert(0) =
                (*proc_counts.get(&PerkId::LastMinuteDrama).unwrap_or(&0)).max(1);
        }
        if self.perks.contains_key(&PerkId::UnderdogGrit) && max_user_deficit >= 1 {
            *proc_counts.entry(PerkId::UnderdogGrit).or_insert(0) =
                (*proc_counts.get(&PerkId::UnderdogGrit).unwrap_or(&0)).max(1);
        }
        if self.perks.contains_key(&PerkId::CleanSheetVault) && clean_sheet {
            *proc_counts.entry(PerkId::CleanSheetVault).or_insert(0) += 1;
        }
        if self.perks.contains_key(&PerkId::YouthSurge) {
            let any_u21 = self
                .starters
                .iter()
                .any(|id| self.player(*id).is_some_and(|player| player.is_u21()));
            if any_u21 {
                *proc_counts.entry(PerkId::YouthSurge).or_insert(0) =
                    (*proc_counts.get(&PerkId::YouthSurge).unwrap_or(&0)).max(1);
            }
        }
        if self.perks.contains_key(&PerkId::GlassCannon) && user_goals > 0 {
            *proc_counts.entry(PerkId::GlassCannon).or_insert(0) =
                (*proc_counts.get(&PerkId::GlassCannon).unwrap_or(&0)).max(1);
        }
        if self.perks.contains_key(&PerkId::GoldenTouch) && user_goals > 0 {
            *proc_counts.entry(PerkId::GoldenTouch).or_insert(0) =
                (*proc_counts.get(&PerkId::GoldenTouch).unwrap_or(&0)).max(1);
        }
        for (&id, count) in &proc_counts {
            *self.proc_totals.entry(id).or_insert(0) += *count;
        }

        // Update squad condition from the live session.
        if let Some(states) = final_states {
            for player in &mut self.squad {
                if let Some(state) = states.iter().find(|state| state.player_id == player.id) {
                    player.stamina = state.stamina.clamp(0.0, player.max_stamina);
                }
            }
        } else {
            let average = report.stats.home.average_stamina_end;
            for player in &mut self.squad {
                if self.starters.contains(&player.id) {
                    player.stamina = average.clamp(0.0, player.max_stamina);
                }
            }
        }

        // Payout.
        let raw_base = if won { 150 } else { 0 };
        let goals_bonus = u32::from(user_goals) * 25;
        let clean_sheet_bonus = if clean_sheet {
            100 + stats.clean_sheet_bonus_chips
        } else {
            0
        };
        let boss_bonus = if opponent.boss_kind.is_some() && won {
            250 + self.match_number.saturating_sub(5) * 10
        } else {
            0
        };
        let combo_bonus = peak_combo * 25;
        let raw_total = raw_base + goals_bonus + clean_sheet_bonus + boss_bonus + combo_bonus;
        let high_roller_bonus = ((raw_total as f32) * (stats.chip_multiplier - 1.0))
            .round()
            .max(0.0) as u32;
        let total = live_chips + raw_total + high_roller_bonus;
        let payout = PayoutBreakdown {
            base_win_bonus: raw_base,
            goals_bonus,
            clean_sheet_bonus,
            boss_bonus,
            combo_bonus,
            live_chips,
            high_roller_bonus,
            total,
        };
        self.chips = self.chips.saturating_add(total);
        self.chips_earned = self.chips_earned.saturating_add(total);
        self.max_chips_held = self.max_chips_held.max(self.chips);
        meta.lifetime_stats.chips_earned = meta
            .lifetime_stats
            .chips_earned
            .saturating_add(u64::from(total));

        // Run / lifetime counters.
        self.matches_played += 1;
        if won {
            self.wins += 1;
        } else {
            self.hearts = self.hearts.saturating_sub(1);
        }
        if clean_sheet {
            self.clean_sheets_run += 1;
        }
        self.peak_combo_run = self.peak_combo_run.max(peak_combo);
        self.total_fever_triggers = self.total_fever_triggers.saturating_add(fever_triggers);
        if self.match_number > 15 {
            self.endless_reached = self.endless_reached.max(self.match_number);
            meta.lifetime_stats.best_endless_match = meta
                .lifetime_stats
                .best_endless_match
                .max(self.match_number);
        }
        if won && opponent.boss_kind.is_some() {
            meta.lifetime_stats.bosses_beaten.insert(self.match_number);
        }
        if won && self.match_number == 15 {
            self.cleared_15 = true;
        }
        meta.lifetime_stats.matches_played += 1;
        if won {
            meta.lifetime_stats.match_wins += 1;
        }
        meta.lifetime_stats.goals_scored += u64::from(user_goals);
        meta.lifetime_stats.best_peak_combo = meta.lifetime_stats.best_peak_combo.max(peak_combo);
        meta.lifetime_stats.max_goals_by_player = meta
            .lifetime_stats
            .max_goals_by_player
            .max(u32::from(top_scorer_goals));
        meta.lifetime_stats.max_user_goals_in_match = meta
            .lifetime_stats
            .max_user_goals_in_match
            .max(u32::from(user_goals));
        if won {
            meta.lifetime_stats.max_yellow_cards_in_win = meta
                .lifetime_stats
                .max_yellow_cards_in_win
                .max(u32::from(user_yellow_cards));
        }
        meta.lifetime_stats.best_clean_sheets_in_run = meta
            .lifetime_stats
            .best_clean_sheets_in_run
            .max(self.clean_sheets_run);
        meta.lifetime_stats.best_chips_held =
            meta.lifetime_stats.best_chips_held.max(self.max_chips_held);
        meta.lifetime_stats.evolutions_forged = meta
            .lifetime_stats
            .evolutions_forged
            .max(self.evolutions_forged);
        if won && max_user_deficit >= 2 {
            meta.lifetime_stats.wins_after_trailing_two += 1;
        }
        meta.lifetime_stats.total_fever_triggers = meta
            .lifetime_stats
            .total_fever_triggers
            .saturating_add(u64::from(fever_triggers));

        let summary = CasinoMatchSummary {
            match_number: self.match_number,
            is_endless: self.match_number > 15,
            is_boss: opponent.boss_kind.is_some(),
            opponent_name: opponent.name.clone(),
            boss_title: opponent.boss_title.clone(),
            home_goals: user_goals,
            away_goals: opponent_goals,
            won,
            shootout_home: report
                .shootout
                .as_ref()
                .map(|shootout| shootout.home_penalties),
            shootout_away: report
                .shootout
                .as_ref()
                .map(|shootout| shootout.away_penalties),
            shootout_detail: report
                .shootout
                .as_ref()
                .and_then(|shootout| shootout.detail.clone()),
            user_yellow_cards,
            user_goals,
            opponent_goals,
            clean_sheet,
            peak_combo,
            fever_triggers,
            chips_earned_live: live_chips,
            max_user_deficit,
            top_scorer_name,
            top_scorer_goals,
            proc_counts: proc_counts.clone(),
        };
        self.last_match = Some(summary);
        self.last_payout = Some(payout.clone());

        let final_boss_victory = won && self.match_number == 15;
        if self.hearts == 0 {
            self.phase = RunPhase::RunOver;
            self.draft_offers.clear();
            self.draft_picked = true;
            self.pending_pack = None;
            record_hall_of_fame(meta, self);
        } else {
            self.phase = if final_boss_victory {
                RunPhase::AwaitingEndlessChoice
            } else {
                RunPhase::PostMatch
            };
            self.draft_picked = false;
            self.pending_pack = None;
            self.rerolls_used_this_shop = 0;
            self.free_rerolls_left = meta.free_shop_rerolls();
            self.last_mutation = None;
            self.generate_draft_offers(meta);
        }

        let newly_completed = evaluate_challenges(meta, Some(self));
        for challenge in &newly_completed {
            if !self.last_challenges_completed.contains(challenge) {
                self.last_challenges_completed.push(*challenge);
            }
        }
        FinishOutcome {
            match_summary: self.last_match.clone().expect("just set"),
            payout,
            newly_completed,
            run_over: self.phase == RunPhase::RunOver,
        }
    }

    /// Apply a pack pick result to the starter list when a starter was replaced.
    pub fn set_lineup_from_slots(&mut self) {
        self.starters = auto_starters(&self.squad, self.tactics);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FinishOutcome {
    pub match_summary: CasinoMatchSummary,
    pub payout: PayoutBreakdown,
    pub newly_completed: Vec<ChallengeId>,
    pub run_over: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TonicKind {
    Stamina,
    Heart,
}

impl TonicKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Stamina => "stamina",
            Self::Heart => "heart",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "stamina" => Some(Self::Stamina),
            "heart" => Some(Self::Heart),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Stamina => "Stamina Tonic",
            Self::Heart => "Medical Heart",
        }
    }

    pub fn cost(self) -> u32 {
        match self {
            Self::Stamina => 100,
            Self::Heart => 650,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CasinoMatchSetup {
    pub match_number: u32,
    pub is_endless: bool,
    pub is_boss: bool,
    pub opponent_name: String,
    pub opponent_short: String,
    pub opponent_title: Option<String>,
    pub boss_gimmick: Option<String>,
    pub opponent_rating: f32,
    pub home_name: String,
    pub home_short: String,
    pub away_name: String,
    pub away_short: String,
    pub home_primary: String,
    pub home_secondary: String,
    pub away_primary: String,
    pub away_secondary: String,
    pub config: MatchConfig,
}

#[derive(Debug, Clone)]
pub struct DraftCard {
    pub perk_id: PerkId,
    pub name: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
    pub rarity: PerkRarity,
    pub max_level: u8,
    pub current_level: u8,
    pub offered_level: u8,
    pub is_new: bool,
    pub is_evolution: bool,
    pub ingredients: Vec<PerkId>,
    pub level_summary: String,
}

pub fn draft_card(run: &CasinoRun, perk_id: PerkId) -> DraftCard {
    let def = perk_def(perk_id);
    let current = run.perks.get(&perk_id).copied().unwrap_or(0);
    let is_evolution = perk_id.is_evolved();
    let ingredients = if let Some(recipe) = super::perks::recipe_for_evolved(perk_id) {
        vec![recipe.core, recipe.catalyst]
    } else {
        Vec::new()
    };
    let offered_level = if is_evolution { 1 } else { current + 1 };
    DraftCard {
        perk_id,
        name: def.name,
        icon: def.icon,
        description: def.description,
        rarity: def.rarity,
        max_level: def.max_level,
        current_level: current,
        offered_level,
        is_new: current == 0,
        is_evolution,
        ingredients,
        level_summary: perk_level_summary(perk_id, offered_level.max(1)),
    }
}

/// Create a fresh Casino run and update persistent meta.
pub fn start_run(
    meta: &mut CasinoMeta,
    archetype: StarterArchetype,
    seed: u64,
) -> Result<CasinoRun, String> {
    if !meta.archetype_available(archetype) {
        return Err(format!(
            "{} is still locked by a challenge",
            archetype_def(archetype).name
        ));
    }
    meta.normalize();
    meta.lifetime_stats.runs_started += 1;
    meta.unlocked_archetypes.insert(archetype);
    let def = archetype_def(archetype);
    let squad = generate_starter_squad(archetype, seed);
    let tactics = Tactics::default();
    let starters = auto_starters(&squad, tactics);
    let mut perks = BTreeMap::new();
    perks.insert(def.starter_perk, 1);
    meta.discovered_perks.insert(def.starter_perk);
    let mut run = CasinoRun {
        seed,
        rng_counter: 0,
        archetype,
        hearts: 3,
        chips: def.starting_chips,
        max_chips_held: def.starting_chips,
        match_number: 1,
        matches_played: 0,
        wins: 0,
        phase: RunPhase::PreMatch,
        squad,
        starters,
        tactics,
        perks,
        draft_offers: Vec::new(),
        draft_picked: true,
        pending_pack: None,
        free_rerolls_left: 0,
        rerolls_used_this_shop: 0,
        last_payout: None,
        last_match: None,
        last_mutation: None,
        last_challenges_completed: Vec::new(),
        next_player_id: 19,
        clean_sheets_run: 0,
        evolutions_forged: 0,
        peak_combo_run: 1,
        total_fever_triggers: 0,
        chips_earned: 0,
        chips_spent: 0,
        proc_totals: BTreeMap::new(),
        cleared_15: false,
        endless_reached: 0,
    };
    meta.lifetime_stats.best_chips_held =
        meta.lifetime_stats.best_chips_held.max(run.max_chips_held);
    // Ensure the active codex reflects starter ownership.
    meta.normalize();
    let _ = &mut run;
    Ok(run)
}

pub fn record_hall_of_fame(meta: &mut CasinoMeta, run: &CasinoRun) {
    meta.lifetime_stats.runs_completed += 1;
    if run.cleared_15 {
        meta.lifetime_stats.runs_cleared_15 += 1;
    }
    let score = run
        .matches_played
        .saturating_mul(100)
        .saturating_add(run.wins.saturating_mul(60))
        .saturating_add(run.chips / 10)
        .saturating_add(run.evolutions_forged.saturating_mul(150))
        .saturating_add(if run.cleared_15 { 750 } else { 0 })
        .saturating_add(u32::from(run.hearts).saturating_mul(100))
        .saturating_add(run.endless_reached.saturating_sub(15).saturating_mul(50));
    let entry = CasinoHallOfFameEntry {
        score,
        archetype: run.archetype,
        matches_won: run.wins,
        match_number: run.match_number,
        endless_reached: run.endless_reached.saturating_sub(15),
        chips: run.chips,
        evolutions: run.evolutions_forged,
        hearts_left: run.hearts,
        cleared_15: run.cleared_15,
        crown: run.cleared_15,
        seed: run.seed,
    };
    meta.hall_of_fame.push(entry);
    meta.hall_of_fame.sort_by(|first, second| {
        second
            .score
            .cmp(&first.score)
            .then_with(|| first.seed.cmp(&second.seed))
    });
    meta.hall_of_fame.truncate(20);
}

pub fn abandon_run(meta: &mut CasinoMeta, run: &CasinoRun) -> CasinoHallOfFameEntry {
    let mut final_run = run.clone();
    final_run.phase = RunPhase::RunOver;
    let before = meta.hall_of_fame.len();
    let mut temp = CasinoMeta {
        discovered_perks: meta.discovered_perks.clone(),
        completed_challenges: meta.completed_challenges.clone(),
        unlocked_archetypes: meta.unlocked_archetypes.clone(),
        lifetime_stats: meta.lifetime_stats.clone(),
        hall_of_fame: Vec::new(),
    };
    record_hall_of_fame(&mut temp, &final_run);
    // Preserve lifetime counters and add the entry to the real hall of fame.
    meta.lifetime_stats = temp.lifetime_stats;
    let entry = temp
        .hall_of_fame
        .first()
        .cloned()
        .unwrap_or(CasinoHallOfFameEntry {
            score: 0,
            archetype: run.archetype,
            matches_won: run.wins,
            match_number: run.match_number,
            endless_reached: run.endless_reached.saturating_sub(15),
            chips: run.chips,
            evolutions: run.evolutions_forged,
            hearts_left: run.hearts,
            cleared_15: run.cleared_15,
            crown: run.cleared_15,
            seed: run.seed,
        });
    meta.hall_of_fame.push(entry.clone());
    meta.hall_of_fame.sort_by(|first, second| {
        second
            .score
            .cmp(&first.score)
            .then_with(|| first.seed.cmp(&second.seed))
    });
    meta.hall_of_fame.truncate(20);
    let _ = before;
    entry
}

/// Pick the best XI for a formation from the squad.
pub fn auto_starters(squad: &[CasinoPlayer], tactics: Tactics) -> Vec<PlayerId> {
    let slots = tactics.formation.slots();
    let mut remaining: Vec<usize> = (0..squad.len()).collect();
    let mut starters = Vec::with_capacity(11);
    for slot in slots {
        let best = remaining
            .iter()
            .copied()
            .max_by(|first, second| {
                let score = |index: usize| -> f32 {
                    let player = &squad[index];
                    let fit = slot.positional_fit(player.position);
                    let ability = f32::from(player.attributes.position_ability(player.position))
                        + player.stamina * 0.05;
                    fit.powi(2) * (ability + 1.0)
                };
                score(*first)
                    .partial_cmp(&score(*second))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| squad[*second].id.cmp(&squad[*first].id))
            })
            .or_else(|| remaining.first().copied());
        let Some(index) = best else {
            break;
        };
        remaining.retain(|candidate| *candidate != index);
        starters.push(squad[index].id);
    }
    starters
}

fn home_short(archetype: StarterArchetype) -> &'static str {
    match archetype {
        StarterArchetype::PaceMerchants => "PAC",
        StarterArchetype::SetPieceBruisers => "SET",
        StarterArchetype::HighRollers => "HIG",
        StarterArchetype::ChaosCult => "CHA",
        StarterArchetype::WonderkidFactory => "WON",
    }
}

fn away_palette(match_number: u32, boss: Option<BossKind>) -> (String, String) {
    if let Some(kind) = boss {
        return match kind {
            BossKind::BrickWall => ("#64748b".to_string(), "#0f172a".to_string()),
            BossKind::SpeedDemons => ("#ef4444".to_string(), "#111827".to_string()),
            BossKind::Galacticos => ("#facc15".to_string(), "#1e3a8a".to_string()),
            BossKind::Endless { .. } => ("#d946ef".to_string(), "#111827".to_string()),
        };
    }
    const PALETTES: [(&str, &str); 6] = [
        ("#ef4444", "#111827"),
        ("#3b82f6", "#0f172a"),
        ("#8b5cf6", "#111827"),
        ("#14b8a6", "#0f172a"),
        ("#f97316", "#111827"),
        ("#ec4899", "#0f172a"),
    ];
    let palette = PALETTES[(match_number as usize) % PALETTES.len()];
    (palette.0.to_string(), palette.1.to_string())
}

pub(crate) fn generate_pack_players(
    rng: &mut SplitMix64,
    tier: PackTier,
    match_number: u32,
    next_id: &mut PlayerId,
) -> Vec<CasinoPlayer> {
    let growth = match_number.min(35) as f32 * 0.18;
    let base = match tier {
        PackTier::Bronze => 9.4 + growth,
        PackTier::Gold => 12.4 + growth,
        PackTier::Mythic => 15.2 + growth,
    }
    .min(19.4);
    let positions = [
        Position::Goalkeeper,
        Position::CentreBack,
        Position::LeftBack,
        Position::RightBack,
        Position::DefensiveMidfielder,
        Position::CentreMidfielder,
        Position::AttackingMidfielder,
        Position::LeftWing,
        Position::RightWing,
        Position::Striker,
    ];
    let first_names = [
        "Rio", "Kai", "Zed", "Nova", "Jude", "Ace", "Mika", "Lux", "Dex", "Onyx", "Remy", "Sage",
    ];
    let last_names = [
        "Blitz", "Storm", "Vega", "Crown", "Dynamo", "Fable", "Hazard", "Jet", "King", "Lynx",
        "Mirage", "Nitro",
    ];
    let mut players = Vec::with_capacity(3);
    for index in 0..3 {
        let position = positions[rng.range_usize(0, positions.len() - 1)];
        let rating = (base + rng.next_f32() * 3.0 - 1.5).clamp(5.0, 19.8);
        let attributes = pack_attributes(position, rating, rng);
        let age = if rng.chance(32) {
            17 + rng.range_u8(0, 4)
        } else {
            22 + rng.range_u8(0, 10)
        };
        let id = *next_id;
        *next_id = next_id.saturating_add(1);
        let first = first_names[rng.range_usize(0, first_names.len() - 1)];
        let last = last_names[rng.range_usize(0, last_names.len() - 1)];
        players.push(CasinoPlayer {
            id,
            name: format!("{first} {last}"),
            position,
            attributes,
            age,
            stamina: 100.0,
            max_stamina: 100.0,
            mutation_label: None,
        });
        let _ = index;
    }
    players
}

fn pack_attributes(position: Position, rating: f32, rng: &mut SplitMix64) -> Attributes {
    let base = (rating.round() as i32).clamp(1, 20);
    let mut vals = [base; 15];
    for value in &mut vals {
        *value = (base + rng.range_i32(-2, 2)).clamp(1, 20);
    }
    let bumps: [(usize, i32); 7] = match position {
        Position::Goalkeeper => [(6, 5), (9, 2), (0, -5), (3, -4), (2, -4), (5, -3), (12, -1)],
        Position::CentreBack => [(3, 3), (4, 3), (14, 3), (0, -4), (2, -3), (6, -8), (5, -2)],
        Position::LeftBack | Position::RightBack => {
            [(12, 2), (3, 2), (5, 2), (0, -3), (6, -8), (4, 1), (8, 0)]
        }
        Position::DefensiveMidfielder => {
            [(3, 2), (1, 2), (4, 1), (0, -3), (6, -8), (14, 1), (2, 0)]
        }
        Position::CentreMidfielder => [(1, 3), (8, 2), (13, 2), (3, 1), (0, -2), (6, -8), (4, 0)],
        Position::AttackingMidfielder => [(1, 2), (8, 2), (2, 2), (0, 1), (3, -2), (6, -8), (4, 0)],
        Position::LeftWing | Position::RightWing => {
            [(12, 3), (2, 3), (5, 2), (0, 1), (3, -3), (6, -8), (4, 0)]
        }
        Position::Striker => [(0, 4), (12, 2), (9, 2), (14, 1), (3, -4), (1, -2), (6, -8)],
    };
    for (index, delta) in bumps {
        vals[index] = (vals[index] + delta).clamp(1, 20);
    }
    Attributes {
        finishing: vals[0] as u8,
        passing: vals[1] as u8,
        dribbling: vals[2] as u8,
        tackling: vals[3] as u8,
        marking: vals[4] as u8,
        crossing: vals[5] as u8,
        goalkeeping: vals[6] as u8,
        decisions: vals[7] as u8,
        vision: vals[8] as u8,
        composure: vals[9] as u8,
        work_rate: vals[10] as u8,
        leadership: vals[11] as u8,
        pace: vals[12] as u8,
        stamina: vals[13] as u8,
        strength: vals[14] as u8,
    }
}

fn team_attribute_max(squad: &[CasinoPlayer]) -> [u8; 15] {
    let mut maxes = [1u8; 15];
    for player in squad {
        for attr in 0..15 {
            let value = get_attribute(&player.attributes, attr);
            if value > maxes[attr] {
                maxes[attr] = value;
            }
        }
    }
    maxes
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

fn get_attribute(attrs: &Attributes, index: usize) -> u8 {
    match index {
        0 => attrs.finishing,
        1 => attrs.passing,
        2 => attrs.dribbling,
        3 => attrs.tackling,
        4 => attrs.marking,
        5 => attrs.crossing,
        6 => attrs.goalkeeping,
        7 => attrs.decisions,
        8 => attrs.vision,
        9 => attrs.composure,
        10 => attrs.work_rate,
        11 => attrs.leadership,
        12 => attrs.pace,
        13 => attrs.stamina,
        14 => attrs.strength,
        _ => 1,
    }
}

fn set_attribute(attrs: &mut Attributes, index: usize, value: u8) {
    let value = value.clamp(1, 20);
    match index {
        0 => attrs.finishing = value,
        1 => attrs.passing = value,
        2 => attrs.dribbling = value,
        3 => attrs.tackling = value,
        4 => attrs.marking = value,
        5 => attrs.crossing = value,
        6 => attrs.goalkeeping = value,
        7 => attrs.decisions = value,
        8 => attrs.vision = value,
        9 => attrs.composure = value,
        10 => attrs.work_rate = value,
        11 => attrs.leadership = value,
        12 => attrs.pace = value,
        13 => attrs.stamina = value,
        14 => attrs.strength = value,
        _ => {}
    }
}

/// Helper used by the UI: attribute delta for a mutation summary.
pub fn attribute_deltas(before: &Attributes, after: &Attributes) -> AttributeDeltas {
    after.deltas_from(before)
}

/// Evolution/Codex hint generator shared by hub and draft DTOs.
pub fn evolution_hint(perk: PerkId, discovered: &BTreeSet<PerkId>) -> Option<String> {
    if let Some(recipe) = super::perks::recipe_for_evolved(perk) {
        if discovered.contains(&perk) {
            return Some(format!(
                "Owned evolution. Fuse Lv5 {} + {}",
                perk_def(recipe.core).name,
                perk_def(recipe.catalyst).name
            ));
        }
        if discovered.contains(&recipe.core) && discovered.contains(&recipe.catalyst) {
            return Some(format!(
                "Fuse Lv5 {} + {} -> {}",
                perk_def(recipe.core).name,
                perk_def(recipe.catalyst).name,
                perk_def(recipe.evolved).name
            ));
        }
        return None;
    }
    let recipe = super::perks::evolution_for_base(perk)?;
    let partner = if recipe.core == perk {
        recipe.catalyst
    } else {
        recipe.core
    };
    if discovered.contains(&recipe.core) && discovered.contains(&recipe.catalyst) {
        Some(format!(
            "Evolves with {} -> {}",
            perk_def(partner).name,
            perk_def(recipe.evolved).name
        ))
    } else if discovered.contains(&perk) {
        Some("Evolution recipe incomplete — discover its partner".to_string())
    } else {
        None
    }
}

/// Perk definition access helper used by the DTO layer.
pub fn perk_card_info(run: Option<&CasinoRun>, meta: &CasinoMeta, id: PerkId) -> PerkCardViewData {
    let def = perk_def(id);
    let owned = run.and_then(|run| run.perks.get(&id).copied()).unwrap_or(0);
    let unlocked = perk_unlocked(id, &meta.completed_challenges);
    let discovered = meta.discovered_perks.contains(&id);
    let recipe = super::perks::recipe_for_evolved(id)
        .map(|recipe| (recipe.core, recipe.catalyst))
        .or_else(|| {
            super::perks::evolution_for_base(id).map(|recipe| {
                if recipe.core == id {
                    (recipe.core, recipe.catalyst)
                } else {
                    (recipe.core, recipe.catalyst)
                }
            })
        });
    let partner = super::perks::evolution_partner(id);
    let evolved = super::perks::evolution_for_base(id).map(|recipe| recipe.evolved);
    PerkCardViewData {
        id,
        name: def.name,
        icon: def.icon,
        description: def.description,
        rarity: def.rarity,
        max_level: def.max_level,
        owned_level: owned,
        unlocked,
        discovered,
        level_summary: if unlocked {
            perk_level_summary(id, owned.max(1).min(def.max_level))
        } else {
            "Locked — complete a challenge to unlock".to_string()
        },
        evolution_hint: evolution_hint(id, &meta.discovered_perks),
        recipe_core: recipe.map(|pair| pair.0),
        recipe_catalyst: recipe.map(|pair| pair.1),
        evolution_partner: partner,
        evolves_into: evolved,
        unlock_challenge: def.unlock_challenge,
    }
}

#[derive(Debug, Clone)]
pub struct PerkCardViewData {
    pub id: PerkId,
    pub name: &'static str,
    pub icon: &'static str,
    pub description: &'static str,
    pub rarity: PerkRarity,
    pub max_level: u8,
    pub owned_level: u8,
    pub unlocked: bool,
    pub discovered: bool,
    pub level_summary: String,
    pub evolution_hint: Option<String>,
    pub recipe_core: Option<PerkId>,
    pub recipe_catalyst: Option<PerkId>,
    pub evolution_partner: Option<PerkId>,
    pub evolves_into: Option<PerkId>,
    pub unlock_challenge: Option<ChallengeId>,
}

/// Group helper for tests and UI.
pub fn position_group_code(position: Position) -> &'static str {
    match position.group() {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    }
}

pub fn best_replacement_summary(player: &CasinoPlayer) -> String {
    format!(
        "{} ({}) · OVR {} · {} yrs",
        player.name,
        player.position.code(),
        player.overall(),
        player.age
    )
}

pub fn mutation_cost() -> u32 {
    100
}

pub fn tonic_cost(kind: TonicKind) -> u32 {
    kind.cost()
}

pub fn reroll_cost(run: &CasinoRun) -> u32 {
    run.shop_reroll_quote().1
}

pub fn callout_intensity_label(intensity: CalloutIntensity) -> &'static str {
    match intensity {
        CalloutIntensity::Normal => "normal",
        CalloutIntensity::Big => "big",
        CalloutIntensity::Jackpot => "jackpot",
    }
}
