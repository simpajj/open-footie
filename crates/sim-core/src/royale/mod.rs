//! Draft Royale: a standalone Battlegrounds-style 11v11 football auto-battler.
//!
//! The mode reuses the existing zone-and-tick match engine for deterministic
//! results while owning its own lobby, economy, shared card pool, tribes,
//! In-Form triples, hero powers, AI drafters and highlight reel compression.
//! Career Mode code and match-engine probability math are untouched.

pub mod cards;
pub mod config;
pub mod hero;
pub mod lobby;
pub mod match_sim;
pub mod pool;
pub mod soak;

#[cfg(test)]
mod tests;

pub use cards::{
    card_def, compute_attributes, CardDef, CardInstance, Nationality, PassiveKind, CARD_POOL,
    DREG_ID,
};
pub use config::{
    match_damage, round_income, tribe_rule, tribe_synergy_level, AttrId, HeroId, Tribe, TribeRule,
    TribeThresholdRule, GAME_TITLE, TRIBE_RULES, TRIBE_THRESHOLDS,
};
pub use hero::{hero_def, HeroDef, HeroPowerKind, HERO_DEFS};
pub use lobby::{
    simulate_full_ai_lobby, BuyPlacement, DiscoverOffer, DiscoverSource, EliminatedEntry, Ghost,
    LastOpponent, Lobby, LobbyStatus, Manager, RoundMatch, RoundResult, SlotLocation,
};
pub use match_sim::{dominant_tribe, starter_tribe_counts, HighlightEvent, HighlightKind};
pub use pool::SharedPool;
pub use soak::{run_royale_soak, BotProfile, GateResult, RoyaleSoakReport};
