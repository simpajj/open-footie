//! Draft Royale lobby state machine: setup, economy, drafting, hero powers,
//! matchmaking, shared pool conservation, eliminations and AI opponents.

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

use crate::attributes::Position;
use crate::match_engine::{Formation, MatchTeam};
use crate::rng::SplitMix64;

use super::cards::{card_def, CardInstance};
use super::config::{
    key_attr_ids, match_damage_for_round, round_income, AttrId, HeroId, Tribe, ACTIVE_TRIBE_COUNT,
    BOARDROOM_FIXER_DISCOUNT, BUY_COST, COIN_CAP, DISCOVER_CHOICE_COUNT, DISCOVER_TIER_OFFSET,
    FIRST_ROUND_COINS, FREEZE_COST, GAFFER_HEALTH_BONUS, HERO_CHOICE_COUNT, HOARDER_SELL_REWARD,
    IN_FORM_COPY_COUNT, MAX_LOBBY_ROUNDS, REFRESH_COST, SELL_REWARD, STARTING_HEALTH,
    STARTING_XI_SIZE, TACTICIAN_ATTRIBUTE_BONUS, TALENT_SPOTTER_DISCOVER_CHOICE_COUNT,
    TIER_SHOP_SIZES, TIER_UPGRADE_BASE_COSTS, UPGRADE_COST_DECAY_PER_ROUND,
    WONDERKID_GROWTH_PER_ROUND, WONDERKID_MAX_GROWTH_ROUNDS, YOUTH_GURU_BONUS,
};
use super::hero::{hero_def, roll_hero_choices, HeroPowerKind};
use super::match_sim::{
    build_match_team, dominant_tribe, highlight_reel, simulate_match_sheet, starter_tribe_counts,
    HighlightEvent,
};
use super::pool::SharedPool;

const AI_MANAGER_NAMES: [&str; 7] = [
    "Marco Vialli",
    "Ingrid Solberg",
    "Tariq Hassan",
    "Dario Conti",
    "Fiona MacLeod",
    "Kenji Sato",
    "Nadia Kovac",
];

const GHOST_OPPONENT_KEY: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LobbyStatus {
    Setup,
    Transfer,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotLocation {
    Starter(usize),
    Bench(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BuyPlacement {
    Auto,
    Starter(usize),
    Bench(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoverSource {
    TripleFusion,
    ScoutMaster,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverOffer {
    pub id: u32,
    pub source: DiscoverSource,
    pub tier: u8,
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastOpponent {
    pub name: String,
    pub result: String,
    pub dominant_tribe: Option<Tribe>,
    pub was_ghost: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manager {
    pub id: u32,
    pub name: String,
    pub is_human: bool,
    pub hero: HeroId,
    pub hp: i32,
    pub max_hp: i32,
    pub coins: u32,
    pub scout_tier: u8,
    /// Raw upgrade cost after per-round decay. The effective cost may be lower
    /// for Boardroom Fixer.
    pub upgrade_cost: u32,
    pub formation: Formation,
    pub cards: BTreeMap<u32, CardInstance>,
    /// Always 11 entries, aligned to `formation.slots()`.
    pub starters: Vec<u32>,
    /// Exactly 3 slots; `None` is an empty bench slot.
    pub bench: Vec<Option<u32>>,
    pub shop: Vec<String>,
    pub shop_frozen: bool,
    pub free_refresh_used: bool,
    pub hero_power_used_this_round: bool,
    pub hoarder_armed: bool,
    pub pending_discovers: VecDeque<DiscoverOffer>,
    pub alive: bool,
    pub placement: Option<u32>,
    pub last_opponent: Option<LastOpponent>,
    pub last_opponent_key: Option<u32>,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub preferred_tribes: Vec<Tribe>,
}

impl Manager {
    fn find_slot(&self, card_id: u32) -> Option<SlotLocation> {
        if let Some(index) = self.starters.iter().position(|id| *id == card_id) {
            return Some(SlotLocation::Starter(index));
        }
        if let Some(index) = self.bench.iter().position(|slot| *slot == Some(card_id)) {
            return Some(SlotLocation::Bench(index));
        }
        None
    }

    fn slot_card(&self, location: SlotLocation) -> Option<u32> {
        match location {
            SlotLocation::Starter(index) => self.starters.get(index).copied(),
            SlotLocation::Bench(index) => self.bench.get(index).copied().flatten(),
        }
    }

    fn bench_card_ids(&self) -> Vec<u32> {
        self.bench.iter().filter_map(|slot| *slot).collect()
    }

    pub fn starter_tribe_counts(&self) -> BTreeMap<Tribe, usize> {
        starter_tribe_counts(&self.cards, &self.starters)
    }

    pub fn dominant_tribe(&self) -> Option<Tribe> {
        dominant_tribe(&self.starter_tribe_counts())
    }

    pub fn effective_upgrade_cost(&self) -> u32 {
        let discount = if self.hero == HeroId::BoardroomFixer {
            BOARDROOM_FIXER_DISCOUNT
        } else {
            0
        };
        self.upgrade_cost.saturating_sub(discount)
    }

    pub fn refresh_cost(&self) -> u32 {
        if self.hero == HeroId::WheelDealer && !self.free_refresh_used {
            0
        } else {
            REFRESH_COST
        }
    }

    pub fn discover_choice_count(&self) -> usize {
        if self.hero == HeroId::TalentSpotter {
            TALENT_SPOTTER_DISCOVER_CHOICE_COUNT
        } else {
            DISCOVER_CHOICE_COUNT
        }
    }

    pub fn has_dreg_starter(&self) -> bool {
        self.starters
            .iter()
            .any(|id| self.cards.get(id).is_some_and(CardInstance::is_dreg))
    }

    fn empty_bench_index(&self) -> Option<usize> {
        self.bench.iter().position(|slot| slot.is_none())
    }
}

#[derive(Debug, Clone)]
pub struct Ghost {
    pub name: String,
    pub hero: HeroId,
    pub scout_tier: u8,
    pub dominant_tribe: Option<Tribe>,
    pub team: MatchTeam,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundMatch {
    pub home_manager_id: Option<u32>,
    pub away_manager_id: Option<u32>,
    pub home_name: String,
    pub away_name: String,
    pub home_tier: u8,
    pub away_tier: u8,
    pub home_dominant_tribe: Option<Tribe>,
    pub away_dominant_tribe: Option<Tribe>,
    pub home_goals: u8,
    pub away_goals: u8,
    /// Damage taken by the home manager (0 for draws or ghost sides).
    pub home_damage: i32,
    pub away_damage: i32,
    pub highlights: Vec<HighlightEvent>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EliminatedEntry {
    pub manager_id: u32,
    pub name: String,
    pub is_human: bool,
    pub placement: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundResult {
    pub round: u32,
    pub human_hp_before: i32,
    pub human_hp_after: i32,
    pub human_placement: Option<u32>,
    pub human_eliminated: bool,
    pub run_finished: bool,
    pub human_match_index: Option<usize>,
    pub matches: Vec<RoundMatch>,
    pub eliminated: Vec<EliminatedEntry>,
}

#[derive(Debug, Clone)]
pub struct Lobby {
    pub seed: u64,
    pub(crate) rng: SplitMix64,
    pub status: LobbyStatus,
    pub round: u32,
    pub rounds_played: u32,
    pub active_tribes: Vec<Tribe>,
    pub banned_tribes: Vec<Tribe>,
    pub hero_choices: Vec<HeroId>,
    pub pool: SharedPool,
    pub managers: Vec<Manager>,
    pub human_id: Option<u32>,
    pub next_instance_id: u32,
    pub next_discover_id: u32,
    pub last_ghost: Option<Ghost>,
    pub winner_id: Option<u32>,
    pub notice: Option<String>,
    pub last_round_result: Option<RoundResult>,
    /// Headless test hook: continue simulating every manager (including the
    /// designated human) until one manager remains.
    pub auto_human: bool,
    pub observe_all: bool,
    /// Internal draft-turn hook: when false, the soak harness drives every
    /// manager's transfer phase itself instead of the built-in AI.
    pub(crate) auto_ai: bool,
}

impl Lobby {
    /// Create a fresh lobby in the Setup phase. Activates 5 of the 8 tribes and
    /// rolls 3 hero choices for the human manager.
    pub fn new(seed: u64) -> Self {
        let mut rng = SplitMix64::new(seed ^ 0x4452_4146_5452_4F59);
        let mut tribes = Tribe::ALL.to_vec();
        // Fisher-Yates with the deterministic lobby RNG.
        for index in (1..tribes.len()).rev() {
            let swap = rng.range_usize(0, index);
            tribes.swap(index, swap);
        }
        let active_tribes = tribes[..ACTIVE_TRIBE_COUNT].to_vec();
        let banned_tribes = tribes[ACTIVE_TRIBE_COUNT..].to_vec();
        let mut active_sorted = active_tribes.clone();
        active_sorted.sort_by_key(|tribe| tribe_index(*tribe));
        let mut banned_sorted = banned_tribes.clone();
        banned_sorted.sort_by_key(|tribe| tribe_index(*tribe));
        let hero_choices = roll_hero_choices(HERO_CHOICE_COUNT, &mut rng);
        let pool = SharedPool::new(&active_sorted);
        Self {
            seed,
            rng,
            status: LobbyStatus::Setup,
            round: 0,
            rounds_played: 0,
            active_tribes: active_sorted,
            banned_tribes: banned_sorted,
            hero_choices,
            pool,
            managers: Vec::new(),
            human_id: None,
            next_instance_id: 1,
            next_discover_id: 1,
            last_ghost: None,
            winner_id: None,
            notice: None,
            last_round_result: None,
            auto_human: false,
            observe_all: false,
            auto_ai: true,
        }
    }

    fn alloc_instance_id(&mut self) -> u32 {
        let id = self.next_instance_id;
        self.next_instance_id = self.next_instance_id.wrapping_add(1);
        id
    }

    fn alloc_discover_id(&mut self) -> u32 {
        let id = self.next_discover_id;
        self.next_discover_id = self.next_discover_id.wrapping_add(1);
        id
    }

    pub fn human_index(&self) -> Option<usize> {
        self.managers.iter().position(|manager| manager.is_human)
    }

    /// Pick one of the 3 offered managers and start Round 1.
    pub fn select_manager(&mut self, choice_index: usize) -> Result<(), String> {
        if self.status != LobbyStatus::Setup {
            return Err("lobby has already started".to_string());
        }
        let hero = *self
            .hero_choices
            .get(choice_index)
            .ok_or_else(|| "invalid manager choice".to_string())?;

        // Every lobby uses all 8 heroes once: human picks one, AI get the rest.
        let mut ai_heroes: Vec<HeroId> = HeroId::ALL
            .iter()
            .copied()
            .filter(|id| *id != hero)
            .collect();
        for index in (1..ai_heroes.len()).rev() {
            let swap = self.rng.range_usize(0, index);
            ai_heroes.swap(index, swap);
        }

        let active = self.active_tribes.clone();
        // Human manager (id 0, always first).
        let human = self.create_manager(0, "You".to_string(), true, hero, &active);
        self.managers.push(human);

        for (offset, ai_name) in AI_MANAGER_NAMES.iter().enumerate() {
            let id = (offset + 1) as u32;
            let ai_hero = ai_heroes[offset];
            let manager = self.create_manager(id, (*ai_name).to_string(), false, ai_hero, &active);
            self.managers.push(manager);
        }
        self.human_id = Some(0);
        self.round = 1;
        self.status = LobbyStatus::Transfer;

        // Roll round 1 shops for all managers.
        self.roll_shops_for_round_one()?;

        // AI opponents draft immediately. In auto_human mode the designated
        // human is also driven by the AI heuristics for headless simulations.
        if self.auto_human {
            for idx in 0..self.managers.len() {
                self.ai_take_turn(idx);
            }
        } else if self.auto_ai {
            for idx in 0..self.managers.len() {
                if self.managers[idx].is_human {
                    continue;
                }
                self.ai_take_turn(idx);
            }
        }
        Ok(())
    }

    fn create_manager(
        &mut self,
        id: u32,
        name: String,
        is_human: bool,
        hero: HeroId,
        active_tribes: &[Tribe],
    ) -> Manager {
        let max_hp = STARTING_HEALTH
            + if hero == HeroId::Gaffer {
                GAFFER_HEALTH_BONUS
            } else {
                0
            };
        let formation = if is_human {
            Formation::FourFourTwo
        } else {
            Formation::ALL[self.rng.range_usize(0, Formation::ALL.len() - 1)]
        };
        let upgrade_cost = TIER_UPGRADE_BASE_COSTS[1];
        let mut cards = BTreeMap::new();
        let mut starters = Vec::with_capacity(STARTING_XI_SIZE);
        for slot in formation.slots() {
            let card_id = self.alloc_instance_id();
            cards.insert(card_id, CardInstance::dreg(card_id, slot.position));
            starters.push(card_id);
        }
        let mut preferred_tribes = Vec::new();
        if !is_human && !active_tribes.is_empty() {
            let mut pool = active_tribes.to_vec();
            for _ in 0..2 {
                if pool.is_empty() {
                    break;
                }
                let index = self.rng.range_usize(0, pool.len() - 1);
                preferred_tribes.push(pool.remove(index));
            }
        }
        Manager {
            id,
            name,
            is_human,
            hero,
            hp: max_hp,
            max_hp,
            coins: FIRST_ROUND_COINS,
            scout_tier: 1,
            upgrade_cost,
            formation,
            cards,
            starters,
            bench: vec![None; 3],
            shop: Vec::new(),
            shop_frozen: false,
            free_refresh_used: false,
            hero_power_used_this_round: false,
            hoarder_armed: false,
            pending_discovers: VecDeque::new(),
            alive: true,
            placement: None,
            last_opponent: None,
            last_opponent_key: None,
            wins: 0,
            losses: 0,
            draws: 0,
            preferred_tribes,
        }
    }

    fn roll_shops_for_round_one(&mut self) -> Result<(), String> {
        let mut offers_per_manager = Vec::with_capacity(self.managers.len());
        for manager in &self.managers {
            let size = shop_size(manager.scout_tier);
            let offers = self.pool.draw_shop(manager.scout_tier, size, &mut self.rng);
            offers_per_manager.push(offers);
        }
        for (manager, offers) in self.managers.iter_mut().zip(offers_per_manager) {
            manager.shop = offers;
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Human transfer-phase commands
    // ---------------------------------------------------------------------

    fn ensure_human_transfer(&self, block_on_discover: bool) -> Result<usize, String> {
        if self.status != LobbyStatus::Transfer {
            return Err("the lobby is not in a transfer phase".to_string());
        }
        let index = self
            .human_index()
            .ok_or_else(|| "no human manager selected".to_string())?;
        if !self.managers[index].alive {
            return Err("your run is over".to_string());
        }
        if block_on_discover && !self.managers[index].pending_discovers.is_empty() {
            return Err("claim your pending Discover before continuing".to_string());
        }
        Ok(index)
    }

    pub fn refresh_shop(&mut self) -> Result<(), String> {
        let idx = self.ensure_human_transfer(true)?;
        self.refresh_shop_for(idx)
    }

    pub fn toggle_freeze(&mut self) -> Result<(), String> {
        let idx = self.ensure_human_transfer(true)?;
        let _ = FREEZE_COST;
        self.managers[idx].shop_frozen = !self.managers[idx].shop_frozen;
        self.notice = Some(if self.managers[idx].shop_frozen {
            "Transfer window frozen — offers roll over next round.".to_string()
        } else {
            "Transfer window unfrozen.".to_string()
        });
        Ok(())
    }

    pub fn buy_card(&mut self, offer_index: usize, placement: BuyPlacement) -> Result<(), String> {
        let idx = self.ensure_human_transfer(true)?;
        self.buy_card_for(idx, offer_index, placement)
    }

    pub fn sell_card(&mut self, card_id: u32) -> Result<(), String> {
        let idx = self.ensure_human_transfer(true)?;
        self.sell_card_for(idx, card_id)
    }

    pub fn move_card(&mut self, from: SlotLocation, to: SlotLocation) -> Result<(), String> {
        let idx = self.ensure_human_transfer(false)?;
        self.move_card_for(idx, from, to)
    }

    pub fn change_formation(&mut self, formation: Formation) -> Result<(), String> {
        let idx = self.ensure_human_transfer(false)?;
        self.change_formation_for(idx, formation)
    }

    pub fn upgrade_scout_tier(&mut self) -> Result<(), String> {
        let idx = self.ensure_human_transfer(true)?;
        self.upgrade_scout_tier_for(idx)
    }

    pub fn trigger_hero_power(&mut self, target_card_id: Option<u32>) -> Result<(), String> {
        let idx = self.ensure_human_transfer(true)?;
        self.trigger_hero_power_for(idx, target_card_id)?;
        Ok(())
    }

    pub fn claim_discover(&mut self, choice_index: usize) -> Result<(), String> {
        let idx = self.ensure_human_transfer(false)?;
        self.claim_discover_for(idx, choice_index)
    }

    // ---------------------------------------------------------------------
    // Transfer actions (shared by human & AI)
    // ---------------------------------------------------------------------

    pub(crate) fn refresh_shop_for(&mut self, manager_idx: usize) -> Result<(), String> {
        let (cost, tier, size) = {
            let manager = self
                .managers
                .get(manager_idx)
                .ok_or_else(|| "unknown manager".to_string())?;
            if !manager.alive {
                return Err("manager is eliminated".to_string());
            }
            (
                manager.refresh_cost(),
                manager.scout_tier,
                shop_size(manager.scout_tier),
            )
        };
        if self.managers[manager_idx].coins < cost {
            return Err("not enough coins to refresh".to_string());
        }
        self.managers[manager_idx].coins -= cost;
        if self.managers[manager_idx].hero == HeroId::WheelDealer && cost == 0 {
            self.managers[manager_idx].free_refresh_used = true;
        }
        let old_offers = std::mem::take(&mut self.managers[manager_idx].shop);
        for def_id in old_offers {
            self.pool.return_copies(&def_id, 1);
        }
        let new_offers = self.pool.draw_shop(tier, size, &mut self.rng);
        self.managers[manager_idx].shop = new_offers;
        self.managers[manager_idx].shop_frozen = false;
        if self.managers[manager_idx].is_human {
            self.notice = Some("Transfer window refreshed.".to_string());
        }
        Ok(())
    }

    pub(crate) fn buy_card_for(
        &mut self,
        manager_idx: usize,
        offer_index: usize,
        placement: BuyPlacement,
    ) -> Result<(), String> {
        if offer_index >= self.managers[manager_idx].shop.len() {
            return Err("that shop offer no longer exists".to_string());
        }
        if self.managers[manager_idx].coins < BUY_COST {
            return Err(format!("not enough coins (need {BUY_COST})"));
        }
        // Validate placement target before mutating anything.
        match placement {
            BuyPlacement::Starter(index) if index >= 11 => {
                return Err("invalid starting-XI slot".to_string())
            }
            BuyPlacement::Bench(index) if index >= 3 => {
                return Err("invalid bench slot".to_string())
            }
            _ => {}
        }
        let def_id = self.managers[manager_idx].shop[offer_index].clone();
        let definition =
            card_def(&def_id).ok_or_else(|| format!("unknown card definition: {def_id}"))?;
        self.managers[manager_idx].shop.remove(offer_index);
        self.managers[manager_idx].coins -= BUY_COST;
        let card_id = self.alloc_instance_id();
        let instance = CardInstance::new(card_id, definition);
        self.place_new_card(manager_idx, instance, placement)?;
        self.check_triple_fusion(manager_idx, card_id)?;
        if self.managers[manager_idx].is_human {
            self.notice = Some(format!("Signed {} for {BUY_COST} Coins.", definition.name));
        }
        Ok(())
    }

    pub(crate) fn sell_card_for(&mut self, manager_idx: usize, card_id: u32) -> Result<(), String> {
        let (location, is_human) = {
            let manager = self
                .managers
                .get(manager_idx)
                .ok_or_else(|| "unknown manager".to_string())?;
            let card = manager
                .cards
                .get(&card_id)
                .ok_or_else(|| "player is not in your squad".to_string())?;
            if card.is_dreg() {
                return Err("Academy Dregs have no sell value".to_string());
            }
            let location = manager
                .find_slot(card_id)
                .ok_or_else(|| "player is not deployed".to_string())?;
            (location, manager.is_human)
        };
        let reward = if self.managers[manager_idx].hoarder_armed {
            self.managers[manager_idx].hoarder_armed = false;
            HOARDER_SELL_REWARD
        } else {
            SELL_REWARD
        };
        // `clear_slot_filling_dreg` removes the card, backfills a starter with
        // a Dreg, and returns the sold copies to the shared pool.
        self.clear_slot_filling_dreg(manager_idx, location)?;
        let coins = self.managers[manager_idx].coins;
        self.managers[manager_idx].coins = (coins + reward).min(COIN_CAP);
        if is_human {
            self.notice = Some(format!("Sold player for {reward} Coin(s)."));
        }
        Ok(())
    }

    fn move_card_for(
        &mut self,
        manager_idx: usize,
        from: SlotLocation,
        to: SlotLocation,
    ) -> Result<(), String> {
        if from == to {
            return Ok(());
        }
        let manager = self
            .managers
            .get(manager_idx)
            .ok_or_else(|| "unknown manager".to_string())?;
        match (from, to) {
            (SlotLocation::Starter(a), SlotLocation::Starter(b)) => {
                if a >= 11 || b >= 11 {
                    return Err("invalid starting-XI slot".to_string());
                }
            }
            (SlotLocation::Bench(a), SlotLocation::Bench(b)) => {
                if a >= 3 || b >= 3 {
                    return Err("invalid bench slot".to_string());
                }
            }
            (SlotLocation::Starter(a), SlotLocation::Bench(b)) => {
                if a >= 11 || b >= 3 {
                    return Err("invalid slot".to_string());
                }
            }
            (SlotLocation::Bench(a), SlotLocation::Starter(b)) => {
                if a >= 3 || b >= 11 {
                    return Err("invalid slot".to_string());
                }
            }
        }
        let from_card = manager.slot_card(from);

        let needs_new_dreg = matches!(from, SlotLocation::Bench(_)) && from_card.is_none();
        if needs_new_dreg {
            return Err("no player in that bench slot".to_string());
        }

        match (from, to) {
            (SlotLocation::Starter(a), SlotLocation::Starter(b)) => {
                let card_a = self.managers[manager_idx].starters[a];
                let card_b = self.managers[manager_idx].starters[b];
                self.managers[manager_idx].starters[a] = card_b;
                self.managers[manager_idx].starters[b] = card_a;
            }
            (SlotLocation::Bench(a), SlotLocation::Bench(b)) => {
                let card_a = self.managers[manager_idx].bench[a];
                let card_b = self.managers[manager_idx].bench[b];
                self.managers[manager_idx].bench[a] = card_b;
                self.managers[manager_idx].bench[b] = card_a;
            }
            (SlotLocation::Starter(a), SlotLocation::Bench(b)) => {
                let starter_card = self.managers[manager_idx].starters[a];
                match self.managers[manager_idx].bench[b] {
                    Some(bench_card) => {
                        self.managers[manager_idx].bench[b] = Some(starter_card);
                        self.managers[manager_idx].starters[a] = bench_card;
                    }
                    None => {
                        self.managers[manager_idx].bench[b] = Some(starter_card);
                        self.fill_starter_dreg(manager_idx, a)?;
                    }
                }
            }
            (SlotLocation::Bench(a), SlotLocation::Starter(b)) => {
                let bench_card = self.managers[manager_idx].bench[a]
                    .ok_or_else(|| "no player in that bench slot".to_string())?;
                let starter_card = self.managers[manager_idx].starters[b];
                self.managers[manager_idx].bench[a] = Some(starter_card);
                self.managers[manager_idx].starters[b] = bench_card;
            }
        }
        Ok(())
    }

    fn change_formation_for(
        &mut self,
        manager_idx: usize,
        formation: Formation,
    ) -> Result<(), String> {
        let old_starters = self.managers[manager_idx].starters.clone();
        let mut remaining: Vec<u32> = old_starters;
        let mut new_starters = Vec::with_capacity(11);
        for slot in formation.slots() {
            let mut best_index = 0usize;
            let mut best_fit = f32::MIN;
            for (index, card_id) in remaining.iter().enumerate() {
                let fit = self.managers[manager_idx]
                    .cards
                    .get(card_id)
                    .map(|card| slot_fit(slot.position, card))
                    .unwrap_or(0.0);
                if fit > best_fit {
                    best_fit = fit;
                    best_index = index;
                }
            }
            new_starters.push(remaining.remove(best_index));
        }
        self.managers[manager_idx].formation = formation;
        self.managers[manager_idx].starters = new_starters;
        if self.managers[manager_idx].is_human {
            self.notice = Some(format!("Formation set to {}.", formation.code()));
        }
        Ok(())
    }

    pub(crate) fn upgrade_scout_tier_for(&mut self, manager_idx: usize) -> Result<(), String> {
        let manager = self
            .managers
            .get(manager_idx)
            .ok_or_else(|| "unknown manager".to_string())?;
        if manager.scout_tier >= 6 {
            return Err("Scout Network is already at Tier 6".to_string());
        }
        let cost = manager.effective_upgrade_cost();
        if manager.coins < cost {
            return Err(format!("not enough coins to upgrade (need {cost})"));
        }
        let manager = &mut self.managers[manager_idx];
        manager.coins -= cost;
        manager.scout_tier += 1;
        manager.upgrade_cost = if manager.scout_tier < 6 {
            TIER_UPGRADE_BASE_COSTS[usize::from(manager.scout_tier)]
        } else {
            0
        };
        if manager.is_human {
            self.notice = Some(format!(
                "Scout Network upgraded to Tier {}.",
                manager.scout_tier
            ));
        }
        Ok(())
    }

    pub(crate) fn trigger_hero_power_for(
        &mut self,
        manager_idx: usize,
        target_card_id: Option<u32>,
    ) -> Result<(), String> {
        let (hero, used, coins, scout_tier, is_human) = {
            let manager = self
                .managers
                .get(manager_idx)
                .ok_or_else(|| "unknown manager".to_string())?;
            (
                manager.hero,
                manager.hero_power_used_this_round,
                manager.coins,
                manager.scout_tier,
                manager.is_human,
            )
        };
        let definition = hero_def(hero);
        if definition.kind == HeroPowerKind::Passive {
            return Err(format!("{} is a passive power", definition.name));
        }
        if used {
            return Err("hero power has already been used this round".to_string());
        }
        if coins < definition.cost {
            return Err(format!(
                "not enough coins for {} (need {})",
                definition.name, definition.cost
            ));
        }

        match hero {
            HeroId::YouthGuru => {
                let target_id = match target_card_id {
                    Some(id) => {
                        let card = self.managers[manager_idx]
                            .cards
                            .get(&id)
                            .ok_or_else(|| "target player is not in your squad".to_string())?;
                        if !is_youth_eligible(card) {
                            return Err("Youth Guru needs a U21 or Wonderkid player".to_string());
                        }
                        id
                    }
                    None => self.managers[manager_idx]
                        .cards
                        .values()
                        .filter(|card| is_youth_eligible(card))
                        .min_by_key(|card| card.id)
                        .map(|card| card.id)
                        .ok_or_else(|| "no U21 or Wonderkid players in your squad".to_string())?,
                };
                let position = self.managers[manager_idx].cards[&target_id].position;
                let key_attrs = key_attr_ids(position);
                let attr = key_attrs[self.rng.range_usize(0, key_attrs.len() - 1)];
                let manager = &mut self.managers[manager_idx];
                manager.coins -= definition.cost;
                manager.hero_power_used_this_round = true;
                if let Some(card) = manager.cards.get_mut(&target_id) {
                    card.permanent_bonus[attr.index()] =
                        card.permanent_bonus[attr.index()].saturating_add(YOUTH_GURU_BONUS);
                    card.recompute();
                    let name = card.display_name();
                    if is_human {
                        self.notice = Some(format!(
                            "Youth Guru: {name} gained +{YOUTH_GURU_BONUS} {}.",
                            attr.label()
                        ));
                    }
                }
            }
            HeroId::ScoutMaster => {
                let choice_count = self.managers[manager_idx].discover_choice_count();
                let choices = self
                    .pool
                    .draw_discover(scout_tier, choice_count, &mut self.rng);
                if choices.is_empty() {
                    return Err("no players left in your Scout Tier".to_string());
                }
                let discover_id = self.alloc_discover_id();
                let manager = &mut self.managers[manager_idx];
                manager.coins -= definition.cost;
                manager.hero_power_used_this_round = true;
                manager.pending_discovers.push_back(DiscoverOffer {
                    id: discover_id,
                    source: DiscoverSource::ScoutMaster,
                    tier: scout_tier,
                    choices,
                });
                if manager.is_human {
                    self.notice = Some(format!(
                        "Scout Master: choose a Tier {scout_tier} prospect."
                    ));
                }
            }
            HeroId::Tactician => {
                // Choose target: explicit valid target, or the weakest drafted
                // starter (falling back to the weakest bench card) so auto-target
                // actually improves the matchday XI.
                let target_id = match target_card_id {
                    Some(id) => {
                        let card = self.managers[manager_idx]
                            .cards
                            .get(&id)
                            .ok_or_else(|| "target player is not in your squad".to_string())?;
                        if card.is_dreg() {
                            return Err("cannot swap an Academy Dreg".to_string());
                        }
                        if card.in_form {
                            return Err("In-Form players cannot be swapped".to_string());
                        }
                        id
                    }
                    None => {
                        let manager = &self.managers[manager_idx];
                        let starter_target = manager
                            .starters
                            .iter()
                            .filter_map(|id| manager.cards.get(id))
                            .filter(|card| !card.is_dreg() && !card.in_form)
                            .min_by_key(|card| (card.overall(), card.tier(), card.id))
                            .map(|card| card.id);
                        starter_target
                            .or_else(|| {
                                manager
                                    .bench
                                    .iter()
                                    .flatten()
                                    .filter_map(|id| manager.cards.get(id))
                                    .filter(|card| !card.is_dreg() && !card.in_form)
                                    .min_by_key(|card| (card.overall(), card.tier(), card.id))
                                    .map(|card| card.id)
                            })
                            .ok_or_else(|| "no drafted player available to swap".to_string())?
                    }
                };
                let (old_tier, old_location, old_pos, old_def, old_copies) = {
                    let manager = &self.managers[manager_idx];
                    let card = &manager.cards[&target_id];
                    (
                        card.tier(),
                        manager
                            .find_slot(target_id)
                            .ok_or_else(|| "target player is not deployed".to_string())?,
                        card.position,
                        card.def_id.clone(),
                        copies_for_card(card),
                    )
                };
                let Some(new_def_id) =
                    self.pool
                        .take_random_of_tier_and_position(old_tier, old_pos, &mut self.rng)
                else {
                    return Err(format!(
                        "no Tier {old_tier} players left in the shared pool"
                    ));
                };
                let new_definition =
                    card_def(&new_def_id).ok_or_else(|| "unknown replacement card".to_string())?;
                let new_id = self.alloc_instance_id();
                let mut new_card = CardInstance::new(new_id, new_definition);
                for attr in AttrId::ALL {
                    new_card.permanent_bonus[attr.index()] = new_card.permanent_bonus[attr.index()]
                        .saturating_add(TACTICIAN_ATTRIBUTE_BONUS);
                }
                new_card.recompute();
                // Remove old card and return its copies; place replacement in the same slot.
                self.managers[manager_idx].cards.remove(&target_id);
                self.pool.return_copies(&old_def, old_copies);
                let manager = &mut self.managers[manager_idx];
                manager.coins -= definition.cost;
                manager.hero_power_used_this_round = true;
                let new_name = new_card.display_name();
                manager.cards.insert(new_id, new_card);
                match old_location {
                    SlotLocation::Starter(slot) => manager.starters[slot] = new_id,
                    SlotLocation::Bench(slot) => manager.bench[slot] = Some(new_id),
                }
                if is_human {
                    self.notice = Some(format!(
                        "Tactician: swapped for {new_name} (Tier {old_tier})."
                    ));
                }
            }
            HeroId::Hoarder => {
                let manager = &mut self.managers[manager_idx];
                manager.coins -= definition.cost;
                manager.hero_power_used_this_round = true;
                manager.hoarder_armed = true;
                if is_human {
                    self.notice =
                        Some("Hoarder: your next sale this round earns 2 Coins.".to_string());
                }
            }
            HeroId::WheelDealer
            | HeroId::Gaffer
            | HeroId::TalentSpotter
            | HeroId::BoardroomFixer => {
                return Err(format!("{} is a passive power", definition.name));
            }
        }
        Ok(())
    }

    pub(crate) fn claim_discover_for(
        &mut self,
        manager_idx: usize,
        choice_index: usize,
    ) -> Result<(), String> {
        let (offer, def_id) = {
            let manager = self
                .managers
                .get(manager_idx)
                .ok_or_else(|| "unknown manager".to_string())?;
            let offer = manager
                .pending_discovers
                .front()
                .ok_or_else(|| "no Discover is pending".to_string())?;
            let def_id = offer
                .choices
                .get(choice_index)
                .cloned()
                .ok_or_else(|| "invalid Discover choice".to_string())?;
            (offer.clone(), def_id)
        };
        let definition =
            card_def(&def_id).ok_or_else(|| format!("unknown card definition: {def_id}"))?;
        if !self.pool.take(&def_id, 1) {
            // The pool copy vanished (should not happen); drop the stale offer.
            return Err("that Discover card is no longer available".to_string());
        }
        let manager = &mut self.managers[manager_idx];
        manager.pending_discovers.pop_front();
        let is_human = manager.is_human;
        let source = offer.source;
        let card_id = {
            // Allocate id from outer lobby after releasing borrow via manual step.
            let next = self.next_instance_id;
            self.next_instance_id = self.next_instance_id.wrapping_add(1);
            next
        };
        let instance = CardInstance::new(card_id, definition);
        let name = instance.display_name();
        self.place_new_card(manager_idx, instance, BuyPlacement::Auto)?;
        self.check_triple_fusion(manager_idx, card_id)?;
        if is_human {
            self.notice = Some(match source {
                DiscoverSource::TripleFusion => {
                    format!("In-Form Discover: signed {name} for free.")
                }
                DiscoverSource::ScoutMaster => {
                    format!("Scout Master: signed {name} for free.")
                }
            });
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Placement / fusion helpers
    // ---------------------------------------------------------------------

    fn fill_starter_dreg(&mut self, manager_idx: usize, slot: usize) -> Result<(), String> {
        let position = self.managers[manager_idx].formation.slots()[slot].position;
        let id = self.alloc_instance_id();
        self.managers[manager_idx]
            .cards
            .insert(id, CardInstance::dreg(id, position));
        self.managers[manager_idx].starters[slot] = id;
        Ok(())
    }

    /// Remove the card in `location`, returning non-dreg copies to the pool,
    /// and fill a vacated starter slot with a fresh Dreg.
    fn clear_slot_filling_dreg(
        &mut self,
        manager_idx: usize,
        location: SlotLocation,
    ) -> Result<Option<u32>, String> {
        match location {
            SlotLocation::Starter(slot) => {
                let card_id = self.managers[manager_idx].starters[slot];
                if let Some(card) = self.managers[manager_idx].cards.remove(&card_id) {
                    if !card.is_dreg() {
                        self.pool
                            .return_copies(&card.def_id, copies_for_card(&card));
                    }
                }
                self.fill_starter_dreg(manager_idx, slot)?;
                Ok(Some(card_id))
            }
            SlotLocation::Bench(slot) => {
                let removed = self.managers[manager_idx].bench[slot].take();
                if let Some(card_id) = removed {
                    if let Some(card) = self.managers[manager_idx].cards.remove(&card_id) {
                        if !card.is_dreg() {
                            self.pool
                                .return_copies(&card.def_id, copies_for_card(&card));
                        }
                    }
                }
                Ok(removed)
            }
        }
    }

    fn place_new_card(
        &mut self,
        manager_idx: usize,
        instance: CardInstance,
        placement: BuyPlacement,
    ) -> Result<(), String> {
        let card_id = instance.id;
        let target = match placement {
            BuyPlacement::Starter(slot) => {
                if slot >= 11 {
                    return Err("invalid starting-XI slot".to_string());
                }
                Some(SlotLocation::Starter(slot))
            }
            BuyPlacement::Bench(slot) => {
                if slot >= 3 {
                    return Err("invalid bench slot".to_string());
                }
                Some(SlotLocation::Bench(slot))
            }
            BuyPlacement::Auto => self.auto_placement_target(manager_idx, &instance),
        };

        self.managers[manager_idx].cards.insert(card_id, instance);
        match target {
            Some(SlotLocation::Starter(slot)) => {
                let old = self.managers[manager_idx].starters[slot];
                if let Some(old_card) = self.managers[manager_idx].cards.remove(&old) {
                    if !old_card.is_dreg() {
                        self.pool
                            .return_copies(&old_card.def_id, copies_for_card(&old_card));
                    }
                }
                self.managers[manager_idx].starters[slot] = card_id;
            }
            Some(SlotLocation::Bench(slot)) => {
                if let Some(old_id) = self.managers[manager_idx].bench[slot] {
                    if let Some(old_card) = self.managers[manager_idx].cards.remove(&old_id) {
                        if !old_card.is_dreg() {
                            self.pool
                                .return_copies(&old_card.def_id, copies_for_card(&old_card));
                        }
                    }
                }
                self.managers[manager_idx].bench[slot] = Some(card_id);
            }
            None => {
                // Fallback: replace first starter dreg.
                let slot = self.managers[manager_idx]
                    .starters
                    .iter()
                    .position(|id| {
                        self.managers[manager_idx]
                            .cards
                            .get(id)
                            .is_some_and(CardInstance::is_dreg)
                    })
                    .unwrap_or(0);
                let old = self.managers[manager_idx].starters[slot];
                if let Some(old_card) = self.managers[manager_idx].cards.remove(&old) {
                    if !old_card.is_dreg() {
                        self.pool
                            .return_copies(&old_card.def_id, copies_for_card(&old_card));
                    }
                }
                self.managers[manager_idx].starters[slot] = card_id;
            }
        }
        Ok(())
    }

    fn auto_placement_target(
        &self,
        manager_idx: usize,
        instance: &CardInstance,
    ) -> Option<SlotLocation> {
        let manager = &self.managers[manager_idx];
        if let Some(bench_slot) = manager.empty_bench_index() {
            return Some(SlotLocation::Bench(bench_slot));
        }
        // Prefer filling a Dreg starter slot with the best positional fit.
        let mut dreg_candidates: Vec<(usize, f32)> = manager
            .starters
            .iter()
            .enumerate()
            .filter(|(_, id)| manager.cards.get(id).is_some_and(CardInstance::is_dreg))
            .map(|(slot, _)| {
                let slot_position = manager.formation.slots()[slot].position;
                (slot, slot_fit(slot_position, instance))
            })
            .collect();
        if !dreg_candidates.is_empty() {
            dreg_candidates.sort_by(|(slot_a, fit_a), (slot_b, fit_b)| {
                fit_b
                    .partial_cmp(fit_a)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| slot_a.cmp(slot_b))
            });
            return Some(SlotLocation::Starter(dreg_candidates[0].0));
        }

        // Everything is drafted: replace the weakest bench or starting-XI card.
        let mut weakest: Option<(SlotLocation, f32)> = None;
        for (slot, entry) in manager.bench.iter().enumerate() {
            if let Some(id) = entry {
                if let Some(card) = manager.cards.get(id) {
                    let quality = card_quality(card);
                    if weakest.as_ref().is_none_or(|(_, best)| quality < *best) {
                        weakest = Some((SlotLocation::Bench(slot), quality));
                    }
                }
            }
        }
        for (slot, id) in manager.starters.iter().enumerate() {
            if let Some(card) = manager.cards.get(id) {
                let quality = card_quality(card);
                if weakest.as_ref().is_none_or(|(_, best)| quality < *best) {
                    weakest = Some((SlotLocation::Starter(slot), quality));
                }
            }
        }
        weakest.map(|(location, _)| location)
    }

    fn check_triple_fusion(&mut self, manager_idx: usize, new_card_id: u32) -> Result<(), String> {
        let (def_id, is_dreg) = {
            let card = self.managers[manager_idx]
                .cards
                .get(&new_card_id)
                .ok_or_else(|| "new card missing".to_string())?;
            (card.def_id.clone(), card.is_dreg())
        };
        if is_dreg {
            return Ok(());
        }
        let normal_ids: Vec<u32> = self.managers[manager_idx]
            .cards
            .values()
            .filter(|card| card.def_id == def_id && !card.in_form)
            .map(|card| card.id)
            .collect();
        if (normal_ids.len() as u32) < IN_FORM_COPY_COUNT {
            return Ok(());
        }
        let fuse_ids: Vec<u32> = normal_ids
            .into_iter()
            .take(IN_FORM_COPY_COUNT as usize)
            .collect();

        // Capture fused bonuses and preferred placement before removing.
        let mut growth_level = 0u8;
        let mut permanent_bonus = [0u8; 15];
        let mut preferred_starter: Option<SlotLocation> = None;
        let mut preferred_any: Option<SlotLocation> = None;
        for id in &fuse_ids {
            let manager = &self.managers[manager_idx];
            if let Some(location) = manager.find_slot(*id) {
                if matches!(location, SlotLocation::Starter(_)) && preferred_starter.is_none() {
                    preferred_starter = Some(location);
                }
                if preferred_any.is_none() {
                    preferred_any = Some(location);
                }
            }
            if let Some(card) = manager.cards.get(id) {
                growth_level = growth_level.max(card.growth_level);
                for (index, bonus) in permanent_bonus.iter_mut().enumerate() {
                    *bonus = (*bonus).max(card.permanent_bonus[index]);
                }
            }
        }
        let preferred = preferred_starter
            .or(preferred_any)
            .unwrap_or(SlotLocation::Bench(0));

        // Remove all three cards from their slots/cards map, backfilling Dregs.
        for id in &fuse_ids {
            if let Some(location) = self.managers[manager_idx].find_slot(*id) {
                match location {
                    SlotLocation::Starter(slot) => {
                        self.managers[manager_idx].cards.remove(id);
                        self.fill_starter_dreg(manager_idx, slot)?;
                    }
                    SlotLocation::Bench(slot) => {
                        self.managers[manager_idx].bench[slot] = None;
                        self.managers[manager_idx].cards.remove(id);
                    }
                }
            } else {
                self.managers[manager_idx].cards.remove(id);
            }
        }

        let definition =
            card_def(&def_id).ok_or_else(|| format!("unknown card definition: {def_id}"))?;
        let fused_id = self.alloc_instance_id();
        let mut fused = CardInstance::new(fused_id, definition);
        fused.in_form = true;
        fused.growth_level = growth_level;
        fused.permanent_bonus = permanent_bonus;
        fused.recompute();
        let fused_name = fused.display_name();
        self.managers[manager_idx].cards.insert(fused_id, fused);

        // Place fused card into the preferred slot.
        match preferred {
            SlotLocation::Starter(slot) => {
                let old = self.managers[manager_idx].starters[slot];
                if let Some(old_card) = self.managers[manager_idx].cards.remove(&old) {
                    if !old_card.is_dreg() {
                        self.pool
                            .return_copies(&old_card.def_id, copies_for_card(&old_card));
                    }
                }
                self.managers[manager_idx].starters[slot] = fused_id;
            }
            SlotLocation::Bench(slot) => {
                self.managers[manager_idx].bench[slot] = Some(fused_id);
            }
        }

        // Grant a Discover at min(6, scout_tier + 1).
        let discover_tier = (self.managers[manager_idx].scout_tier + DISCOVER_TIER_OFFSET).min(6);
        let choice_count = self.managers[manager_idx].discover_choice_count();
        let choices = self
            .pool
            .draw_discover(discover_tier, choice_count, &mut self.rng);
        let discover_id = self.alloc_discover_id();
        let is_human = self.managers[manager_idx].is_human;
        self.managers[manager_idx]
            .pending_discovers
            .push_back(DiscoverOffer {
                id: discover_id,
                source: DiscoverSource::TripleFusion,
                tier: discover_tier,
                choices,
            });
        if is_human {
            self.notice = Some(format!(
                "TRIPLE! {} fused into an In-Form card — choose a Tier {discover_tier} Discover.",
                fused_name.trim_end_matches(" ★")
            ));
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Round advancement / economy
    // ---------------------------------------------------------------------

    pub(crate) fn advance_to_next_round(&mut self) -> Result<(), String> {
        self.round += 1;
        if self.round > MAX_LOBBY_ROUNDS {
            self.finish_via_tiebreak();
            return Ok(());
        }
        // Wonderkids grow after a round kept on pitch/bench.
        for manager in self.managers.iter_mut().filter(|manager| manager.alive) {
            for card in manager.cards.values_mut() {
                if card.tribe() == Some(Tribe::Wonderkids)
                    && card.growth_level < WONDERKID_MAX_GROWTH_ROUNDS
                {
                    card.growth_level =
                        card.growth_level.saturating_add(WONDERKID_GROWTH_PER_ROUND);
                    card.recompute();
                }
            }
        }
        // Income, upgrade cost decay and per-round flags.
        for manager in self.managers.iter_mut().filter(|manager| manager.alive) {
            let income = round_income(self.round);
            manager.coins = (manager.coins + income).min(COIN_CAP);
            manager.upgrade_cost = manager
                .upgrade_cost
                .saturating_sub(UPGRADE_COST_DECAY_PER_ROUND);
            manager.free_refresh_used = false;
            manager.hero_power_used_this_round = false;
            manager.hoarder_armed = false;
        }
        self.roll_shops_for_new_round()?;

        // AI drafts for the new round (or everyone in headless observe mode).
        if self.auto_ai {
            for idx in 0..self.managers.len() {
                if !self.managers[idx].alive {
                    continue;
                }
                if self.managers[idx].is_human && !self.auto_human {
                    continue;
                }
                self.ai_take_turn(idx);
            }
        }
        Ok(())
    }

    fn roll_shops_for_new_round(&mut self) -> Result<(), String> {
        let mut plans: Vec<(usize, bool, u8, usize, Vec<String>)> = Vec::new();
        for (idx, manager) in self.managers.iter().enumerate() {
            if !manager.alive {
                continue;
            }
            if manager.shop_frozen {
                // Frozen offers stay in the manager's shop for this round only.
                plans.push((idx, true, manager.scout_tier, 0, Vec::new()));
            } else {
                plans.push((
                    idx,
                    false,
                    manager.scout_tier,
                    shop_size(manager.scout_tier),
                    Vec::new(),
                ));
            }
        }
        for (idx, frozen, tier, size, _) in plans {
            if frozen {
                self.managers[idx].shop_frozen = false;
                continue;
            }
            let old_offers = std::mem::take(&mut self.managers[idx].shop);
            for def_id in old_offers {
                self.pool.return_copies(&def_id, 1);
            }
            let new_offers = self.pool.draw_shop(tier, size, &mut self.rng);
            self.managers[idx].shop = new_offers;
        }
        Ok(())
    }

    // ---------------------------------------------------------------------
    // Matchday
    // ---------------------------------------------------------------------

    /// Resolve the human's transfer phase, simulate every paired match, apply
    /// damage/eliminations, and advance to the next Transfer phase (or finish).
    pub fn start_matchday(&mut self) -> Result<RoundResult, String> {
        if !self.auto_human {
            let idx = self.ensure_human_transfer(true)?;
            if let Some(manager) = self.managers.get(idx) {
                if !manager.alive {
                    return Err("your run is over".to_string());
                }
            }
        }
        self.run_matchday_internal()
    }

    pub(crate) fn run_matchday_internal(&mut self) -> Result<RoundResult, String> {
        if self.status != LobbyStatus::Transfer {
            return Err("there is no matchday to play".to_string());
        }
        let living: Vec<usize> = self
            .managers
            .iter()
            .enumerate()
            .filter(|(_, manager)| manager.alive)
            .map(|(idx, _)| idx)
            .collect();
        if living.len() <= 1 {
            self.finish_single_survivor(&living);
            return Err("the lobby already has a winner".to_string());
        }

        let human_idx = self.human_index();
        let human_hp_before = human_idx.map(|idx| self.managers[idx].hp).unwrap_or(0);
        let round = self.round;

        let pairings = plan_pairings(&self.managers, &living);

        // Snapshots for names/teams before mutating any HP.
        let mut match_specs = Vec::new();
        for pairing in &pairings {
            let home_mgr = pairing.home;
            let away_mgr = pairing.away;
            let (home_team, home_name, home_tier, home_tribe, home_id) = match home_mgr {
                Participant::Manager(idx) => {
                    let manager = &self.managers[idx];
                    let team = build_match_team(
                        manager.id,
                        &manager.name,
                        manager.formation,
                        &manager.cards,
                        &manager.starters,
                        &manager.bench_card_ids(),
                    )?;
                    (
                        team,
                        manager.name.clone(),
                        manager.scout_tier,
                        manager.dominant_tribe(),
                        Some(manager.id),
                    )
                }
                Participant::Ghost => {
                    let ghost = self
                        .last_ghost
                        .as_ref()
                        .ok_or_else(|| "ghost opponent is unavailable".to_string())?;
                    (
                        ghost.team.clone(),
                        ghost.name.clone(),
                        ghost.scout_tier,
                        ghost.dominant_tribe,
                        None,
                    )
                }
            };
            let (away_team, away_name, away_tier, away_tribe, away_id) = match away_mgr {
                Participant::Manager(idx) => {
                    let manager = &self.managers[idx];
                    let team = build_match_team(
                        manager.id,
                        &manager.name,
                        manager.formation,
                        &manager.cards,
                        &manager.starters,
                        &manager.bench_card_ids(),
                    )?;
                    (
                        team,
                        manager.name.clone(),
                        manager.scout_tier,
                        manager.dominant_tribe(),
                        Some(manager.id),
                    )
                }
                Participant::Ghost => {
                    let ghost = self
                        .last_ghost
                        .as_ref()
                        .ok_or_else(|| "ghost opponent is unavailable".to_string())?;
                    (
                        ghost.team.clone(),
                        ghost.name.clone(),
                        ghost.scout_tier,
                        ghost.dominant_tribe,
                        None,
                    )
                }
            };
            match_specs.push((
                home_mgr, away_mgr, home_id, away_id, home_name, away_name, home_tier, away_tier,
                home_tribe, away_tribe, home_team, away_team,
            ));
        }

        let mut matches = Vec::with_capacity(match_specs.len());
        let mut human_match_index = None;
        let mut damages: Vec<MatchDamage> = Vec::new();

        for (
            home_participant,
            away_participant,
            home_id,
            away_id,
            home_name,
            away_name,
            home_tier,
            away_tier,
            home_tribe,
            away_tribe,
            home_team,
            away_team,
        ) in match_specs
        {
            let seed = self.rng.next_u64();
            let report = simulate_match_sheet(&home_team, &away_team, seed)
                .map_err(|error| error.to_string())?;
            let highlights = highlight_reel(&report, &home_team, &away_team);
            let home_goals = report.home_goals;
            let away_goals = report.away_goals;
            let result_kind = if home_goals > away_goals {
                TeamSideResult::HomeWin
            } else if away_goals > home_goals {
                TeamSideResult::AwayWin
            } else {
                TeamSideResult::Draw
            };
            let goal_diff = home_goals.abs_diff(away_goals);
            let (mut home_damage, mut away_damage) = (0, 0);
            match result_kind {
                TeamSideResult::HomeWin => {
                    let nominal = match_damage_for_round(home_tier, goal_diff, false, round);
                    if matches!(away_participant, Participant::Manager(_)) {
                        away_damage = nominal;
                    }
                    // Ghosts never take damage.
                }
                TeamSideResult::AwayWin => {
                    let nominal = match_damage_for_round(away_tier, goal_diff, false, round);
                    if matches!(home_participant, Participant::Manager(_)) {
                        home_damage = nominal;
                    }
                }
                TeamSideResult::Draw => {
                    let chip = match_damage_for_round(0, 0, true, round);
                    if chip > 0 {
                        if matches!(home_participant, Participant::Manager(_)) {
                            home_damage = chip;
                        }
                        if matches!(away_participant, Participant::Manager(_)) {
                            away_damage = chip;
                        }
                    }
                }
            }

            let human_involved = home_id.is_some_and(|id| Some(id) == self.human_id)
                || away_id.is_some_and(|id| Some(id) == self.human_id);
            if human_involved {
                human_match_index = Some(matches.len());
            }
            matches.push(RoundMatch {
                home_manager_id: home_id,
                away_manager_id: away_id,
                home_name,
                away_name,
                home_tier,
                away_tier,
                home_dominant_tribe: home_tribe,
                away_dominant_tribe: away_tribe,
                home_goals,
                away_goals,
                home_damage,
                away_damage,
                highlights,
            });
            damages.push((
                manager_index_of(&self.managers, home_id),
                manager_index_of(&self.managers, away_id),
                home_damage,
                away_damage,
                result_kind,
            ));
            // Update last-opponent metadata & records for living participants.
            if let Some(idx) = manager_index_of(&self.managers, home_id) {
                let (opp_name, opp_tribe, was_ghost, opp_key) =
                    if let Some(opp_idx) = manager_index_of(&self.managers, away_id) {
                        let opp = &self.managers[opp_idx];
                        (opp.name.clone(), opp.dominant_tribe(), false, Some(opp.id))
                    } else {
                        let ghost = self.last_ghost.as_ref();
                        (
                            ghost
                                .map(|g| g.name.clone())
                                .unwrap_or_else(|| "Ghost".to_string()),
                            ghost.and_then(|g| g.dominant_tribe),
                            true,
                            Some(GHOST_OPPONENT_KEY),
                        )
                    };
                let result = match result_kind {
                    TeamSideResult::HomeWin => "W",
                    TeamSideResult::AwayWin => "L",
                    TeamSideResult::Draw => "D",
                };
                let manager = &mut self.managers[idx];
                manager.last_opponent = Some(LastOpponent {
                    name: opp_name,
                    result: result.to_string(),
                    dominant_tribe: opp_tribe,
                    was_ghost,
                });
                manager.last_opponent_key = opp_key;
            }
            if let Some(idx) = manager_index_of(&self.managers, away_id) {
                let (opp_name, opp_tribe, was_ghost, opp_key) =
                    if let Some(opp_idx) = manager_index_of(&self.managers, home_id) {
                        let opp = &self.managers[opp_idx];
                        (opp.name.clone(), opp.dominant_tribe(), false, Some(opp.id))
                    } else {
                        let ghost = self.last_ghost.as_ref();
                        (
                            ghost
                                .map(|g| g.name.clone())
                                .unwrap_or_else(|| "Ghost".to_string()),
                            ghost.and_then(|g| g.dominant_tribe),
                            true,
                            Some(GHOST_OPPONENT_KEY),
                        )
                    };
                let result = match result_kind {
                    TeamSideResult::HomeWin => "L",
                    TeamSideResult::AwayWin => "W",
                    TeamSideResult::Draw => "D",
                };
                let manager = &mut self.managers[idx];
                manager.last_opponent = Some(LastOpponent {
                    name: opp_name,
                    result: result.to_string(),
                    dominant_tribe: opp_tribe,
                    was_ghost,
                });
                manager.last_opponent_key = opp_key;
            }
        }

        // Apply damage and win/loss/draw records.
        for (home_idx, away_idx, home_damage, away_damage, result_kind) in damages {
            if let Some(idx) = home_idx {
                let manager = &mut self.managers[idx];
                manager.hp -= home_damage;
                match result_kind {
                    TeamSideResult::HomeWin => manager.wins += 1,
                    TeamSideResult::AwayWin => manager.losses += 1,
                    TeamSideResult::Draw => manager.draws += 1,
                }
            }
            if let Some(idx) = away_idx {
                let manager = &mut self.managers[idx];
                manager.hp -= away_damage;
                match result_kind {
                    TeamSideResult::HomeWin => manager.losses += 1,
                    TeamSideResult::AwayWin => manager.wins += 1,
                    TeamSideResult::Draw => manager.draws += 1,
                }
            }
        }

        self.rounds_played += 1;

        // Eliminate managers at <= 0 HP. Worst HP is placed first (8th, 7th…).
        let mut eliminated_indices: Vec<usize> = self
            .managers
            .iter()
            .enumerate()
            .filter(|(_, manager)| manager.alive && manager.hp <= 0)
            .map(|(idx, _)| idx)
            .collect();
        eliminated_indices.sort_by_key(|idx| (self.managers[*idx].hp, self.managers[*idx].id));
        let alive_before = self.managers.iter().filter(|manager| manager.alive).count() as u32;
        let mut next_placement = alive_before;
        let mut eliminated_entries = Vec::new();
        for idx in eliminated_indices {
            let manager_id = self.managers[idx].id;
            let is_human = self.managers[idx].is_human;
            let name = self.managers[idx].name.clone();
            let placement = next_placement;
            next_placement = next_placement.saturating_sub(1);
            self.eliminate_manager(idx, placement)?;
            eliminated_entries.push(EliminatedEntry {
                manager_id,
                name,
                is_human,
                placement,
            });
        }

        let living_after: Vec<usize> = self
            .managers
            .iter()
            .enumerate()
            .filter(|(_, manager)| manager.alive)
            .map(|(idx, _)| idx)
            .collect();

        let human_dead_on_hp = human_idx
            .map(|idx| !self.managers[idx].alive)
            .unwrap_or(false);
        let mut run_finished = false;

        if living_after.len() <= 1 {
            self.finish_single_survivor(&living_after);
            run_finished = true;
        } else if (self.round >= MAX_LOBBY_ROUNDS) || (human_dead_on_hp && !self.observe_all) {
            self.finish_by_remaining_hp();
            run_finished = true;
        } else {
            self.advance_to_next_round()?;
        }

        let human_eliminated = human_idx
            .map(|idx| !self.managers[idx].alive)
            .unwrap_or(true);
        let human_hp_after = human_idx.map(|idx| self.managers[idx].hp).unwrap_or(0);
        let human_placement = human_idx.and_then(|idx| self.managers[idx].placement);
        let result = RoundResult {
            round,
            human_hp_before,
            human_hp_after,
            human_placement,
            human_eliminated,
            run_finished: run_finished || self.status == LobbyStatus::Finished,
            human_match_index,
            matches,
            eliminated: eliminated_entries,
        };
        self.last_round_result = Some(result.clone());
        Ok(result)
    }

    /// Snapshot the eliminated manager as the ghost (if they had a valid team),
    /// then return every drafted card and unbought shop offer to the pool.
    pub(crate) fn eliminate_manager(
        &mut self,
        manager_idx: usize,
        placement: u32,
    ) -> Result<(), String> {
        let manager = &self.managers[manager_idx];
        if let Ok(team) = build_match_team(
            manager.id,
            &manager.name,
            manager.formation,
            &manager.cards,
            &manager.starters,
            &manager.bench_card_ids(),
        ) {
            let counts = manager.starter_tribe_counts();
            self.last_ghost = Some(Ghost {
                name: format!("{}'s Ghost", manager.name),
                hero: manager.hero,
                scout_tier: manager.scout_tier,
                dominant_tribe: dominant_tribe(&counts),
                team,
            });
        }
        // Return all drafted cards (golden = 3 copies).
        let mut return_list: Vec<(String, u32)> = Vec::new();
        for card in manager.cards.values() {
            if !card.is_dreg() {
                return_list.push((card.def_id.clone(), copies_for_card(card)));
            }
        }
        for def_id in &manager.shop {
            return_list.push((def_id.clone(), 1));
        }
        for (def_id, copies) in return_list {
            self.pool.return_copies(&def_id, copies);
        }
        let manager = &mut self.managers[manager_idx];
        manager.alive = false;
        manager.placement = Some(placement);
        manager.cards.clear();
        manager.bench = vec![None; 3];
        manager.starters.clear();
        manager.shop.clear();
        manager.shop_frozen = false;
        manager.pending_discovers.clear();
        manager.hoarder_armed = false;
        Ok(())
    }

    fn finish_single_survivor(&mut self, living: &[usize]) {
        for idx in living {
            let manager = &mut self.managers[*idx];
            manager.placement = Some(1);
        }
        self.winner_id = living.first().map(|idx| self.managers[*idx].id);
        self.status = LobbyStatus::Finished;
    }

    /// Resolve remaining placements by current HP: the healthiest survivor
    /// takes 1st, everyone else is eliminated in HP order and their cards
    /// return to the shared pool. Used when the human is knocked out in normal
    /// play or when the round ceiling is reached.
    fn finish_by_remaining_hp(&mut self) {
        let mut living: Vec<usize> = self
            .managers
            .iter()
            .enumerate()
            .filter(|(_, manager)| manager.alive)
            .map(|(idx, _)| idx)
            .collect();
        living.sort_by(|idx_a, idx_b| {
            self.managers[*idx_b]
                .hp
                .cmp(&self.managers[*idx_a].hp)
                .then_with(|| self.managers[*idx_a].id.cmp(&self.managers[*idx_b].id))
        });
        if let Some(winner_idx) = living.first().copied() {
            self.winner_id = Some(self.managers[winner_idx].id);
            self.managers[winner_idx].placement = Some(1);
            let rest: Vec<(usize, u32)> = living
                .iter()
                .enumerate()
                .skip(1)
                .map(|(offset, idx)| (*idx, offset as u32 + 1))
                .collect();
            for (idx, placement) in rest {
                let _ = self.eliminate_manager(idx, placement);
            }
        }
        self.status = LobbyStatus::Finished;
    }

    fn finish_via_tiebreak(&mut self) {
        self.finish_by_remaining_hp();
    }

    // ---------------------------------------------------------------------
    // AI drafting heuristics
    // ---------------------------------------------------------------------

    fn ai_take_turn(&mut self, manager_idx: usize) {
        if manager_idx >= self.managers.len() || !self.managers[manager_idx].alive {
            return;
        }
        // 1. Consider a Scout Tier upgrade when we can still buy this turn.
        let upgrade_cost = self.managers[manager_idx].effective_upgrade_cost();
        let tier = self.managers[manager_idx].scout_tier;
        let coins = self.managers[manager_idx].coins;
        let round = self.round;
        let hp = self.managers[manager_idx].hp;
        let should_upgrade = tier < 6
            && coins >= upgrade_cost
            && (coins >= upgrade_cost + BUY_COST
                || (round >= 5 && coins >= upgrade_cost)
                || hp <= 15);
        if should_upgrade {
            let _ = self.upgrade_scout_tier_for(manager_idx);
        }

        // 2. Buy loop with at most one paid refresh (two with free refresh).
        let mut refresh_attempts = 0usize;
        loop {
            let coins = self.managers[manager_idx].coins;
            if coins < BUY_COST || self.managers[manager_idx].shop.is_empty() {
                // Consider a refresh when we have enough for refresh + buy.
                let refresh_cost = self.managers[manager_idx].refresh_cost();
                let can_refresh = refresh_cost <= coins
                    && coins >= refresh_cost + BUY_COST
                    && refresh_attempts < 1;
                if can_refresh {
                    let has_good_offer = self.ai_shop_has_good_offer(manager_idx);
                    if !has_good_offer {
                        refresh_attempts += 1;
                        if self.refresh_shop_for(manager_idx).is_ok() {
                            continue;
                        }
                    }
                }
                break;
            }
            let Some((offer_index, worthwhile)) = self.ai_best_offer(manager_idx) else {
                break;
            };
            if !worthwhile {
                let refresh_cost = self.managers[manager_idx].refresh_cost();
                let can_refresh = coins >= refresh_cost + BUY_COST && refresh_attempts < 1;
                if can_refresh {
                    refresh_attempts += 1;
                    if self.refresh_shop_for(manager_idx).is_ok() {
                        continue;
                    }
                }
                break;
            }
            if self
                .buy_card_for(manager_idx, offer_index, BuyPlacement::Auto)
                .is_err()
            {
                break;
            }
            self.ai_drain_discovers(manager_idx);
        }

        // 3. Hero power usage.
        self.ai_use_hero_power(manager_idx);
        self.ai_drain_discovers(manager_idx);

        // 4. Freeze an unaffordable shop if it has a triple or strong tribe offer.
        if self.managers[manager_idx].coins < BUY_COST
            && !self.managers[manager_idx].shop.is_empty()
            && self.ai_shop_has_freeze_worthy_offer(manager_idx)
        {
            self.managers[manager_idx].shop_frozen = true;
        }
        self.ai_drain_discovers(manager_idx);
    }

    fn ai_shop_has_good_offer(&self, manager_idx: usize) -> bool {
        self.ai_best_offer(manager_idx)
            .is_some_and(|(_, worthwhile)| worthwhile)
    }

    fn ai_shop_has_freeze_worthy_offer(&self, manager_idx: usize) -> bool {
        let manager = &self.managers[manager_idx];
        manager.shop.iter().any(|def_id| {
            let Some(definition) = card_def(def_id) else {
                return false;
            };
            let copies = manager
                .cards
                .values()
                .filter(|card| card.def_id == *def_id && !card.in_form)
                .count();
            copies >= 2
                || definition
                    .tribe
                    .is_some_and(|tribe| manager.preferred_tribes.contains(&tribe))
        })
    }

    fn ai_best_offer(&self, manager_idx: usize) -> Option<(usize, bool)> {
        let manager = &self.managers[manager_idx];
        if manager.shop.is_empty() {
            return None;
        }
        let counts = manager.starter_tribe_counts();
        let has_dreg = manager.has_dreg_starter();
        let empty_bench = manager.empty_bench_index().is_some();
        let weakest_quality = self.ai_weakest_quality(manager_idx);

        let mut best: Option<(usize, f32, bool)> = None;
        for (index, def_id) in manager.shop.iter().enumerate() {
            let Some(definition) = card_def(def_id) else {
                continue;
            };
            let card = CardInstance::new(0, definition);
            let quality = card_quality(&card);
            let copies = manager
                .cards
                .values()
                .filter(|owned| owned.def_id == *def_id && !owned.in_form)
                .count();
            let mut score = quality;
            let mut worthwhile = false;
            if has_dreg {
                score += 18.0;
                worthwhile = true;
            }
            if empty_bench && manager.cards.len() < 11 + 3 {
                score += 8.0;
                worthwhile = true;
            }
            if copies == 2 {
                score += 120.0;
                worthwhile = true;
            } else if copies == 1 {
                score += 14.0;
            }
            if let Some(tribe) = definition.tribe {
                if manager.preferred_tribes.contains(&tribe) {
                    score += 16.0;
                    worthwhile = true;
                }
                let on_pitch = counts.get(&tribe).copied().unwrap_or(0);
                if on_pitch >= 2 {
                    score += 7.0;
                    worthwhile = true;
                } else if on_pitch == 1 {
                    score += 3.0;
                }
            }
            if weakest_quality.is_some_and(|weak| quality > weak + 0.5) {
                score += 6.0;
                worthwhile = true;
            }
            if manager.coins >= BUY_COST + 3 {
                worthwhile = true;
            }
            // Prefer higher tiers and better positional fit to open slots.
            if manager.starters.iter().enumerate().any(|(slot, id)| {
                manager.cards.get(id).is_some_and(CardInstance::is_dreg)
                    && slot_fit(manager.formation.slots()[slot].position, &card) >= 0.9
            }) {
                score += 6.0;
            }
            match best {
                Some((_, best_score, _)) if best_score >= score => {}
                _ => best = Some((index, score, worthwhile)),
            }
        }
        best.map(|(index, _, worthwhile)| (index, worthwhile))
    }

    fn ai_weakest_quality(&self, manager_idx: usize) -> Option<f32> {
        let manager = &self.managers[manager_idx];
        manager
            .starters
            .iter()
            .chain(manager.bench.iter().flatten())
            .filter_map(|id| manager.cards.get(id))
            .map(card_quality)
            .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
    }

    fn ai_use_hero_power(&mut self, manager_idx: usize) {
        let (hero, used, coins) = {
            let manager = &self.managers[manager_idx];
            (
                manager.hero,
                manager.hero_power_used_this_round,
                manager.coins,
            )
        };
        if used {
            return;
        }
        let definition = hero_def(hero);
        if definition.kind == HeroPowerKind::Passive || coins < definition.cost {
            return;
        }
        match hero {
            HeroId::YouthGuru => {
                let has_target = self.managers[manager_idx]
                    .cards
                    .values()
                    .any(is_youth_eligible);
                if has_target && coins >= definition.cost {
                    let _ = self.trigger_hero_power_for(manager_idx, None);
                }
            }
            HeroId::ScoutMaster => {
                if coins >= definition.cost {
                    let _ = self.trigger_hero_power_for(manager_idx, None);
                }
            }
            HeroId::Tactician => {
                let has_target = self.managers[manager_idx]
                    .cards
                    .values()
                    .any(|card| !card.is_dreg() && !card.in_form);
                if has_target && coins >= definition.cost {
                    let _ = self.trigger_hero_power_for(manager_idx, None);
                }
            }
            HeroId::Hoarder => {
                // Arm Hoarder then immediately sell the weakest bench player.
                let bench_target = self.managers[manager_idx]
                    .bench
                    .iter()
                    .flatten()
                    .filter_map(|id| {
                        self.managers[manager_idx]
                            .cards
                            .get(id)
                            .filter(|card| !card.is_dreg())
                            .map(|card| (*id, card.overall()))
                    })
                    .min_by_key(|(id, overall)| (*overall, *id))
                    .map(|(id, _)| id);
                if coins < COIN_CAP {
                    if let Some(target_id) = bench_target {
                        if self.trigger_hero_power_for(manager_idx, None).is_ok() {
                            let _ = self.sell_card_for(manager_idx, target_id);
                        }
                    }
                }
            }
            HeroId::WheelDealer
            | HeroId::Gaffer
            | HeroId::TalentSpotter
            | HeroId::BoardroomFixer => {}
        }
    }

    fn ai_drain_discovers(&mut self, manager_idx: usize) {
        let mut guard = 0;
        while !self.managers[manager_idx].pending_discovers.is_empty() && guard < 16 {
            guard += 1;
            let Some(offer) = self.managers[manager_idx].pending_discovers.front() else {
                break;
            };
            let choices = offer.choices.clone();
            if choices.is_empty() {
                self.managers[manager_idx].pending_discovers.pop_front();
                continue;
            }
            let best_index = self.ai_pick_discover_choice(manager_idx, &choices);
            if self.claim_discover_for(manager_idx, best_index).is_err() {
                break;
            }
        }
    }

    fn ai_pick_discover_choice(&self, manager_idx: usize, choices: &[String]) -> usize {
        let manager = &self.managers[manager_idx];
        let counts = manager.starter_tribe_counts();
        let mut best_index = 0usize;
        let mut best_score = f32::MIN;
        for (index, def_id) in choices.iter().enumerate() {
            let Some(definition) = card_def(def_id) else {
                continue;
            };
            let card = CardInstance::new(0, definition);
            let mut score = card_quality(&card);
            let copies = manager
                .cards
                .values()
                .filter(|owned| owned.def_id == *def_id && !owned.in_form)
                .count();
            if copies == 2 {
                score += 100.0;
            } else if copies == 1 {
                score += 12.0;
            }
            if let Some(tribe) = definition.tribe {
                if manager.preferred_tribes.contains(&tribe) {
                    score += 18.0;
                }
                let on_pitch = counts.get(&tribe).copied().unwrap_or(0);
                score += on_pitch as f32 * 3.0;
            }
            // Fill the weakest positional hole.
            let best_fit = manager
                .starters
                .iter()
                .enumerate()
                .filter(|(_, id)| manager.cards.get(id).is_some_and(CardInstance::is_dreg))
                .map(|(slot, _)| slot_fit(manager.formation.slots()[slot].position, &card))
                .fold(0.0f32, f32::max);
            score += best_fit * 10.0;
            if score > best_score {
                best_score = score;
                best_index = index;
            }
        }
        best_index
    }
}

// -------------------------------------------------------------------------
// Pure helpers
// -------------------------------------------------------------------------

fn tribe_index(tribe: Tribe) -> usize {
    Tribe::ALL
        .iter()
        .position(|candidate| *candidate == tribe)
        .unwrap_or(0)
}

fn shop_size(scout_tier: u8) -> usize {
    TIER_SHOP_SIZES[usize::from(scout_tier.clamp(1, 6) - 1)]
}

fn copies_for_card(card: &CardInstance) -> u32 {
    if card.is_dreg() {
        0
    } else if card.in_form {
        IN_FORM_COPY_COUNT
    } else {
        1
    }
}

pub(crate) fn slot_fit(slot_position: Position, card: &CardInstance) -> f32 {
    // `positional_fit` only depends on the slot's position, so borrow the
    // geometry helper through a temporary synthetic slot lookup.
    let fits = |candidate: Position| -> f32 {
        crate::match_engine::FormationSlot {
            position: slot_position,
            line: crate::match_engine::FormationLine::Midfield,
            lane: 1,
        }
        .positional_fit(candidate)
    };
    let natural = fits(card.position);
    card.secondary_positions()
        .iter()
        .map(|position| fits(*position))
        .fold(natural, f32::max)
}

pub(crate) fn card_quality(card: &CardInstance) -> f32 {
    f32::from(card.overall()) + if card.in_form { 4.0 } else { 0.0 }
}

fn is_youth_eligible(card: &CardInstance) -> bool {
    !card.is_dreg() && (card.tribe() == Some(Tribe::Wonderkids) || card.age() <= 21)
}

fn manager_index_of(managers: &[Manager], id: Option<u32>) -> Option<usize> {
    let id = id?;
    managers.iter().position(|manager| manager.id == id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TeamSideResult {
    HomeWin,
    AwayWin,
    Draw,
}

type MatchDamage = (Option<usize>, Option<usize>, i32, i32, TeamSideResult);

#[derive(Debug, Clone, Copy)]
enum Participant {
    Manager(usize),
    Ghost,
}

#[derive(Debug, Clone, Copy)]
struct Pairing {
    home: Participant,
    away: Participant,
}

/// Pair all living managers, avoiding immediate repeats while at least three
/// managers remain. When the count is odd, one manager faces the ghost of the
/// last eliminated manager.
fn plan_pairings(managers: &[Manager], living: &[usize]) -> Vec<Pairing> {
    let mut pairings = Vec::new();
    if living.len() < 2 {
        return pairings;
    }
    let ghost_available = managers.iter().any(|manager| !manager.alive)
        && managers.iter().any(|manager| manager.alive);
    let avoid_repeats = living.len() >= 3;

    if living.len() == 2 {
        let home = Participant::Manager(living[0]);
        let away = Participant::Manager(living[1]);
        pairings.push(Pairing { home, away });
        return pairings;
    }

    if living.len().is_multiple_of(2) {
        let pairs = best_matching(managers, living, avoid_repeats);
        for (a, b) in pairs {
            let (home, away) = order_pair(a, b, managers);
            pairings.push(Pairing {
                home: Participant::Manager(home),
                away: Participant::Manager(away),
            });
        }
        return pairings;
    }

    // Odd count: choose the bye (ghost match) plus the best matching of the rest.
    let mut best_total_cost = usize::MAX;
    let mut best_choice: Option<(usize, Vec<(usize, usize)>)> = None;
    for (position, bye) in living.iter().enumerate() {
        let rest: Vec<usize> = living
            .iter()
            .enumerate()
            .filter(|(idx, _)| *idx != position)
            .map(|(_, idx)| *idx)
            .collect();
        let pairs = best_matching(managers, &rest, avoid_repeats);
        let mut cost = rematch_cost(managers, *bye, GHOST_OPPONENT_KEY, avoid_repeats);
        for (a, b) in &pairs {
            cost += rematch_cost(managers, *a, *b as u32, avoid_repeats);
        }
        if cost < best_total_cost {
            best_total_cost = cost;
            best_choice = Some((*bye, pairs));
        }
    }
    if let Some((bye, pairs)) = best_choice {
        if ghost_available {
            // Manager personally hosts the ghost.
            pairings.push(Pairing {
                home: Participant::Manager(bye),
                away: Participant::Ghost,
            });
            for (a, b) in pairs {
                let (home, away) = order_pair(a, b, managers);
                pairings.push(Pairing {
                    home: Participant::Manager(home),
                    away: Participant::Manager(away),
                });
            }
        }
    }
    pairings
}

fn order_pair(a: usize, b: usize, managers: &[Manager]) -> (usize, usize) {
    if managers[a].id <= managers[b].id {
        (a, b)
    } else {
        (b, a)
    }
}

fn rematch_cost(managers: &[Manager], a: usize, b_key: u32, avoid_repeats: bool) -> usize {
    if !avoid_repeats {
        return 0;
    }
    if b_key == GHOST_OPPONENT_KEY {
        return usize::from(managers[a].last_opponent_key == Some(GHOST_OPPONENT_KEY));
    }
    let b = b_key as usize;
    let repeat_a = managers[a].last_opponent_key == Some(managers[b].id);
    let repeat_b = managers[b].last_opponent_key == Some(managers[a].id);
    usize::from(repeat_a || repeat_b)
}

fn best_matching(managers: &[Manager], pool: &[usize], avoid_repeats: bool) -> Vec<(usize, usize)> {
    if pool.len() < 2 {
        return Vec::new();
    }
    let mut best_pairs: Vec<(usize, usize)> = Vec::new();
    let mut best_cost = usize::MAX;
    let mut current: Vec<(usize, usize)> = Vec::new();
    matching_search(
        managers,
        pool,
        avoid_repeats,
        &mut current,
        0,
        &mut best_cost,
        &mut best_pairs,
    );
    best_pairs
}

fn matching_search(
    managers: &[Manager],
    pool: &[usize],
    avoid_repeats: bool,
    current: &mut Vec<(usize, usize)>,
    cost: usize,
    best_cost: &mut usize,
    best_pairs: &mut Vec<(usize, usize)>,
) {
    if cost >= *best_cost {
        return;
    }
    let Some(&first) = pool.first() else {
        *best_cost = cost;
        *best_pairs = current.clone();
        return;
    };
    let rest: Vec<usize> = pool[1..].to_vec();
    for (index, &opponent) in rest.iter().enumerate() {
        let mut next_rest = rest.clone();
        next_rest.remove(index);
        let pair_cost = rematch_cost(managers, first, opponent as u32, avoid_repeats);
        current.push((first, opponent));
        matching_search(
            managers,
            &next_rest,
            avoid_repeats,
            current,
            cost + pair_cost,
            best_cost,
            best_pairs,
        );
        current.pop();
    }
}

/// Run a complete headless 8-manager lobby with AI driving every seat.
/// Returns the finished lobby with a single winner (placement 1).
pub fn simulate_full_ai_lobby(seed: u64) -> Lobby {
    let mut lobby = Lobby::new(seed);
    lobby.auto_human = true;
    lobby.observe_all = true;
    lobby
        .select_manager(0)
        .expect("lobby should start with a valid hero choice");
    let mut guard = 0u32;
    while lobby.status == LobbyStatus::Transfer && guard <= MAX_LOBBY_ROUNDS + 4 {
        guard += 1;
        if lobby.run_matchday_internal().is_err() {
            break;
        }
    }
    lobby
}

// Small helper used by `match_sim` imports indirectly.
#[allow(dead_code)]
fn _position_enum_is_used(_: Position, _: AttrId) {}
