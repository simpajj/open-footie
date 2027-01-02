//! Shared finite transfer pool for a Draft Royale lobby.
//!
//! Every active card starts with the classic copy limit for its tier. Copies
//! are held by exactly one of: the pool, a manager's roster (an In-Form card
//! represents three copies), or a shop offer. Selling, refreshing, replacing
//! and elimination all return copies to this pool so conservation is testable.

use std::collections::BTreeMap;

use crate::attributes::Position;
use crate::rng::SplitMix64;

use super::cards::{card_def, card_in_active_pool, CARD_POOL};
use super::config::{Tribe, SHOP_TIER_WEIGHTS, TIER_COPY_LIMITS};

#[derive(Debug, Clone)]
pub struct SharedPool {
    remaining: BTreeMap<String, u32>,
    initial: BTreeMap<String, u32>,
    active_tribes: Vec<Tribe>,
}

impl SharedPool {
    pub fn new(active_tribes: &[Tribe]) -> Self {
        let mut remaining = BTreeMap::new();
        for definition in CARD_POOL.iter() {
            if card_in_active_pool(definition, active_tribes) {
                let copies = TIER_COPY_LIMITS[usize::from(definition.tier - 1)];
                remaining.insert(definition.id.to_string(), copies);
            }
        }
        let initial = remaining.clone();
        Self {
            remaining,
            initial,
            active_tribes: active_tribes.to_vec(),
        }
    }

    pub fn active_tribes(&self) -> &[Tribe] {
        &self.active_tribes
    }

    pub fn initial_copies(&self, def_id: &str) -> u32 {
        self.initial.get(def_id).copied().unwrap_or(0)
    }

    pub fn remaining(&self, def_id: &str) -> u32 {
        self.remaining.get(def_id).copied().unwrap_or(0)
    }

    pub fn total_remaining(&self) -> u32 {
        self.remaining.values().sum()
    }

    pub fn total_initial(&self) -> u32 {
        self.initial.values().sum()
    }

    /// Remove copies from the pool. Returns `false` when not enough remain.
    pub fn take(&mut self, def_id: &str, count: u32) -> bool {
        let available = self.remaining(def_id);
        if available < count {
            return false;
        }
        let entry = self.remaining.entry(def_id.to_string()).or_insert(0);
        *entry -= count;
        true
    }

    /// Return copies to the pool. Copies of cards that are not part of this
    /// lobby's active pool are ignored.
    pub fn return_copies(&mut self, def_id: &str, count: u32) {
        if count == 0 {
            return;
        }
        let Some(definition) = card_def(def_id) else {
            return;
        };
        if !card_in_active_pool(definition, &self.active_tribes) {
            return;
        }
        let entry = self.remaining.entry(def_id.to_string()).or_insert(0);
        *entry = entry.saturating_add(count);
    }

    fn weighted_pick(candidates: &[(String, u32)], rng: &mut SplitMix64) -> Option<String> {
        let total: u32 = candidates.iter().map(|(_, weight)| *weight).sum();
        if total == 0 {
            return None;
        }
        let mut roll = rng.range_inclusive(0, total - 1);
        for (id, weight) in candidates {
            if roll < *weight {
                return Some(id.clone());
            }
            roll -= *weight;
        }
        candidates.last().map(|(id, _)| id.clone())
    }

    /// Roll a shop: `count` offers drawn from tiers up to `scout_tier`,
    /// weighted by `SHOP_TIER_WEIGHTS`. Each offer removes one copy.
    pub(crate) fn draw_shop(
        &mut self,
        scout_tier: u8,
        count: usize,
        rng: &mut SplitMix64,
    ) -> Vec<String> {
        let tier = scout_tier.clamp(1, 6);
        let weights = SHOP_TIER_WEIGHTS[usize::from(tier - 1)];
        let mut offers = Vec::with_capacity(count);
        for _ in 0..count {
            let mut candidates: Vec<(String, u32)> = Vec::new();
            for definition in CARD_POOL.iter() {
                if !card_in_active_pool(definition, &self.active_tribes) {
                    continue;
                }
                if definition.tier > tier {
                    continue;
                }
                let remaining = self.remaining(definition.id);
                if remaining == 0 {
                    continue;
                }
                let tier_weight = weights[usize::from(definition.tier - 1)];
                if tier_weight == 0 {
                    continue;
                }
                candidates.push((definition.id.to_string(), remaining * tier_weight));
            }
            let Some(def_id) = Self::weighted_pick(&candidates, rng) else {
                break;
            };
            if !self.take(&def_id, 1) {
                break;
            }
            offers.push(def_id);
        }
        offers
    }

    /// Roll a Discover from `min(6, requested_tier)` (exact tier preferred,
    /// falling back to lower tiers when a tier is exhausted). Distinct cards,
    /// weighted by remaining copies. Does not reserve copies; claiming one
    /// calls [`SharedPool::take`].
    pub(crate) fn draw_discover(
        &mut self,
        requested_tier: u8,
        count: usize,
        rng: &mut SplitMix64,
    ) -> Vec<String> {
        let tier = requested_tier.clamp(1, 6);
        let mut chosen: Vec<String> = Vec::new();
        for _ in 0..count {
            let mut candidates: Vec<(String, u32)> = Vec::new();
            // Prefer the requested tier, then descend through lower tiers.
            for candidate_tier in (1..=tier).rev() {
                candidates.clear();
                for definition in CARD_POOL.iter() {
                    if !card_in_active_pool(definition, &self.active_tribes) {
                        continue;
                    }
                    if definition.tier != candidate_tier {
                        continue;
                    }
                    if chosen.iter().any(|id| id == definition.id) {
                        continue;
                    }
                    let remaining = self.remaining(definition.id);
                    if remaining == 0 {
                        continue;
                    }
                    candidates.push((definition.id.to_string(), remaining));
                }
                if !candidates.is_empty() {
                    break;
                }
            }
            let Some(def_id) = Self::weighted_pick(&candidates, rng) else {
                break;
            };
            chosen.push(def_id);
        }
        chosen
    }

    /// Draw and take a random card of exactly `tier` matching `position` for
    /// Tactician; falls back to any same-tier card when that position is
    /// exhausted.
    pub(crate) fn take_random_of_tier_and_position(
        &mut self,
        tier: u8,
        position: Position,
        rng: &mut SplitMix64,
    ) -> Option<String> {
        let requested = tier.clamp(1, 6);
        let mut candidates: Vec<(String, u32)> = Vec::new();
        for definition in CARD_POOL.iter() {
            if !card_in_active_pool(definition, &self.active_tribes) {
                continue;
            }
            if definition.tier != requested || definition.position != position {
                continue;
            }
            let remaining = self.remaining(definition.id);
            if remaining == 0 {
                continue;
            }
            candidates.push((definition.id.to_string(), remaining));
        }
        if let Some(def_id) = Self::weighted_pick(&candidates, rng) {
            if self.take(&def_id, 1) {
                return Some(def_id);
            }
        }
        self.take_random_of_tier(tier, rng)
    }

    /// Draw and immediately take a random card of exactly `tier` for the
    /// Tactician hero power. Falls back to the nearest lower tier only when
    /// the exact tier is empty. Returns `None` if nothing is available.
    pub(crate) fn take_random_of_tier(&mut self, tier: u8, rng: &mut SplitMix64) -> Option<String> {
        let requested = tier.clamp(1, 6);
        let mut chosen_tier = requested;
        loop {
            let mut candidates: Vec<(String, u32)> = Vec::new();
            for definition in CARD_POOL.iter() {
                if !card_in_active_pool(definition, &self.active_tribes) {
                    continue;
                }
                if definition.tier != chosen_tier {
                    continue;
                }
                let remaining = self.remaining(definition.id);
                if remaining == 0 {
                    continue;
                }
                candidates.push((definition.id.to_string(), remaining));
            }
            if let Some(def_id) = Self::weighted_pick(&candidates, rng) {
                if self.take(&def_id, 1) {
                    return Some(def_id);
                }
            }
            if chosen_tier <= 1 {
                return None;
            }
            chosen_tier -= 1;
        }
    }
}
