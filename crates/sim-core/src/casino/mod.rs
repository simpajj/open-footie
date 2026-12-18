//! Casino Mode: a standalone, hyper-replayable arcade game mode.
//!
//! The module is isolated from `career.rs`. It builds synthetic squads and
//! opponents, owns its run/shop/draft/challenge state, and feeds optional
//! modifiers into the standard match engine.

pub mod archetypes;
pub mod challenges;
pub mod engine;
pub mod modifiers;
pub mod opponent;
pub mod perks;
pub mod run;
pub mod soak;
#[cfg(test)]
pub mod tests;

pub use archetypes::{
    archetype_def, archetype_unlocked, default_archetypes, generate_starter_squad, ArchetypeDef,
    StarterArchetype,
};
pub use challenges::{
    all_challenges, challenge_def, challenge_progress, evaluate_challenges, mastery_challenge_for,
    ChallengeDef, ChallengeGroup, ChallengeId,
};
pub use engine::{
    combo_tier_for_points, CalloutIntensity, CalloutKind, CasinoLiveState, CasinoMatchCallout,
};
pub use modifiers::{BoosterKind, RunModifier};
pub use opponent::{build_opponent, BossKind, OpponentSetup};
pub use perks::{
    all_perks, evolution_for_base, evolution_partner, max_level, perk_def, perk_level_summary,
    perk_stats, perk_unlocked, ready_evolutions, recipe_for_evolved, CasinoMatchModifiers,
    EvolutionRecipe, PerkDef, PerkId, PerkRarity, PerkStats, EVOLUTION_RECIPES,
};
pub use run::{
    abandon_run, attribute_name, auto_starters, draft_card, draft_rarity_multiplier,
    perk_card_info, record_hall_of_fame, start_run, start_run_with_modifiers,
    CasinoHallOfFameEntry, CasinoLifetimeStats, CasinoMatchSetup, CasinoMatchSummary, CasinoMeta,
    CasinoPlayer, CasinoRun, DraftCard, FinishOutcome, MutationOutcome, MutationResult,
    PackReplacementPreview, PackTier, PayoutBreakdown, PendingPack, PerkCardViewData, RunPhase,
    StatClinicResult, TonicKind,
};
