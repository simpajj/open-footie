//! The isolated Chaos Mode run state machine.
//!
//! A run owns a guild squad, Crowns (currency), Torches (lives), the face-up
//! Tavern wagon, trinket stash, Surgeon's Tent, Blood Altar, memorial ledger,
//! and persistent Compendium/Challenge bookkeeping. Nothing here imports
//! `career.rs`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position, PositionGroup};
use crate::match_engine::{
    Formation, FormationLine, MatchConfig, MatchPlayer, MatchPlayerState, MatchReport, MatchTeam,
    PenaltyShootoutDetail, Tactics, TeamSide,
};
use crate::rng::SplitMix64;
use crate::PlayerId;

use super::archetypes::{
    archetype_def, archetype_unlocked, generate_starter_squad, generate_tavern_recruit,
    StarterArchetype,
};
use super::challenges::{evaluate_challenges, ChallengeId};
use super::engine::{
    ActiveBloodBond, CalloutIntensity, CalloutKind, CasinoLiveState, CasinoMatchModifiers,
    ChaosMatchPlayer,
};
use super::modifiers::{BountyKind, RunModifier};
use super::opponent::{BossKind, OpponentSetup};
use super::rpg::{
    apply_core_bonus, bump_attribute, position_core_attributes, position_key_attributes,
    random_class_for_position, trinket_effects, trinket_price, AfflictionKind, BloodBondKind,
    PlayerClass, QuirkId, ResolveState, TrinketId, TrinketRarity, VirtueKind, WoundState,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChaosPlayerMeta {
    #[serde(default)]
    pub is_dreg: bool,
    #[serde(default)]
    pub class: Option<PlayerClass>,
    #[serde(default)]
    pub quirks: Vec<QuirkId>,
    #[serde(default)]
    pub trinket: Option<TrinketId>,
    #[serde(default)]
    pub veteran_stars: u8,
    #[serde(default)]
    pub stress: u8,
    #[serde(default)]
    pub resolve_state: Option<ResolveState>,
    #[serde(default)]
    pub wound: WoundState,
    #[serde(default)]
    pub scars: u8,
    #[serde(default)]
    pub matches_survived: u16,
}

impl Default for ChaosPlayerMeta {
    fn default() -> Self {
        Self {
            is_dreg: false,
            class: None,
            quirks: Vec::new(),
            trinket: None,
            veteran_stars: 0,
            stress: 0,
            resolve_state: None,
            wound: WoundState::Healthy,
            scars: 0,
            matches_survived: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoPlayer {
    pub id: PlayerId,
    pub name: String,
    #[serde(default)]
    pub age: u8,
    #[serde(default)]
    pub nation: String,
    pub position: Position,
    #[serde(default)]
    pub secondary_positions: Vec<Position>,
    pub attributes: Attributes,
    /// Remaining condition, 0–100.
    pub stamina: f32,
    #[serde(default = "default_max_stamina")]
    pub max_stamina: f32,
    #[serde(default)]
    pub meta: ChaosPlayerMeta,
}

fn default_max_stamina() -> f32 {
    100.0
}

impl CasinoPlayer {
    pub fn is_u21(&self) -> bool {
        self.age <= 21
    }

    pub fn overall(&self) -> u8 {
        self.attributes.position_ability(self.position)
    }

    pub fn positive_quirks(&self) -> impl Iterator<Item = QuirkId> + '_ {
        self.meta.quirks.iter().copied().filter(|q| q.is_positive())
    }

    pub fn negative_quirks(&self) -> impl Iterator<Item = QuirkId> + '_ {
        self.meta
            .quirks
            .iter()
            .copied()
            .filter(|q| !q.is_positive())
    }

    pub fn is_wounded(&self) -> bool {
        self.meta.wound.is_wounded()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TavernRecruit {
    pub player: CasinoPlayer,
    pub fee: u32,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrinketOffer {
    pub id: TrinketId,
    pub cost: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunPhase {
    PreMatch,
    PostMatch,
    AwaitingEndlessChoice,
    RunOver,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayoutBreakdown {
    #[serde(default)]
    pub base_purse: u32,
    #[serde(default)]
    pub win_bonus: u32,
    #[serde(default)]
    pub goal_diff_bonus: u32,
    #[serde(default)]
    pub clean_sheet_bonus: u32,
    #[serde(default)]
    pub boss_bounty: u32,
    #[serde(default)]
    pub bounty_bonus: u32,
    #[serde(default)]
    pub crown_bonus: u32,
    pub total: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FallenPlayerRecord {
    pub player_id: PlayerId,
    pub name: String,
    pub position: Position,
    pub class: Option<PlayerClass>,
    pub trinket: Option<TrinketId>,
    pub veteran_stars: u8,
    pub match_number: u32,
    pub cause: String,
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
    pub user_red_cards: u8,
    pub user_goals: u8,
    pub opponent_goals: u8,
    pub clean_sheet: bool,
    pub max_user_deficit: u8,
    pub top_scorer_name: String,
    pub top_scorer_goals: u8,
    #[serde(default)]
    pub class_procs: BTreeMap<PlayerClass, u32>,
    #[serde(default)]
    pub bond_procs: BTreeMap<BloodBondKind, u32>,
    #[serde(default)]
    pub resolve_tests: u32,
    #[serde(default)]
    pub virtues: u32,
    #[serde(default)]
    pub afflictions: u32,
    #[serde(default)]
    pub wounds_inflicted: u32,
    #[serde(default)]
    pub claims: Vec<FallenPlayerRecord>,
    #[serde(default)]
    pub dreg_starters: u8,
    #[serde(default)]
    pub bounty_selected: Option<BountyKind>,
    #[serde(default)]
    pub bounty_completed: bool,
    #[serde(default)]
    pub bounty_trinket: Option<TrinketId>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CasinoLifetimeStats {
    #[serde(default)]
    pub runs_started: u32,
    #[serde(default)]
    pub runs_completed: u32,
    #[serde(default)]
    pub runs_cleared_15: u32,
    #[serde(default)]
    pub matches_played: u32,
    #[serde(default)]
    pub match_wins: u32,
    #[serde(default)]
    pub goals_scored: u64,
    #[serde(default)]
    pub chips_earned: u64,
    #[serde(default)]
    pub best_endless_match: u32,
    #[serde(default)]
    pub best_chips_held: u32,
    #[serde(default)]
    pub best_peak_combo: u32,
    #[serde(default)]
    pub max_goals_by_player: u32,
    #[serde(default)]
    pub max_user_goals_in_match: u32,
    #[serde(default)]
    pub max_yellow_cards_in_win: u32,
    #[serde(default)]
    pub best_clean_sheets_in_run: u32,
    #[serde(default)]
    pub evolutions_forged: u32,
    #[serde(default)]
    pub wins_after_trailing_two: u32,
    #[serde(default)]
    pub bosses_beaten: BTreeSet<u32>,
    #[serde(default)]
    pub total_fever_triggers: u64,
    #[serde(default)]
    pub max_evolutions_in_run: u32,
    #[serde(default)]
    pub cleared_archetypes_15: BTreeSet<StarterArchetype>,
    #[serde(default)]
    pub hyper_runs_cleared: u32,
    #[serde(default)]
    pub high_stakes_runs_cleared: u32,
    #[serde(default)]
    pub flawless_15_clears: u32,
    #[serde(default)]
    pub sudden_death_shootout_wins: u32,
    // Chaos Mode lifetime analytics.
    #[serde(default)]
    pub class_proc_totals: BTreeMap<PlayerClass, u32>,
    #[serde(default)]
    pub blood_bonds_triggered: u32,
    #[serde(default)]
    pub sworn_brethren_triggered: u32,
    #[serde(default)]
    pub deaths_door_survived: u32,
    #[serde(default)]
    pub virtue_wins: u32,
    #[serde(default)]
    pub total_claims: u32,
    #[serde(default)]
    pub total_virtues: u32,
    #[serde(default)]
    pub total_afflictions: u32,
    #[serde(default)]
    pub total_dregs_promoted: u32,
    #[serde(default)]
    pub total_bounties_completed: u32,
    #[serde(default)]
    pub total_trinkets_found: u32,
    #[serde(default)]
    pub max_tavern_tier: u8,
    #[serde(default)]
    pub vessels_grown: u32,
    #[serde(default)]
    pub wound_survivals: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoHallOfFameEntry {
    pub score: u32,
    pub archetype: StarterArchetype,
    pub matches_won: u32,
    pub match_number: u32,
    pub endless_reached: u32,
    pub chips: u32,
    #[serde(default)]
    pub evolutions: u32,
    pub hearts_left: u8,
    pub cleared_15: bool,
    pub crown: bool,
    pub seed: u64,
    #[serde(default)]
    pub run_modifiers: BTreeSet<RunModifier>,
    #[serde(default = "default_score_multiplier")]
    pub score_multiplier: f32,
    #[serde(default)]
    pub memorial_count: u32,
    #[serde(default)]
    pub tavern_tier: u8,
    #[serde(default)]
    pub dregs_promoted: u32,
}

fn default_score_multiplier() -> f32 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoMeta {
    #[serde(default)]
    pub completed_challenges: BTreeSet<ChallengeId>,
    #[serde(default)]
    pub unlocked_archetypes: BTreeSet<StarterArchetype>,
    #[serde(default)]
    pub discovered_classes: BTreeSet<PlayerClass>,
    #[serde(default)]
    pub discovered_trinkets: BTreeSet<TrinketId>,
    #[serde(default)]
    pub discovered_quirks: BTreeSet<QuirkId>,
    #[serde(default)]
    pub lifetime_stats: CasinoLifetimeStats,
    #[serde(default)]
    pub hall_of_fame: Vec<CasinoHallOfFameEntry>,
}

impl Default for CasinoMeta {
    fn default() -> Self {
        let mut unlocked_archetypes = BTreeSet::new();
        for archetype in super::archetypes::default_archetypes() {
            unlocked_archetypes.insert(archetype);
        }
        Self {
            completed_challenges: BTreeSet::new(),
            unlocked_archetypes,
            discovered_classes: BTreeSet::new(),
            discovered_trinkets: BTreeSet::new(),
            discovered_quirks: BTreeSet::new(),
            lifetime_stats: CasinoLifetimeStats::default(),
            hall_of_fame: Vec::new(),
        }
    }
}

impl CasinoMeta {
    pub fn normalize(&mut self) {
        for archetype in super::archetypes::default_archetypes() {
            self.unlocked_archetypes.insert(archetype);
        }
        let unlocked: Vec<ChallengeId> = self.completed_challenges.iter().copied().collect();
        for challenge in unlocked {
            let def = super::challenges::challenge_def(challenge);
            if let Some(archetype) = def.unlock_archetype {
                self.unlocked_archetypes.insert(archetype);
            }
        }
    }

    pub fn archetype_available(&self, archetype: StarterArchetype) -> bool {
        if archetype.is_legacy() {
            return false;
        }
        archetype_unlocked(archetype, &self.completed_challenges)
            || self.unlocked_archetypes.contains(&archetype)
    }

    pub fn starting_chips_bonus(&self) -> u32 {
        super::challenges::all_challenges()
            .iter()
            .filter(|def| self.completed_challenges.contains(&def.id))
            .map(|def| def.starting_crowns_bonus)
            .sum()
    }

    pub fn modifier_unlocked(&self, modifier: RunModifier) -> bool {
        match modifier {
            RunModifier::HyperMode => {
                self.lifetime_stats.bosses_beaten.contains(&5)
                    || self.completed_challenges.contains(&ChallengeId::BossSlayer)
            }
            RunModifier::HighStakes => {
                self.lifetime_stats.bosses_beaten.contains(&15)
                    || self
                        .completed_challenges
                        .contains(&ChallengeId::CasinoChampion)
            }
            RunModifier::GreedMode => {
                self.lifetime_stats.best_chips_held >= 1_500
                    || self.completed_challenges.contains(&ChallengeId::FirstBlood)
            }
            RunModifier::ChaosOverdrive => self.lifetime_stats.blood_bonds_triggered >= 3,
            RunModifier::NoSafetyNet => self.lifetime_stats.cleared_archetypes_15.len() >= 3,
        }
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
    pub match_number: u32,
    pub matches_played: u32,
    pub wins: u32,
    pub phase: RunPhase,
    pub squad: Vec<CasinoPlayer>,
    pub starters: Vec<PlayerId>,
    pub captain_id: Option<PlayerId>,
    pub tactics: Tactics,
    pub next_player_id: PlayerId,
    pub tavern_tier: u8,
    pub tavern_recruits: Vec<TavernRecruit>,
    pub refresh_count_this_visit: u32,
    pub trinket_stash: Vec<TrinketId>,
    pub peddler_offers: Vec<TrinketOffer>,
    pub pending_boss_trinkets: Vec<TrinketId>,
    pub altar_used_this_visit: bool,
    pub torches_relit: u8,
    pub bounty_offers: Vec<BountyKind>,
    pub selected_bounty: Option<BountyKind>,
    pub last_payout: Option<PayoutBreakdown>,
    pub last_match: Option<CasinoMatchSummary>,
    pub last_minutes: BTreeMap<PlayerId, u8>,
    pub last_challenges_completed: Vec<ChallengeId>,
    pub memorial: Vec<FallenPlayerRecord>,
    pub clean_sheets_run: u32,
    pub chips_earned: u32,
    pub chips_spent: u32,
    pub cleared_15: bool,
    pub endless_reached: u32,
    pub run_modifiers: BTreeSet<RunModifier>,
    pub hearts_lost: u32,
    pub class_proc_totals: BTreeMap<PlayerClass, u32>,
    pub bond_proc_totals: BTreeMap<BloodBondKind, u32>,
    pub blood_bonds_triggered: u32,
    pub sworn_brethren_triggered: u32,
    pub deaths_door_survived: u32,
    pub virtue_wins: u32,
    pub dregs_promoted: u32,
    pub bounties_completed: u32,
    pub trinkets_found: u32,
    pub vessels_grown: u32,
    pub resolve_tests_total: u32,
    pub virtues_total: u32,
    pub afflictions_total: u32,
    pub claims_total: u32,
    pub _legacy_padding: u8,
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
        super::opponent::build_opponent_with_bonus(
            self.seed,
            self.match_number,
            self.opponent_ovr_bonus(),
        )
    }

    pub fn opponent_ovr_bonus(&self) -> f32 {
        self.run_modifiers
            .iter()
            .map(|modifier| modifier.opponent_ovr_bonus())
            .sum()
    }

    pub fn score_multiplier(&self) -> f32 {
        self.run_modifiers
            .iter()
            .map(|modifier| modifier.score_multiplier())
            .product::<f32>()
            .max(1.0)
    }

    pub fn shop_price_multiplier(&self) -> f32 {
        self.run_modifiers
            .iter()
            .map(|modifier| modifier.shop_price_multiplier())
            .product::<f32>()
            .max(1.0)
    }

    pub fn shop_price(&self, base: u32) -> u32 {
        ((base as f32) * self.shop_price_multiplier())
            .round()
            .max(1.0) as u32
    }

    pub fn crown_multiplier(&self) -> f32 {
        let guild = archetype_def(self.archetype).crown_mult;
        let modifiers: f32 = self
            .run_modifiers
            .iter()
            .map(|modifier| modifier.crown_multiplier())
            .product();
        let trinket: f32 = self
            .squad
            .iter()
            .filter_map(|player| player.meta.trinket)
            .map(|trinket| trinket_effects(trinket).crown_bonus_pct)
            .sum::<f32>()
            .min(0.75);
        guild * modifiers * (1.0 + trinket)
    }

    pub fn bounty_multiplier(&self) -> f32 {
        archetype_def(self.archetype).bounty_mult
    }

    pub(crate) fn rng(&mut self) -> SplitMix64 {
        self.rng_counter = self.rng_counter.wrapping_add(1);
        let seed = self.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ self.rng_counter.wrapping_mul(0xBF58_476D_1CE4_E5B9)
            ^ 0x94D0_49BB_1331_11EB;
        SplitMix64::new(seed)
    }

    pub fn player(&self, id: PlayerId) -> Option<&CasinoPlayer> {
        self.squad.iter().find(|player| player.id == id)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut CasinoPlayer> {
        self.squad.iter_mut().find(|player| player.id == id)
    }

    pub fn in_hub(&self) -> bool {
        matches!(
            self.phase,
            RunPhase::PostMatch | RunPhase::AwaitingEndlessChoice
        )
    }

    fn ensure_hub_open(&self) -> Result<(), String> {
        if !self.in_hub() {
            return Err("the Tavern and Camp are only open after a match".to_string());
        }
        Ok(())
    }

    pub fn match_setup(&self) -> Result<CasinoMatchSetup, String> {
        let opponent = self.current_opponent();
        let modifiers = self.build_match_modifiers(&opponent);
        let home_team = self.build_user_team()?;
        let match_seed = self
            .seed
            .wrapping_add(u64::from(self.match_number).wrapping_mul(0xD1B5_4A32_D192_ED03));
        let config = MatchConfig::new(match_seed, home_team, opponent.team.clone())
            .with_casino(Some(modifiers));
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

    fn build_match_modifiers(&self, opponent: &OpponentSetup) -> CasinoMatchModifiers {
        let starters = if self.valid_lineup(&self.starters) {
            self.starters.clone()
        } else {
            auto_starters(&self.squad, self.tactics)
        };
        let bonds = compute_blood_bonds(&self.squad, &starters, self.tactics.formation);
        let adjacency = starter_adjacency(&self.squad, &starters, self.tactics.formation);
        let mut players = BTreeMap::new();
        for player in &self.squad {
            players.insert(
                player.id,
                ChaosMatchPlayer {
                    id: player.id,
                    name: player.name.clone(),
                    position: player.position,
                    class: player.meta.class,
                    quirks: player.meta.quirks.clone(),
                    trinket: player.meta.trinket,
                    stress: player.meta.stress,
                    resolve_state: player.meta.resolve_state,
                    wound: player.meta.wound,
                    veteran_stars: player.meta.veteran_stars,
                    is_dreg: player.meta.is_dreg,
                    nation: player.nation.clone(),
                },
            );
        }
        CasinoMatchModifiers {
            user_side: TeamSide::Home,
            match_number: self.match_number,
            boss_kind: opponent.boss_kind,
            boss_gimmick: opponent.boss_gimmick.clone(),
            boss_start_goal_advantage: opponent.start_goal_advantage,
            boss_keeper_boost: opponent.keeper_boost,
            boss_counter_bonus: opponent.counter_bonus,
            archetype: Some(self.archetype),
            run_modifiers: self.run_modifiers.clone(),
            chosen_bounty: self.selected_bounty,
            captain_id: self.captain_id,
            players,
            bonds,
            adjacency,
        }
    }

    pub fn build_user_team(&self) -> Result<MatchTeam, String> {
        let starters = if self.valid_lineup(&self.starters) {
            self.starters.clone()
        } else {
            auto_starters(&self.squad, self.tactics)
        };
        let players: Vec<MatchPlayer> = self
            .squad
            .iter()
            .map(|player| MatchPlayer {
                id: player.id,
                name: player.name.clone(),
                position: player.position,
                secondary_positions: player.secondary_positions.clone(),
                attributes: player.attributes,
                form: 10,
                morale: 14,
                fitness: player.stamina.clamp(1.0, 100.0).round() as u8,
                injury_proneness: 10,
                traits: Vec::new(),
            })
            .collect();
        let vice = self
            .squad
            .iter()
            .filter(|player| Some(player.id) != self.captain_id)
            .max_by_key(|player| (player.attributes.leadership, player.id))
            .map(|player| player.id);
        let team = MatchTeam::new(
            1,
            archetype_def(self.archetype).name.to_string(),
            self.tactics,
            players,
            starters,
        )
        .map_err(|error| error.to_string())?;
        Ok(team.with_captains(self.captain_id, vice))
    }

    pub fn valid_lineup(&self, lineup: &[PlayerId]) -> bool {
        if lineup.len() != 11 {
            return false;
        }
        let unique: BTreeSet<PlayerId> = lineup.iter().copied().collect();
        unique.len() == 11 && lineup.iter().all(|id| self.player(*id).is_some())
    }

    pub fn update_lineup_tactics(
        &mut self,
        tactics: Option<Tactics>,
        lineup: Option<Vec<PlayerId>>,
    ) -> Result<(), String> {
        if self.phase != RunPhase::PreMatch {
            return Err("lineup changes are only allowed before kick-off".to_string());
        }
        let mut formation_changed = false;
        let has_lineup = lineup.is_some();
        if let Some(provided) = lineup {
            if !self.valid_lineup(&provided) {
                return Err("starting XI must contain 11 unique squad players".to_string());
            }
            self.starters = provided;
        }
        if let Some(next) = tactics {
            if next.formation != self.tactics.formation && !has_lineup {
                formation_changed = true;
            }
            self.tactics = next;
        }
        if formation_changed || !self.valid_lineup(&self.starters) {
            self.starters = auto_starters(&self.squad, self.tactics);
        }
        Ok(())
    }

    pub fn active_blood_bonds(&self) -> Vec<ActiveBloodBond> {
        compute_blood_bonds(&self.squad, &self.starters, self.tactics.formation)
    }

    pub fn active_adjacency(&self) -> BTreeMap<PlayerId, Vec<PlayerId>> {
        starter_adjacency(&self.squad, &self.starters, self.tactics.formation)
    }

    // ------------------------------------------------------------------
    // Bounties
    // ------------------------------------------------------------------

    pub fn select_bounty(&mut self, index: Option<usize>) -> Result<(), String> {
        if self.phase != RunPhase::PreMatch {
            return Err("bounty contracts must be chosen before kick-off".to_string());
        }
        match index {
            None => {
                self.selected_bounty = None;
                Ok(())
            }
            Some(index) => {
                let kind = self
                    .bounty_offers
                    .get(index)
                    .copied()
                    .ok_or_else(|| "invalid bounty contract".to_string())?;
                self.selected_bounty = Some(kind);
                Ok(())
            }
        }
    }

    fn roll_bounty_offers(&mut self) {
        let mut rng = self.rng();
        let mut pool = BountyKind::ALL.to_vec();
        let mut offers = Vec::new();
        while offers.len() < 2 && !pool.is_empty() {
            let index = rng.range_usize(0, pool.len() - 1);
            offers.push(pool.remove(index));
        }
        self.bounty_offers = offers;
    }

    // ------------------------------------------------------------------
    // Tavern & Camp economy
    // ------------------------------------------------------------------

    pub fn tavern_upgrade_cost(&self) -> u32 {
        if self.tavern_tier >= 4 {
            return 0;
        }
        let base: u32 = match self.tavern_tier {
            1 => 200,
            2 => 340,
            _ => 480,
        };
        base.saturating_sub(70u32.saturating_mul(self.matches_played))
    }

    pub fn tavern_refresh_cost(&self) -> u32 {
        let base = 40u32.saturating_mul(1 + self.refresh_count_this_visit);
        if self.refresh_count_this_visit == 0
            && self.run_modifiers.contains(&RunModifier::HighStakes)
        {
            0
        } else {
            self.shop_price(base)
        }
    }

    pub fn trinket_offer_cost(&self, id: TrinketId) -> u32 {
        self.shop_price(trinket_price(id))
    }

    pub fn surgeon_cost(&self, treatment: SurgeonTreatment) -> u32 {
        let base = match treatment {
            SurgeonTreatment::Heal => 110,
            SurgeonTreatment::Calm => 70,
            SurgeonTreatment::Purge => 160,
            SurgeonTreatment::RelightTorch => 650,
        };
        let discount = archetype_def(self.archetype).surgeon_discount;
        let marked = (base as f32 * (1.0 - discount)).round() as u32;
        self.shop_price(marked)
    }

    fn used_names(&self) -> BTreeSet<String> {
        let mut names: BTreeSet<String> = self
            .squad
            .iter()
            .map(|player| player.name.clone())
            .collect();
        for recruit in &self.tavern_recruits {
            names.insert(recruit.player.name.clone());
        }
        names
    }

    fn fill_tavern_wagon(&mut self) {
        let target = if self.tavern_tier >= 3 { 5 } else { 4 };
        let mut locked: Vec<TavernRecruit> = self
            .tavern_recruits
            .drain(..)
            .filter(|recruit| recruit.locked)
            .collect();
        locked.truncate(target);
        let mut used_names = self.used_names();
        for recruit in &locked {
            used_names.insert(recruit.player.name.clone());
        }
        let mut generated = Vec::new();
        let mut next_id = self.next_player_id;
        let mut rng = self.rng();
        while locked.len() + generated.len() < target {
            let recruit =
                generate_tavern_recruit(&mut rng, self.tavern_tier, &mut next_id, &mut used_names);
            generated.push(recruit);
        }
        self.next_player_id = next_id;
        locked.extend(generated);
        self.tavern_recruits = locked;
    }

    fn roll_peddler_offers(&mut self) {
        let mut rng = self.rng();
        let mut pool: Vec<TrinketId> = Vec::new();
        pool.extend(TrinketId::COMMON);
        pool.extend(TrinketId::RARE);
        let mut offers = Vec::new();
        while offers.len() < 2 && !pool.is_empty() {
            let index = rng.range_usize(0, pool.len() - 1);
            let id = pool.remove(index);
            // Higher Tavern tiers weight the peddler toward Rare relics.
            if id.rarity() == TrinketRarity::Common && self.tavern_tier >= 3 && rng.chance(55) {
                let rare = TrinketId::RARE[rng.range_usize(0, TrinketId::RARE.len() - 1)];
                if !offers.iter().any(|offer: &TrinketOffer| offer.id == rare) {
                    offers.push(TrinketOffer {
                        id: rare,
                        cost: self.trinket_offer_cost(rare),
                    });
                    continue;
                }
            }
            if offers.iter().any(|offer| offer.id == id) {
                continue;
            }
            offers.push(TrinketOffer {
                id,
                cost: self.trinket_offer_cost(id),
            });
        }
        self.peddler_offers = offers;
    }

    pub fn tavern_hire(
        &mut self,
        index: usize,
        dismiss_player_id: Option<PlayerId>,
    ) -> Result<(), String> {
        self.ensure_hub_open()?;
        let recruit = self
            .tavern_recruits
            .get(index)
            .cloned()
            .ok_or_else(|| "that recruit is no longer on the wagon".to_string())?;
        if self.chips < recruit.fee {
            return Err(format!(
                "not enough Crowns to hire {} ({} needed)",
                recruit.player.name, recruit.fee
            ));
        }
        if self.squad.len() >= 18 {
            let Some(dismiss_id) = dismiss_player_id else {
                return Err("squad is full (18). Choose a player to dismiss first.".to_string());
            };
            if self.player(dismiss_id).is_none() {
                return Err("the selected dismissal target is not in the squad".to_string());
            }
            self.dismiss_player(dismiss_id)?;
        } else if let Some(dismiss_id) = dismiss_player_id {
            if self.player(dismiss_id).is_some() {
                self.dismiss_player(dismiss_id)?;
            }
        }
        self.chips -= recruit.fee;
        self.chips_spent = self.chips_spent.saturating_add(recruit.fee);
        self.tavern_recruits.remove(index);
        self.discover_player(&recruit.player);
        self.squad.push(recruit.player);
        if !self.valid_lineup(&self.starters) {
            self.starters = auto_starters(&self.squad, self.tactics);
        }
        Ok(())
    }

    pub fn dismiss_player(&mut self, player_id: PlayerId) -> Result<u32, String> {
        self.ensure_hub_open()?;
        if self.squad.len() <= 11 {
            return Err("cannot dismiss below 11 players".to_string());
        }
        let Some(index) = self.squad.iter().position(|player| player.id == player_id) else {
            return Err("player is not in the squad".to_string());
        };
        let player = self.squad.remove(index);
        if let Some(trinket) = player.meta.trinket {
            self.trinket_stash.push(trinket);
        }
        let salvage = if player.meta.is_dreg {
            0
        } else {
            30 + u32::from(player.overall().saturating_sub(110))
        };
        self.chips = self.chips.saturating_add(salvage);
        if self.captain_id == Some(player_id) {
            self.reassign_captain();
        }
        if let Some(slot) = self.starters.iter().position(|id| *id == player_id) {
            self.starters.remove(slot);
        }
        if !self.valid_lineup(&self.starters) {
            self.starters = auto_starters(&self.squad, self.tactics);
        }
        Ok(salvage)
    }

    pub fn tavern_dismiss(&mut self, player_id: PlayerId) -> Result<u32, String> {
        self.dismiss_player(player_id)
    }

    pub fn tavern_freeze(&mut self, index: usize) -> Result<(), String> {
        self.ensure_hub_open()?;
        let recruit = self
            .tavern_recruits
            .get_mut(index)
            .ok_or_else(|| "invalid recruit index".to_string())?;
        recruit.locked = !recruit.locked;
        Ok(())
    }

    pub fn tavern_refresh(&mut self) -> Result<(), String> {
        self.ensure_hub_open()?;
        let cost = self.tavern_refresh_cost();
        if self.chips < cost {
            return Err(format!(
                "not enough Crowns to refresh the wagon ({cost} needed)"
            ));
        }
        self.chips -= cost;
        self.chips_spent = self.chips_spent.saturating_add(cost);
        self.refresh_count_this_visit = self.refresh_count_this_visit.saturating_add(1);
        self.fill_tavern_wagon();
        Ok(())
    }

    pub fn tavern_upgrade(&mut self) -> Result<(), String> {
        self.ensure_hub_open()?;
        if self.tavern_tier >= 4 {
            return Err("the Tavern is already at Tier 4".to_string());
        }
        let cost = self.tavern_upgrade_cost();
        if self.chips < cost {
            return Err(format!(
                "not enough Crowns to upgrade the Tavern ({cost} needed)"
            ));
        }
        self.chips -= cost;
        self.chips_spent = self.chips_spent.saturating_add(cost);
        self.tavern_tier += 1;
        self.fill_tavern_wagon();
        Ok(())
    }

    // ------------------------------------------------------------------
    // Trinkets
    // ------------------------------------------------------------------

    pub fn equip_trinket(&mut self, player_id: PlayerId, trinket: TrinketId) -> Result<(), String> {
        if self.phase == RunPhase::RunOver {
            return Err("the run is over".to_string());
        }
        let stash_index = self
            .trinket_stash
            .iter()
            .position(|entry| *entry == trinket)
            .ok_or_else(|| "that trinket is not in the stash".to_string())?;
        self.trinket_stash.remove(stash_index);
        let old = {
            let player = self
                .player_mut(player_id)
                .ok_or_else(|| "player is not in the squad".to_string())?;
            player.meta.trinket.replace(trinket)
        };
        if let Some(old) = old {
            self.trinket_stash.push(old);
        }
        self.discover_trinket(trinket);
        Ok(())
    }

    pub fn unequip_trinket(&mut self, player_id: PlayerId) -> Result<(), String> {
        if self.phase == RunPhase::RunOver {
            return Err("the run is over".to_string());
        }
        let player = self
            .player_mut(player_id)
            .ok_or_else(|| "player is not in the squad".to_string())?;
        let Some(trinket) = player.meta.trinket.take() else {
            return Err("that player has no trinket equipped".to_string());
        };
        self.trinket_stash.push(trinket);
        Ok(())
    }

    pub fn buy_trinket(&mut self, trinket: TrinketId) -> Result<(), String> {
        self.ensure_hub_open()?;
        let index = self
            .peddler_offers
            .iter()
            .position(|offer| offer.id == trinket)
            .ok_or_else(|| "the peddler is not selling that trinket".to_string())?;
        let cost = self.peddler_offers[index].cost;
        if self.chips < cost {
            return Err(format!("not enough Crowns for {trinket:?} ({cost} needed)"));
        }
        self.chips -= cost;
        self.chips_spent = self.chips_spent.saturating_add(cost);
        self.peddler_offers.remove(index);
        self.trinket_stash.push(trinket);
        self.trinkets_found = self.trinkets_found.saturating_add(1);
        self.discover_trinket(trinket);
        Ok(())
    }

    pub fn pick_boss_trinket(&mut self, trinket: TrinketId) -> Result<(), String> {
        if self.pending_boss_trinkets.is_empty() {
            return Err("there is no Boss relic draft waiting".to_string());
        }
        if !self.pending_boss_trinkets.contains(&trinket) {
            return Err("that relic is not in the Boss draft".to_string());
        }
        self.pending_boss_trinkets.clear();
        self.trinket_stash.push(trinket);
        self.trinkets_found = self.trinkets_found.saturating_add(1);
        self.discover_trinket(trinket);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Surgeon's Tent
    // ------------------------------------------------------------------

    pub fn surgeon_treat(
        &mut self,
        player_id: Option<PlayerId>,
        treatment: SurgeonTreatment,
    ) -> Result<String, String> {
        self.ensure_hub_open()?;
        let cost = self.surgeon_cost(treatment);
        if self.chips < cost {
            return Err(format!("not enough Crowns for the Surgeon ({cost} needed)"));
        }
        match treatment {
            SurgeonTreatment::RelightTorch => {
                if self.run_modifiers.contains(&RunModifier::NoSafetyNet) {
                    return Err("Relight Torch is disabled by NO SAFETY NET".to_string());
                }
                if self.torches_relit >= 1 {
                    return Err("the Torch may only be relit once per run".to_string());
                }
                if self.hearts >= 3 {
                    return Err("all Torches are already burning".to_string());
                }
                self.chips -= cost;
                self.chips_spent = self.chips_spent.saturating_add(cost);
                self.hearts += 1;
                self.torches_relit += 1;
                Ok("A dead Torch sputters back to life.".to_string())
            }
            SurgeonTreatment::Heal => {
                let id = player_id.ok_or_else(|| "choose a player to heal".to_string())?;
                let player = self
                    .player_mut(id)
                    .ok_or_else(|| "player is not in the squad".to_string())?;
                if player.meta.wound == WoundState::Healthy {
                    return Err("that player is already Healthy".to_string());
                }
                self.chips -= cost;
                self.chips_spent = self.chips_spent.saturating_add(cost);
                let player = self.player_mut(id).expect("checked");
                player.meta.wound = WoundState::Healthy;
                player.stamina = (player.stamina + 35.0).min(player.max_stamina);
                Ok(format!(
                    "{} is patched up and back to Healthy.",
                    player.name
                ))
            }
            SurgeonTreatment::Calm => {
                let id = player_id.ok_or_else(|| "choose a player to calm".to_string())?;
                let player = self
                    .player_mut(id)
                    .ok_or_else(|| "player is not in the squad".to_string())?;
                if player.meta.stress == 0 {
                    return Err("that player has no Stress to calm".to_string());
                }
                self.chips -= cost;
                self.chips_spent = self.chips_spent.saturating_add(cost);
                let player = self.player_mut(id).expect("checked");
                player.meta.stress = player.meta.stress.saturating_sub(50);
                Ok(format!("{} breathes easier (-50 Stress).", player.name))
            }
            SurgeonTreatment::Purge => {
                let id = player_id.ok_or_else(|| "choose a player to purge".to_string())?;
                let player = self
                    .player_mut(id)
                    .ok_or_else(|| "player is not in the squad".to_string())?;
                let Some(index) = player
                    .meta
                    .quirks
                    .iter()
                    .position(|quirk| !quirk.is_positive())
                else {
                    return Err("that player has no Negative Quirk to purge".to_string());
                };
                self.chips -= cost;
                self.chips_spent = self.chips_spent.saturating_add(cost);
                let player = self.player_mut(id).expect("checked");
                let removed = player.meta.quirks.remove(index);
                Ok(format!(
                    "{}'s {} is burned away.",
                    player.name,
                    removed.name()
                ))
            }
        }
    }

    // ------------------------------------------------------------------
    // Blood Altar
    // ------------------------------------------------------------------

    pub fn blood_altar_pact(
        &mut self,
        player_id: PlayerId,
        pact: BloodPactKind,
    ) -> Result<BloodPactResult, String> {
        self.ensure_hub_open()?;
        if self.altar_used_this_visit {
            return Err("the Blood Altar has already been fed this visit".to_string());
        }
        let index = self
            .squad
            .iter()
            .position(|player| player.id == player_id)
            .ok_or_else(|| "player is not in the squad".to_string())?;
        let stress_cost = if self.archetype.canonical() == StarterArchetype::BloodCult {
            20u8
        } else {
            35u8
        };
        let detail: String;
        match pact {
            BloodPactKind::Empower => {
                let player = &mut self.squad[index];
                let position = player.position;
                for attr in position_core_attributes(position).into_iter().take(3) {
                    bump_attribute(&mut player.attributes, attr, 3);
                }
                player.meta.stress = player.meta.stress.saturating_add(stress_cost).min(100);
                let negative = pick_dark_quirk(&player.meta.quirks);
                if let Some(quirk) = negative {
                    let negatives = player
                        .meta
                        .quirks
                        .iter()
                        .filter(|q| !q.is_positive())
                        .count();
                    if negatives < 2 {
                        player.meta.quirks.push(quirk);
                    } else if let Some(slot) =
                        player.meta.quirks.iter().position(|q| !q.is_positive())
                    {
                        player.meta.quirks[slot] = quirk;
                    }
                }
                detail = format!(
                    "{} is carved stronger (+3 to 3 core attributes), +{stress_cost} Stress, and a dark quirk.",
                    player.name
                );
            }
            BloodPactKind::Awaken => {
                if !self.squad[index].meta.is_dreg {
                    return Err("only a Dreg can be Awakened at the Blood Altar".to_string());
                }
                let position = self.squad[index].position;
                let class = {
                    let mut rng = self.rng();
                    random_class_for_position(&mut rng, position)
                };
                let player = &mut self.squad[index];
                player.meta.class = Some(class);
                player.meta.is_dreg = false;
                player.meta.stress = player.meta.stress.saturating_add(stress_cost).min(100);
                let negative = pick_dark_quirk(&player.meta.quirks);
                if let Some(quirk) = negative {
                    let negatives = player
                        .meta
                        .quirks
                        .iter()
                        .filter(|q| !q.is_positive())
                        .count();
                    if negatives < 2 {
                        player.meta.quirks.push(quirk);
                    }
                }
                detail = format!(
                    "{} awakens as {}! +{stress_cost} Stress and a dark quirk.",
                    player.name,
                    class.name()
                );
            }
        }
        self.altar_used_this_visit = true;
        if pact == BloodPactKind::Awaken {
            self.dregs_promoted = self.dregs_promoted.saturating_add(1);
        }
        Ok(BloodPactResult {
            player_id,
            player_name: self.squad[index].name.clone(),
            pact,
            detail,
        })
    }

    pub fn advance_next_match(&mut self, meta: &mut CasinoMeta) -> Result<(), String> {
        if self.phase != RunPhase::PostMatch {
            return Err("no post-match camp is open".to_string());
        }
        if !self.pending_boss_trinkets.is_empty() {
            return Err("pick your Boss relic before leaving the camp".to_string());
        }
        if self.match_number >= 15 && self.cleared_15 && self.hearts == 0 {
            return Err("the run is over".to_string());
        }
        if self.hearts == 0 {
            return Err("the run is over".to_string());
        }
        let guild = archetype_def(self.archetype);
        let mut updates = Vec::new();
        for player in &mut self.squad {
            if player.meta.wound == WoundState::Healthy
                && player.meta.trinket.is_none()
                && player.meta.stress == 0
                && player.stamina >= player.max_stamina
                && !self.last_minutes.contains_key(&player.id)
            {
                // Still eligible for the bench recovery branch; no shortcut.
            }
            let minutes = self.last_minutes.get(&player.id).copied().unwrap_or(0);
            let benched = minutes < 15;
            let mercenary = player.meta.quirks.contains(&QuirkId::Mercenary);
            let trinket = player.meta.trinket.map(trinket_effects).unwrap_or_default();
            if benched {
                let mut stamina_pct =
                    40.0 * (1.0 + guild.stamina_recovery_bonus + trinket.stamina_recovery_bonus);
                let mut stress_recovery = 40
                    + guild.bench_stress_recovery_bonus
                    + trinket.stress_recovery_bonus.round() as i32;
                if mercenary {
                    stamina_pct *= 0.5;
                    stress_recovery = (stress_recovery / 2).max(0);
                }
                player.stamina = (player.stamina + player.max_stamina * stamina_pct / 100.0)
                    .min(player.max_stamina);
                player.meta.stress = player
                    .meta
                    .stress
                    .saturating_sub(stress_recovery.clamp(0, 255) as u8);
                if player.meta.wound == WoundState::Battered {
                    player.meta.wound = WoundState::Healthy;
                }
                updates.push((player.id, "bench"));
            } else {
                let mut stamina_pct = 15.0 * (1.0 + guild.stamina_recovery_bonus);
                if mercenary {
                    stamina_pct *= 0.5;
                }
                player.stamina = (player.stamina + player.max_stamina * stamina_pct / 100.0)
                    .min(player.max_stamina);
                updates.push((player.id, "pitch"));
            }
        }
        let _ = updates;
        self.match_number += 1;
        self.phase = RunPhase::PreMatch;
        self.refresh_count_this_visit = 0;
        self.altar_used_this_visit = false;
        self.selected_bounty = None;
        self.last_challenges_completed.clear();
        self.save_tavern_week();
        self.roll_peddler_offers();
        self.roll_bounty_offers();
        let _ = meta;
        Ok(())
    }

    fn save_tavern_week(&mut self) {
        // Locked recruits hold over; the rest of the wagon turns over weekly.
        self.fill_tavern_wagon();
    }

    fn reassign_captain(&mut self) {
        self.captain_id = self
            .squad
            .iter()
            .filter(|player| !player.meta.is_dreg)
            .max_by_key(|player| (player.attributes.leadership, player.id))
            .or_else(|| {
                self.squad
                    .iter()
                    .max_by_key(|player| (player.attributes.leadership, player.id))
            })
            .map(|player| player.id);
    }

    fn discover_player(&mut self, player: &CasinoPlayer) {
        if let Some(class) = player.meta.class {
            // Caller adds to meta via helper in start/finish; here we only keep
            // run-local discovery cheap. Meta discovery happens in match flow.
            let _ = class;
        }
    }

    fn discover_trinket(&mut self, trinket: TrinketId) {
        self.trinkets_found = self.trinkets_found.max(0);
        let _ = trinket;
    }

    pub fn bank_and_end(&mut self, meta: &mut CasinoMeta) -> Result<(), String> {
        if self.phase != RunPhase::AwaitingEndlessChoice {
            return Err("there is no Gauntlet victory waiting to be banked".to_string());
        }
        self.phase = RunPhase::RunOver;
        record_hall_of_fame(meta, self);
        evaluate_challenges(meta, Some(self));
        Ok(())
    }

    pub fn enter_endless(&mut self, meta: &mut CasinoMeta) -> Result<(), String> {
        if self.phase != RunPhase::AwaitingEndlessChoice {
            return Err("there is no Gauntlet victory waiting for an Endless choice".to_string());
        }
        self.phase = RunPhase::PostMatch;
        self.refresh_count_this_visit = 0;
        self.altar_used_this_visit = false;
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
        let opponent = self.current_opponent();
        let user_side = TeamSide::Home;
        let user_goals = report.home_goals;
        let opponent_goals = report.away_goals;
        let winner = report.winner().unwrap_or(TeamSide::Away);
        let won = winner == user_side;
        let clean_sheet = opponent_goals == 0;
        let user_yellow_cards = report.stats.home.yellow_cards.min(u16::from(u8::MAX)) as u8;
        let user_red_cards = report.stats.home.red_cards.min(u16::from(u8::MAX)) as u8;
        let max_user_deficit = 0u8;
        let dreg_starters = self
            .starters
            .iter()
            .filter(|id| self.player(**id).is_some_and(|p| p.meta.is_dreg))
            .count() as u8;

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
        let top_scorer_goals_value = top_scorer_goals;

        let class_procs = live
            .map(|state| state.class_procs.clone())
            .unwrap_or_default();
        let bond_procs = live
            .map(|state| state.bond_procs.clone())
            .unwrap_or_default();
        let resolve_tests = live.map_or(0, |state| state.resolve_tests);
        let virtues = live.map_or(0, |state| state.virtues);
        let afflictions = live.map_or(0, |state| state.afflictions);
        let wounds_inflicted = live.map_or(0, |state| state.wounds_inflicted);

        for (&class, &count) in &class_procs {
            *self.class_proc_totals.entry(class).or_insert(0) += count;
            *meta
                .lifetime_stats
                .class_proc_totals
                .entry(class)
                .or_insert(0) += count;
        }
        for (&bond, &count) in &bond_procs {
            *self.bond_proc_totals.entry(bond).or_insert(0) += count;
            if bond != BloodBondKind::SwornBrethren {
                self.blood_bonds_triggered += count;
                meta.lifetime_stats.blood_bonds_triggered += count;
            } else {
                self.sworn_brethren_triggered += count;
                meta.lifetime_stats.sworn_brethren_triggered += count;
            }
        }
        self.resolve_tests_total += resolve_tests;
        self.virtues_total += virtues;
        self.afflictions_total += afflictions;
        meta.lifetime_stats.total_virtues += virtues;
        meta.lifetime_stats.total_afflictions += afflictions;

        // Persist minutes and condition from the live session.
        let mut minutes_map = BTreeMap::new();
        if let Some(states) = final_states {
            for state in states {
                minutes_map.insert(state.player_id, state.minutes_played);
                if let Some(player) = self.squad.iter_mut().find(|p| p.id == state.player_id) {
                    player.stamina = state.stamina.clamp(0.0, player.max_stamina);
                }
            }
        } else {
            for id in &self.starters {
                minutes_map.insert(*id, 90);
            }
            let average = report.stats.home.average_stamina_end;
            for player in &mut self.squad {
                if self.starters.contains(&player.id) {
                    player.stamina = average.clamp(0.0, player.max_stamina);
                }
            }
        }
        self.last_minutes = minutes_map.clone();

        let mut claimed_records = Vec::new();
        let mut afflicted_ids: Vec<PlayerId> = Vec::new();
        let updates = live
            .map(|state| state.player_updates.clone())
            .unwrap_or_default();
        for player in &mut self.squad {
            let Some(update) = updates.get(&player.id) else {
                player.meta.resolve_state = None;
                continue;
            };
            if update.claimed {
                claimed_records.push(FallenPlayerRecord {
                    player_id: player.id,
                    name: player.name.clone(),
                    position: player.position,
                    class: player.meta.class,
                    trinket: player.meta.trinket,
                    veteran_stars: player.meta.veteran_stars,
                    match_number: self.match_number,
                    cause: "Claimed by the Pitch".to_string(),
                });
                continue;
            }
            let minutes = minutes_map.get(&player.id).copied().unwrap_or(0);
            let appeared = minutes > 0 || update.appeared;
            player.meta.stress = update.stress.min(100);
            match update.resolve_state {
                Some(ResolveState::Afflicted(_)) => {
                    player.meta.stress = 65;
                    player.meta.resolve_state = None;
                    afflicted_ids.push(player.id);
                }
                _ => {
                    player.meta.resolve_state = None;
                }
            }
            if update.wound.rank() > player.meta.wound.rank() {
                player.meta.wound = update.wound;
            }
            if appeared {
                player.meta.matches_survived = player.meta.matches_survived.saturating_add(1);
            }
            if update.knocks > 0 || player.meta.wound == WoundState::Wounded {
                player.meta.scars = player.meta.scars.saturating_add(1);
            }
            if player.meta.wound == WoundState::Wounded && appeared {
                self.deaths_door_survived = self.deaths_door_survived.saturating_add(1);
                meta.lifetime_stats.deaths_door_survived += 1;
                meta.lifetime_stats.wound_survivals += 1;
            }
            // Veteran stars at 3 / 6 / 10 matches survived.
            let target_stars = if player.meta.matches_survived >= 10 {
                3
            } else if player.meta.matches_survived >= 6 {
                2
            } else if player.meta.matches_survived >= 3 {
                1
            } else {
                0
            };
            if target_stars > player.meta.veteran_stars {
                let gained = target_stars - player.meta.veteran_stars;
                player.meta.veteran_stars = target_stars;
                for _ in 0..gained {
                    apply_core_bonus(&mut player.attributes, player.position, 1);
                }
            }
            // Vessel growth after surviving on the pitch.
            if appeared && player.meta.class == Some(PlayerClass::Vessel) {
                let extra = archetype_def(self.archetype).vessel_extra_bonus as usize;
                let keys = position_key_attributes(player.position);
                let count = (2 + extra).min(keys.len());
                for attr in keys.into_iter().take(count) {
                    bump_attribute(&mut player.attributes, attr, 1);
                }
                self.vessels_grown = self.vessels_grown.saturating_add(1);
                meta.lifetime_stats.vessels_grown += 1;
            }
        }

        // Remove claimed players, return their trinkets to the stash.
        for record in &claimed_records {
            if let Some(index) = self
                .squad
                .iter()
                .position(|player| player.id == record.player_id)
            {
                let removed = self.squad.remove(index);
                if let Some(trinket) = removed.meta.trinket {
                    self.trinket_stash.push(trinket);
                }
            }
            self.memorial.push(record.clone());
            meta.lifetime_stats.total_claims += 1;
            self.claims_total += 1;
        }
        if !claimed_records.is_empty() {
            self.reassign_captain();
            if self.squad.len() < 11 {
                // Emergency call-up: fill with raw dregs so the run can continue.
                while self.squad.len() < 11 {
                    let id = self.next_player_id;
                    self.next_player_id += 1;
                    self.squad.push(make_emergency_dreg(id, self.seed));
                }
            }
            if !self.valid_lineup(&self.starters) {
                self.starters = auto_starters(&self.squad, self.tactics);
            }
        }

        // Victory relief is squad-wide (-12 Stress).
        if won {
            for player in &mut self.squad {
                player.meta.stress = player.meta.stress.saturating_sub(12);
            }
            for player in &mut self.squad {
                if afflicted_ids.contains(&player.id) {
                    player.meta.stress = 65;
                }
            }
            if virtues > 0 {
                self.virtue_wins += 1;
                meta.lifetime_stats.virtue_wins += 1;
            }
        }

        // Bounty evaluation.
        let bounty_selected = self.selected_bounty;
        let mut bounty_completed = false;
        let mut bounty_reward_crowns = 0u32;
        let mut bounty_trinket = None;
        if let Some(kind) = bounty_selected {
            bounty_completed = bounty_qualifies(
                kind,
                won,
                user_goals,
                opponent_goals,
                user_yellow_cards + user_red_cards,
                top_scorer_goals,
                dreg_starters,
            );
            if bounty_completed {
                bounty_reward_crowns =
                    ((kind.reward_crowns() as f32) * self.bounty_multiplier()).round() as u32;
                self.bounties_completed = self.bounties_completed.saturating_add(1);
                meta.lifetime_stats.total_bounties_completed += 1;
                if let Some(rarity) = kind.reward_trinket() {
                    if rarity == TrinketRarity::Rare {
                        let mut rng = self.rng();
                        let id = TrinketId::RARE[rng.range_usize(0, TrinketId::RARE.len() - 1)];
                        self.trinket_stash.push(id);
                        meta.discovered_trinkets.insert(id);
                        self.trinkets_found = self.trinkets_found.saturating_add(1);
                        meta.lifetime_stats.total_trinkets_found += 1;
                        bounty_trinket = Some(id);
                    }
                }
            }
        }

        // Grounded Crown payout.
        let m = self.match_number.min(15);
        let extra_endless = self.match_number.saturating_sub(15);
        let base_purse = 70 + m.saturating_sub(1) * 6 + extra_endless * 8;
        let win_bonus = if won {
            90 + m.saturating_sub(1) * 8 + extra_endless * 10
        } else {
            0
        };
        let goal_diff_bonus = if won {
            u32::from(user_goals.saturating_sub(opponent_goals)).min(5) * 12
        } else {
            0
        };
        let guild = archetype_def(self.archetype);
        let clean_sheet_bonus = if clean_sheet {
            30 + m.saturating_sub(1) * 2
                + if self.archetype.canonical() == StarterArchetype::IronBrotherhood {
                    30
                } else {
                    0
                }
        } else {
            0
        };
        let boss_bounty = if won && opponent.boss_kind.is_some() {
            match self.match_number {
                5 => 80 + self.match_number.saturating_sub(5) * 4,
                10 => 140,
                15 => 220,
                _ => 160 + extra_endless * 20,
            }
        } else {
            0
        };
        let raw_total = base_purse
            + win_bonus
            + goal_diff_bonus
            + clean_sheet_bonus
            + boss_bounty
            + bounty_reward_crowns;
        let crown_mult = self.crown_multiplier();
        let crown_bonus = ((raw_total as f32) * (crown_mult - 1.0)).round().max(0.0) as u32;
        let total = raw_total + crown_bonus;
        let payout = PayoutBreakdown {
            base_purse,
            win_bonus,
            goal_diff_bonus,
            clean_sheet_bonus,
            boss_bounty,
            bounty_bonus: bounty_reward_crowns,
            crown_bonus,
            total,
        };
        self.chips = self.chips.saturating_add(total);
        self.chips_earned = self.chips_earned.saturating_add(total);
        self.max_chips_held = self.max_chips_held.max(self.chips);
        meta.lifetime_stats.chips_earned = meta
            .lifetime_stats
            .chips_earned
            .saturating_add(u64::from(total));

        self.matches_played += 1;
        if won {
            self.wins += 1;
        } else {
            self.hearts = self.hearts.saturating_sub(1);
            self.hearts_lost = self.hearts_lost.saturating_add(1);
        }
        if clean_sheet {
            self.clean_sheets_run += 1;
        }
        if self.match_number > 15 {
            self.endless_reached = self.endless_reached.max(self.match_number);
            meta.lifetime_stats.best_endless_match = meta
                .lifetime_stats
                .best_endless_match
                .max(self.match_number);
        }
        if won && opponent.boss_kind.is_some() {
            meta.lifetime_stats.bosses_beaten.insert(self.match_number);
            // Boss victories award a free pick of 3 Boss trinkets.
            let mut rng = self.rng();
            let mut pool = TrinketId::BOSS.to_vec();
            let mut offers = Vec::new();
            while offers.len() < 3 && !pool.is_empty() {
                let index = rng.range_usize(0, pool.len() - 1);
                offers.push(pool.remove(index));
            }
            self.pending_boss_trinkets = offers;
        }
        if won && self.match_number == 15 {
            self.cleared_15 = true;
            meta.lifetime_stats
                .cleared_archetypes_15
                .insert(self.archetype.canonical());
            if self.run_modifiers.contains(&RunModifier::HyperMode) {
                meta.lifetime_stats.hyper_runs_cleared += 1;
            }
            if self.run_modifiers.contains(&RunModifier::HighStakes) {
                meta.lifetime_stats.high_stakes_runs_cleared += 1;
            }
            if self.hearts_lost == 0 {
                meta.lifetime_stats.flawless_15_clears += 1;
            }
        }
        if won
            && report
                .shootout
                .as_ref()
                .is_some_and(|shootout| shootout.sudden_death && shootout.winner == user_side)
        {
            meta.lifetime_stats.sudden_death_shootout_wins += 1;
        }
        meta.lifetime_stats.matches_played += 1;
        if won {
            meta.lifetime_stats.match_wins += 1;
        }
        meta.lifetime_stats.goals_scored += u64::from(user_goals);
        meta.lifetime_stats.max_goals_by_player = meta
            .lifetime_stats
            .max_goals_by_player
            .max(u32::from(top_scorer_goals_value));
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
        meta.lifetime_stats.max_tavern_tier =
            meta.lifetime_stats.max_tavern_tier.max(self.tavern_tier);
        if won && max_user_deficit >= 2 {
            meta.lifetime_stats.wins_after_trailing_two += 1;
        }
        let _ = guild;

        let summary = CasinoMatchSummary {
            match_number: self.match_number,
            is_endless: self.match_number > 15,
            is_boss: opponent.boss_kind.is_some(),
            opponent_name: opponent.name.clone(),
            boss_title: opponent.boss_title.clone(),
            home_goals: user_goals,
            away_goals: opponent_goals,
            won,
            shootout_home: report.shootout.as_ref().map(|s| s.home_penalties),
            shootout_away: report.shootout.as_ref().map(|s| s.away_penalties),
            shootout_detail: report
                .shootout
                .as_ref()
                .and_then(|shootout| shootout.detail.clone()),
            user_yellow_cards,
            user_red_cards,
            user_goals,
            opponent_goals,
            clean_sheet,
            max_user_deficit,
            top_scorer_name,
            top_scorer_goals: top_scorer_goals_value,
            class_procs,
            bond_procs,
            resolve_tests,
            virtues,
            afflictions,
            wounds_inflicted,
            claims: claimed_records,
            dreg_starters,
            bounty_selected,
            bounty_completed,
            bounty_trinket,
        };
        self.last_match = Some(summary.clone());
        self.last_payout = Some(payout.clone());

        // Discover classes/trinkets/quirks encountered by the squad.
        for player in &self.squad {
            if let Some(class) = player.meta.class {
                meta.discovered_classes.insert(class);
            }
            if let Some(trinket) = player.meta.trinket {
                meta.discovered_trinkets.insert(trinket);
            }
            for quirk in &player.meta.quirks {
                meta.discovered_quirks.insert(*quirk);
            }
        }
        for trinket in &self.trinket_stash {
            meta.discovered_trinkets.insert(*trinket);
        }

        let final_boss_victory = won && self.match_number == 15;
        if self.hearts == 0 {
            self.phase = RunPhase::RunOver;
            record_hall_of_fame(meta, self);
        } else if final_boss_victory {
            self.phase = RunPhase::AwaitingEndlessChoice;
        } else {
            self.phase = RunPhase::PostMatch;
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
}

fn pick_dark_quirk(existing: &[QuirkId]) -> Option<QuirkId> {
    let candidates = [
        QuirkId::HotHead,
        QuirkId::Selfish,
        QuirkId::Choker,
        QuirkId::GlassBones,
        QuirkId::FrailLungs,
        QuirkId::Mercenary,
    ];
    candidates
        .into_iter()
        .find(|quirk| !existing.contains(quirk))
}

fn make_emergency_dreg(id: PlayerId, seed: u64) -> CasinoPlayer {
    let mut rng = SplitMix64::new(seed ^ u64::from(id).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let attributes =
        super::archetypes::generate_attributes(Position::CentreMidfielder, 106, &mut rng);
    CasinoPlayer {
        id,
        name: format!("Emergency Dreg {id}"),
        age: 24,
        nation: "Albion".to_string(),
        position: Position::CentreMidfielder,
        secondary_positions: Vec::new(),
        attributes,
        stamina: 100.0,
        max_stamina: 100.0,
        meta: ChaosPlayerMeta {
            is_dreg: true,
            class: None,
            quirks: vec![QuirkId::IronLungs],
            trinket: None,
            veteran_stars: 0,
            stress: 0,
            resolve_state: None,
            wound: WoundState::Healthy,
            scars: 0,
            matches_survived: 0,
        },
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
pub enum SurgeonTreatment {
    Heal,
    Calm,
    Purge,
    RelightTorch,
}

impl SurgeonTreatment {
    pub const ALL: [Self; 4] = [Self::Heal, Self::Calm, Self::Purge, Self::RelightTorch];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Heal => "heal",
            Self::Calm => "calm",
            Self::Purge => "purge",
            Self::RelightTorch => "relight_torch",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|entry| entry.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Heal => "Mend Wounds",
            Self::Calm => "Calm Stress (-50)",
            Self::Purge => "Purge Negative Quirk",
            Self::RelightTorch => "Relight Torch (+1 Life)",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Heal => "Heal Wounded or Battered to Healthy and restore +35% stamina.",
            Self::Calm => "Reduce a player's Stress by 50.",
            Self::Purge => "Remove one Negative Quirk from a player.",
            Self::RelightTorch => "Relight one dead Torch. Once per run.",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BloodPactKind {
    Empower,
    Awaken,
}

impl BloodPactKind {
    pub const ALL: [Self; 2] = [Self::Empower, Self::Awaken];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Empower => "empower",
            Self::Awaken => "awaken",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|entry| entry.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Empower => "Carve the Flesh",
            Self::Awaken => "Awaken a Dreg",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Empower => "+3 to 3 core attributes; +35 Stress and a dark Negative Quirk.",
            Self::Awaken => {
                "Turn a Classless Dreg into a Class player; +35 Stress and a dark quirk."
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloodPactResult {
    pub player_id: PlayerId,
    pub player_name: String,
    pub pact: BloodPactKind,
    pub detail: String,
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

/// Create a fresh Chaos run and update persistent meta.
pub fn start_run(
    meta: &mut CasinoMeta,
    archetype: StarterArchetype,
    seed: u64,
) -> Result<CasinoRun, String> {
    start_run_with_modifiers(meta, archetype, seed, &[])
}

pub fn start_run_with_modifiers(
    meta: &mut CasinoMeta,
    archetype: StarterArchetype,
    seed: u64,
    modifiers: &[RunModifier],
) -> Result<CasinoRun, String> {
    if archetype.is_legacy() || !meta.archetype_available(archetype) {
        return Err(format!(
            "{} is still locked by a challenge",
            archetype_def(archetype).name
        ));
    }
    let run_modifiers: BTreeSet<RunModifier> = modifiers.iter().copied().collect();
    for modifier in &run_modifiers {
        if !meta.modifier_unlocked(*modifier) {
            return Err(format!(
                "{} is still locked: {}",
                modifier.name(),
                modifier.unlock_hint()
            ));
        }
    }
    meta.normalize();
    meta.lifetime_stats.runs_started += 1;
    meta.unlocked_archetypes.insert(archetype);
    let def = archetype_def(archetype);
    let squad = generate_starter_squad(archetype, seed);
    let captain_id = squad
        .iter()
        .find(|player| !player.meta.is_dreg)
        .map(|player| player.id);
    let tactics = Tactics::default();
    let starters = auto_starters(&squad, tactics);
    for player in &squad {
        if let Some(class) = player.meta.class {
            meta.discovered_classes.insert(class);
        }
        if let Some(trinket) = player.meta.trinket {
            meta.discovered_trinkets.insert(trinket);
        }
        for quirk in &player.meta.quirks {
            meta.discovered_quirks.insert(*quirk);
        }
    }
    let starting_hearts = 3u8;
    let hearts = if run_modifiers.contains(&RunModifier::HighStakes) {
        starting_hearts.saturating_sub(1).max(1)
    } else {
        starting_hearts
    };
    let starting_chips = def.starting_chips + meta.starting_chips_bonus();
    let mut run = CasinoRun {
        seed,
        rng_counter: 0,
        archetype,
        hearts,
        chips: starting_chips,
        max_chips_held: starting_chips,
        match_number: 1,
        matches_played: 0,
        wins: 0,
        phase: RunPhase::PreMatch,
        squad,
        starters,
        captain_id,
        tactics,
        next_player_id: 16,
        tavern_tier: 1,
        tavern_recruits: Vec::new(),
        refresh_count_this_visit: 0,
        trinket_stash: Vec::new(),
        peddler_offers: Vec::new(),
        pending_boss_trinkets: Vec::new(),
        altar_used_this_visit: false,
        torches_relit: 0,
        bounty_offers: Vec::new(),
        selected_bounty: None,
        last_payout: None,
        last_match: None,
        last_minutes: BTreeMap::new(),
        last_challenges_completed: Vec::new(),
        memorial: Vec::new(),
        clean_sheets_run: 0,
        chips_earned: 0,
        chips_spent: 0,
        cleared_15: false,
        endless_reached: 0,
        run_modifiers,
        hearts_lost: 0,
        class_proc_totals: BTreeMap::new(),
        bond_proc_totals: BTreeMap::new(),
        blood_bonds_triggered: 0,
        sworn_brethren_triggered: 0,
        deaths_door_survived: 0,
        virtue_wins: 0,
        dregs_promoted: 0,
        bounties_completed: 0,
        trinkets_found: 0,
        vessels_grown: 0,
        resolve_tests_total: 0,
        virtues_total: 0,
        afflictions_total: 0,
        claims_total: 0,
        _legacy_padding: 0,
    };
    run.roll_bounty_offers();
    run.fill_tavern_wagon();
    run.roll_peddler_offers();
    meta.lifetime_stats.best_chips_held =
        meta.lifetime_stats.best_chips_held.max(run.max_chips_held);
    meta.normalize();
    Ok(run)
}

pub fn record_hall_of_fame(meta: &mut CasinoMeta, run: &CasinoRun) {
    meta.lifetime_stats.runs_completed += 1;
    if run.cleared_15 {
        meta.lifetime_stats.runs_cleared_15 += 1;
        meta.lifetime_stats
            .cleared_archetypes_15
            .insert(run.archetype.canonical());
    }
    let base_score = run
        .matches_played
        .saturating_mul(100)
        .saturating_add(run.wins.saturating_mul(60))
        .saturating_add(run.chips / 4)
        .saturating_add(run.dregs_promoted.saturating_mul(120))
        .saturating_add(run.blood_bonds_triggered.saturating_mul(20))
        .saturating_add(if run.cleared_15 { 750 } else { 0 })
        .saturating_add(u32::from(run.hearts).saturating_mul(100))
        .saturating_add(run.endless_reached.saturating_sub(15).saturating_mul(50));
    let score_multiplier = run.score_multiplier();
    let score = ((base_score as f32) * score_multiplier).round() as u32;
    let entry = CasinoHallOfFameEntry {
        score,
        archetype: run.archetype.canonical(),
        matches_won: run.wins,
        match_number: run.match_number,
        endless_reached: run.endless_reached.saturating_sub(15),
        chips: run.chips,
        evolutions: 0,
        hearts_left: run.hearts,
        cleared_15: run.cleared_15,
        crown: run.cleared_15,
        seed: run.seed,
        run_modifiers: run.run_modifiers.clone(),
        score_multiplier,
        memorial_count: run.memorial.len() as u32,
        tavern_tier: run.tavern_tier,
        dregs_promoted: run.dregs_promoted,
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
    record_hall_of_fame(meta, &final_run);
    meta.hall_of_fame
        .first()
        .cloned()
        .unwrap_or(CasinoHallOfFameEntry {
            score: 0,
            archetype: run.archetype.canonical(),
            matches_won: run.wins,
            match_number: run.match_number,
            endless_reached: run.endless_reached.saturating_sub(15),
            chips: run.chips,
            evolutions: 0,
            hearts_left: run.hearts,
            cleared_15: run.cleared_15,
            crown: run.cleared_15,
            seed: run.seed,
            run_modifiers: run.run_modifiers.clone(),
            score_multiplier: run.score_multiplier(),
            memorial_count: run.memorial.len() as u32,
            tavern_tier: run.tavern_tier,
            dregs_promoted: run.dregs_promoted,
        })
}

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
                    let wound_penalty = match player.meta.wound {
                        WoundState::Healthy => 0.0,
                        WoundState::Battered => 10.0,
                        WoundState::Wounded => 45.0,
                    };
                    let stress_penalty = f32::from(player.meta.stress) * 0.08;
                    fit.powi(2) * (ability - wound_penalty - stress_penalty + 1.0)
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

pub fn compute_blood_bonds(
    squad: &[CasinoPlayer],
    starters: &[PlayerId],
    formation: Formation,
) -> Vec<ActiveBloodBond> {
    if starters.len() != 11 {
        return Vec::new();
    }
    let adjacency = formation_slot_adjacency(formation);
    let mut bonds: Vec<ActiveBloodBond> = Vec::new();
    let mut seen_kinds: BTreeSet<BloodBondKind> = BTreeSet::new();
    for (first_slot, neighbours) in adjacency.iter().enumerate() {
        let Some(first_id) = starters.get(first_slot).copied() else {
            continue;
        };
        let Some(first) = squad.iter().find(|player| player.id == first_id) else {
            continue;
        };
        for &second_slot in neighbours {
            if second_slot <= first_slot {
                continue;
            }
            let Some(second_id) = starters.get(second_slot).copied() else {
                continue;
            };
            let Some(second) = squad.iter().find(|player| player.id == second_id) else {
                continue;
            };
            let pair = (first.meta.class, second.meta.class);
            let kind = match pair {
                (Some(PlayerClass::Puppeteer), Some(PlayerClass::Executioner))
                | (Some(PlayerClass::Executioner), Some(PlayerClass::Puppeteer)) => {
                    Some(BloodBondKind::Guillotine)
                }
                (Some(PlayerClass::Butcher), Some(PlayerClass::Sentinel))
                | (Some(PlayerClass::Sentinel), Some(PlayerClass::Butcher)) => {
                    Some(BloodBondKind::IronAbattoir)
                }
                (Some(PlayerClass::Marauder), Some(PlayerClass::Juggernaut))
                | (Some(PlayerClass::Juggernaut), Some(PlayerClass::Marauder)) => {
                    Some(BloodBondKind::GallowsCross)
                }
                (Some(PlayerClass::Flagellant), Some(PlayerClass::Saboteur))
                | (Some(PlayerClass::Saboteur), Some(PlayerClass::Flagellant)) => {
                    Some(BloodBondKind::Inquisition)
                }
                _ => None,
            };
            if let Some(kind) = kind {
                if seen_kinds.insert(kind) {
                    bonds.push(ActiveBloodBond {
                        kind,
                        player_ids: vec![first.id, second.id],
                        slot_indices: vec![first_slot, second_slot],
                    });
                }
            }
        }
    }
    // Sworn Brethren: a connected component of 3+ adjacent same-nation starters.
    let mut visited = [false; 11];
    let mut best_component: Vec<usize> = Vec::new();
    for start in 0..11 {
        if visited[start] {
            continue;
        }
        let Some(start_id) = starters.get(start).copied() else {
            continue;
        };
        let Some(start_player) = squad.iter().find(|player| player.id == start_id) else {
            continue;
        };
        if start_player.nation.is_empty() {
            continue;
        }
        let nation = start_player.nation.clone();
        let mut stack = vec![start];
        let mut component = Vec::new();
        visited[start] = true;
        while let Some(slot) = stack.pop() {
            component.push(slot);
            for &neighbour in &adjacency[slot] {
                if visited[neighbour] {
                    continue;
                }
                let Some(id) = starters.get(neighbour).copied() else {
                    continue;
                };
                let Some(player) = squad.iter().find(|player| player.id == id) else {
                    continue;
                };
                if player.nation == nation {
                    visited[neighbour] = true;
                    stack.push(neighbour);
                }
            }
        }
        if component.len() > best_component.len() {
            best_component = component;
        }
    }
    if best_component.len() >= 3 {
        let player_ids: Vec<PlayerId> = best_component
            .iter()
            .filter_map(|slot| starters.get(*slot).copied())
            .collect();
        if !seen_kinds.contains(&BloodBondKind::SwornBrethren) {
            bonds.push(ActiveBloodBond {
                kind: BloodBondKind::SwornBrethren,
                player_ids,
                slot_indices: best_component,
            });
        }
    }
    bonds
}

pub fn starter_adjacency(
    squad: &[CasinoPlayer],
    starters: &[PlayerId],
    formation: Formation,
) -> BTreeMap<PlayerId, Vec<PlayerId>> {
    let graph = formation_slot_adjacency(formation);
    let mut map = BTreeMap::new();
    if starters.len() != 11 {
        return map;
    }
    let ids: Vec<PlayerId> = starters.to_vec();
    for (slot, neighbours) in graph.iter().enumerate() {
        let Some(id) = ids.get(slot).copied() else {
            continue;
        };
        if !squad.iter().any(|player| player.id == id) {
            continue;
        }
        let adjacent = neighbours
            .iter()
            .filter_map(|neighbour| ids.get(*neighbour).copied())
            .collect();
        map.insert(id, adjacent);
    }
    map
}

pub fn formation_slot_adjacency(formation: Formation) -> Vec<Vec<usize>> {
    let slots = formation.slots();
    let line_rank = |line: FormationLine| -> i8 {
        match line {
            FormationLine::Goalkeeper => 0,
            FormationLine::Defence => 1,
            FormationLine::Midfield => 2,
            FormationLine::Attack => 3,
        }
    };
    let mut graph = vec![Vec::new(); slots.len()];
    for first in 0..slots.len() {
        for second in (first + 1)..slots.len() {
            let first_line = line_rank(slots[first].line);
            let second_line = line_rank(slots[second].line);
            let line_diff = (first_line - second_line).abs();
            let lane_diff = (slots[first].lane as i8 - slots[second].lane as i8).abs();
            let adjacent = if line_diff == 0 {
                lane_diff <= 1
            } else if line_diff == 1 {
                lane_diff <= 1
            } else {
                false
            };
            if adjacent {
                graph[first].push(second);
                graph[second].push(first);
            }
        }
    }
    graph
}

fn bounty_qualifies(
    kind: BountyKind,
    won: bool,
    user_goals: u8,
    opponent_goals: u8,
    cards: u8,
    top_scorer_goals: u8,
    dreg_starters: u8,
) -> bool {
    match kind {
        BountyKind::DregVanguard => won && dreg_starters >= 3,
        BountyKind::CleanSheet => opponent_goals == 0,
        BountyKind::GoalFest => user_goals >= 3,
        BountyKind::WinByTwo => won && user_goals >= opponent_goals.saturating_add(2),
        BountyKind::NoCards => won && cards == 0,
        BountyKind::Brace => top_scorer_goals >= 2,
    }
}

fn home_short(archetype: StarterArchetype) -> &'static str {
    match archetype.canonical() {
        StarterArchetype::PenalLegion => "PEN",
        StarterArchetype::FallenAcademy => "ACA",
        StarterArchetype::IronBrotherhood => "IRO",
        StarterArchetype::BloodCult => "BLD",
        StarterArchetype::GildedMercenaries => "GIL",
        StarterArchetype::Watchmen => "WAT",
        _ => "CHA",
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

pub fn position_group_code(position: Position) -> &'static str {
    match position.group() {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    }
}

pub fn callout_intensity_label(intensity: CalloutIntensity) -> &'static str {
    match intensity {
        CalloutIntensity::Normal => "normal",
        CalloutIntensity::Big => "big",
        CalloutIntensity::Grim => "grim",
    }
}

pub fn stress_resolve_label(resolve: Option<ResolveState>) -> Option<String> {
    resolve.map(|state| state.label())
}

pub fn virtue_bonus_label(kind: VirtueKind) -> &'static str {
    kind.name()
}

pub fn affliction_penalty_label(kind: AfflictionKind) -> &'static str {
    kind.name()
}

pub fn callout_kind_code(kind: CalloutKind) -> &'static str {
    match kind {
        CalloutKind::ClassProc => "class_proc",
        CalloutKind::ResolveVirtue => "resolve_virtue",
        CalloutKind::ResolveAffliction => "resolve_affliction",
        CalloutKind::Wound => "wound",
        CalloutKind::Claimed => "claimed",
        CalloutKind::BloodBond => "blood_bond",
        CalloutKind::MatchNote => "match_note",
    }
}
