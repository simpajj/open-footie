//! Manager hero powers (pick 1 of 3 at lobby start).
//!
//! Active powers cost coins and are usable once per round; passive powers are
//! always on. Every effect is implemented in `lobby.rs`.

use serde::{Deserialize, Serialize};

use super::config::HeroId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeroPowerKind {
    Active,
    Passive,
}

#[derive(Debug, Clone, Copy)]
pub struct HeroDef {
    pub id: HeroId,
    pub name: &'static str,
    pub epithet: &'static str,
    pub kind: HeroPowerKind,
    /// Coin cost for active powers; 0 for passives.
    pub cost: u32,
    pub description: &'static str,
}

pub const HERO_DEFS: [HeroDef; 8] = [
    HeroDef {
        id: HeroId::YouthGuru,
        name: "Youth Guru",
        epithet: "Academy whisperer",
        kind: HeroPowerKind::Active,
        cost: 1,
        description: "1 Coin: give one of your U21/Wonderkid players +2 to a random key attribute.",
    },
    HeroDef {
        id: HeroId::WheelDealer,
        name: "Wheel-Dealer",
        epithet: "Market hustler",
        kind: HeroPowerKind::Passive,
        cost: 0,
        description: "Passive: your first Refresh each round is free.",
    },
    HeroDef {
        id: HeroId::ScoutMaster,
        name: "Scout Master",
        epithet: "Eyes everywhere",
        kind: HeroPowerKind::Active,
        cost: 3,
        description: "3 Coins: Discover a player from your current Scout Tier.",
    },
    HeroDef {
        id: HeroId::Gaffer,
        name: "Gaffer",
        epithet: "Old-school leader",
        kind: HeroPowerKind::Passive,
        cost: 0,
        description: "Passive: start with +5 max Health.",
    },
    HeroDef {
        id: HeroId::Tactician,
        name: "Tactician",
        epithet: "Tinkerer",
        kind: HeroPowerKind::Active,
        cost: 1,
        description:
            "1 Coin: swap one of your players for a random same-Tier player with +1 to all attributes.",
    },
    HeroDef {
        id: HeroId::Hoarder,
        name: "Hoarder",
        epithet: "Deal maker",
        kind: HeroPowerKind::Active,
        cost: 0,
        description: "0 Coins: your next player sale this round earns 2 Coins instead of 1.",
    },
    HeroDef {
        id: HeroId::TalentSpotter,
        name: "Talent Spotter",
        epithet: "Diamond hunter",
        kind: HeroPowerKind::Passive,
        cost: 0,
        description: "Passive: every Discover offers 4 choices instead of 3.",
    },
    HeroDef {
        id: HeroId::BoardroomFixer,
        name: "Boardroom Fixer",
        epithet: "Scouting negotiator",
        kind: HeroPowerKind::Passive,
        cost: 0,
        description: "Passive: Scout Tier upgrades cost 1 Coin less (minimum 0).",
    },
];

pub fn hero_def(id: HeroId) -> &'static HeroDef {
    HERO_DEFS
        .iter()
        .find(|definition| definition.id == id)
        .expect("every hero id has a definition")
}

/// Pick `count` distinct heroes deterministically from the supplied RNG.
pub(crate) fn roll_hero_choices(count: usize, rng: &mut crate::rng::SplitMix64) -> Vec<HeroId> {
    let mut pool = HeroId::ALL.to_vec();
    let mut choices = Vec::with_capacity(count);
    while choices.len() < count && !pool.is_empty() {
        let index = rng.range_usize(0, pool.len() - 1);
        choices.push(pool.remove(index));
    }
    choices
}
