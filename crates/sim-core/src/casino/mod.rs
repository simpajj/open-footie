//! Chaos Mode: a Darkest Dungeon-inspired, character-centric football roguelite.
//!
//! The module is isolated from `career.rs`. Standard Career Mode matches leave
//! `MatchConfig::casino` as `None` and remain bit-for-bit untouched.

pub mod archetypes;
pub mod challenges;
pub mod engine;
pub mod modifiers;
pub mod opponent;
pub mod rpg;
pub mod run;
pub mod soak;
#[cfg(test)]
pub mod tests;

pub use archetypes::{
    archetype_def, archetype_unlocked, default_archetypes, generate_starter_squad, ArchetypeDef,
    StarterArchetype,
};
pub use challenges::{
    all_challenges, challenge_completed, challenge_def, challenge_progress, evaluate_challenges,
    ChallengeDef, ChallengeGroup, ChallengeId,
};
pub use engine::{
    ActiveBloodBond, CalloutIntensity, CalloutKind, CasinoLiveState, CasinoMatchCallout,
    CasinoMatchModifiers, ChaosMatchPlayer, ChaosPlayerMatchUpdate, ChaosPlayerRuntime,
};
pub use modifiers::{BountyKind, RunModifier};
pub use opponent::{build_opponent, BossKind, OpponentSetup};
pub use rpg::{
    attribute_name, trinket_effects, trinket_price, AfflictionKind, BloodBondKind, PlayerClass,
    QuirkId, ResolveState, TrinketEffects, TrinketId, TrinketRarity, VirtueKind, WoundState,
};
pub use run::{
    abandon_run, auto_starters, callout_intensity_label, callout_kind_code, compute_blood_bonds,
    formation_slot_adjacency, record_hall_of_fame, start_run, start_run_with_modifiers,
    BloodPactKind, BloodPactResult, CasinoHallOfFameEntry, CasinoLifetimeStats, CasinoMatchSetup,
    CasinoMatchSummary, CasinoMeta, CasinoPlayer, CasinoRun, ChaosPlayerMeta, FallenPlayerRecord,
    FinishOutcome, PayoutBreakdown, RunPhase, SurgeonTreatment, TavernRecruit, TrinketOffer,
};
