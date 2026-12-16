//! Lightweight player personality, club captaincy, and passive mentoring.
//!
//! Everything here is deterministic and world-only: traits, captains, and
//! mentoring assignments never consume the career RNG stream, so existing
//! match-engine and economy calibration stays anchored.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{PositionGroup, MAX_ATTRIBUTE};
use crate::operations::SquadTier;
use crate::rng::SplitMix64;
use crate::world::{Club, ClubId, Player, PlayerId, World};

/// Visible personality traits. Players carry at most two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerTrait {
    BigGamePlayer,
    SuperSub,
    HotHead,
    ModelPro,
    CultHero,
    Mercenary,
}

impl PlayerTrait {
    pub const ALL: [Self; 6] = [
        Self::BigGamePlayer,
        Self::SuperSub,
        Self::HotHead,
        Self::ModelPro,
        Self::CultHero,
        Self::Mercenary,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::BigGamePlayer => "big_game_player",
            Self::SuperSub => "super_sub",
            Self::HotHead => "hot_head",
            Self::ModelPro => "model_pro",
            Self::CultHero => "cult_hero",
            Self::Mercenary => "mercenary",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "big_game_player" => Some(Self::BigGamePlayer),
            "super_sub" => Some(Self::SuperSub),
            "hot_head" => Some(Self::HotHead),
            "model_pro" => Some(Self::ModelPro),
            "cult_hero" => Some(Self::CultHero),
            "mercenary" => Some(Self::Mercenary),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::BigGamePlayer => "Big Game Player",
            Self::SuperSub => "Super Sub",
            Self::HotHead => "Hot Head",
            Self::ModelPro => "Model Pro",
            Self::CultHero => "Cult Hero",
            Self::Mercenary => "Mercenary",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::BigGamePlayer => {
                "Raises composure and finishing by about 4–5% in derbies, six-pointers, and cup knockouts."
            }
            Self::SuperSub => {
                "Raises pace and composure by about 5% when coming off the bench from minute 60."
            }
            Self::HotHead => {
                "Slightly raises foul and yellow-card risk in big matches or under high press and man-marking."
            }
            Self::ModelPro => {
                "More resilient morale in poor form and unlocks passive youth mentoring."
            }
            Self::CultHero => {
                "Cushions fan morale and slows team morale drops after defeats."
            }
            Self::Mercenary => {
                "Expects about 8% higher wages and pushes harder for moves to bigger clubs."
            }
        }
    }
}

/// Traits that cannot coexist on the same player.
pub fn contradictory_traits(first: PlayerTrait, second: PlayerTrait) -> bool {
    use PlayerTrait::*;
    matches!(
        (first, second),
        (ModelPro, Mercenary)
            | (Mercenary, ModelPro)
            | (ModelPro, HotHead)
            | (HotHead, ModelPro)
            | (CultHero, Mercenary)
            | (Mercenary, CultHero)
    )
}

/// Keep only valid, unique, non-contradictory traits, capped at two.
pub fn sanitize_traits(traits: &[PlayerTrait]) -> Vec<PlayerTrait> {
    let mut result: Vec<PlayerTrait> = Vec::with_capacity(2);
    for &trait_kind in traits {
        if result.contains(&trait_kind) {
            continue;
        }
        if result
            .iter()
            .any(|existing| contradictory_traits(*existing, trait_kind))
        {
            continue;
        }
        result.push(trait_kind);
        if result.len() == 2 {
            break;
        }
    }
    result
}

impl Player {
    pub fn has_trait(&self, trait_kind: PlayerTrait) -> bool {
        self.traits.contains(&trait_kind)
    }
}

/// Stable 64-bit mix for deterministic trait seeding. Never touches the game RNG.
fn mix64(mut value: u64) -> u64 {
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

fn name_hash(name: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in name.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn trait_weights(player: &Player) -> [f32; 6] {
    let attrs = player.attributes;
    let hidden = player.hidden;
    let age = f32::from(player.age);
    let consistency = f32::from(hidden.consistency);
    let injury = f32::from(hidden.injury_proneness);
    let composure = f32::from(attrs.composure);
    let decisions = f32::from(attrs.decisions);
    let leadership = f32::from(attrs.leadership);
    let work_rate = f32::from(attrs.work_rate);
    let pace = f32::from(attrs.pace);
    let stamina = f32::from(attrs.stamina);
    let ability = f32::from(hidden.current_ability) / 10.0;

    // Weights are intentionally modest and sum to a stable base. Age,
    // attributes, form profile, and hidden consistency/injury shape which
    // traits a player is likely to carry.
    let big_game = (0.55
        + composure * 0.055
        + consistency * 0.04
        + (age - 20.0).max(0.0) * 0.025
        + if matches!(
            player.position.group(),
            PositionGroup::Midfield | PositionGroup::Attack
        ) {
            0.25
        } else {
            0.0
        })
    .clamp(0.25, 2.2);
    let super_sub = (0.45
        + pace * 0.05
        + composure * 0.025
        + if age <= 29.0 { 0.35 } else { 0.0 }
        + if stamina < 13.0 { 0.25 } else { 0.0 })
    .clamp(0.20, 2.0);
    let hot_head = (0.45
        + (20.0 - composure) * 0.055
        + (20.0 - decisions) * 0.035
        + if age <= 24.0 { 0.45 } else { 0.0 }
        + injury * 0.02)
        .clamp(0.20, 2.2);
    let model_pro = (0.50
        + consistency * 0.06
        + work_rate * 0.045
        + leadership * 0.045
        + if age >= 26.0 { 0.55 } else { 0.0 }
        - if injury >= 15.0 { 0.25 } else { 0.0 })
    .clamp(0.20, 2.4);
    let cult_hero = (0.35
        + age * 0.025
        + leadership * 0.04
        + work_rate * 0.03
        + if age >= 28.0 { 0.45 } else { 0.0 })
    .clamp(0.15, 2.0);
    let mercenary = (0.35
        + ability * 0.045
        + if (22..=31).contains(&player.age) {
            0.40
        } else {
            0.0
        }
        + (20.0 - leadership) * 0.018)
        .clamp(0.15, 2.2);

    [
        big_game, super_sub, hot_head, model_pro, cult_hero, mercenary,
    ]
}

fn pick_weighted(
    rng: &mut SplitMix64,
    weights: &[f32; 6],
    excluded: &[PlayerTrait],
) -> Option<PlayerTrait> {
    let mut total = 0.0f32;
    for (index, trait_kind) in PlayerTrait::ALL.into_iter().enumerate() {
        if excluded.contains(&trait_kind) {
            continue;
        }
        if excluded
            .iter()
            .any(|existing| contradictory_traits(*existing, trait_kind))
        {
            continue;
        }
        total += weights[index].max(0.0);
    }
    if total <= f32::EPSILON {
        return None;
    }
    let mut roll = rng.next_f32() * total;
    for (index, trait_kind) in PlayerTrait::ALL.into_iter().enumerate() {
        if excluded.contains(&trait_kind)
            || excluded
                .iter()
                .any(|existing| contradictory_traits(*existing, trait_kind))
        {
            continue;
        }
        let weight = weights[index].max(0.0);
        if roll < weight {
            return Some(trait_kind);
        }
        roll -= weight;
    }
    None
}

/// Deterministically assign traits to a player without consuming the world RNG.
///
/// Around 25–30% of players receive one trait; a smaller share receive two.
pub fn seed_player_traits(player: &Player, world_seed: u64) -> Vec<PlayerTrait> {
    let seed = mix64(
        world_seed
            ^ u64::from(player.id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ name_hash(&player.name)
            ^ (u64::from(player.age) << 32),
    );
    let mut rng = SplitMix64::new(seed);

    let mut chance = 0.26f32;
    if player.age >= 26 {
        chance += 0.02;
    }
    if player.age <= 21 {
        chance -= 0.02;
    }
    if player.hidden.consistency >= 13 {
        chance += 0.015;
    }
    if player.hidden.injury_proneness >= 13 {
        chance += 0.01;
    }
    if player.attributes.leadership >= 13 {
        chance += 0.01;
    }
    let chance = chance.clamp(0.18, 0.36);
    if !rng.chance_f32(chance) {
        return Vec::new();
    }

    let weights = trait_weights(player);
    let Some(first) = pick_weighted(&mut rng, &weights, &[]) else {
        return Vec::new();
    };
    let mut traits = vec![first];
    if rng.chance_f32(0.20) {
        if let Some(second) = pick_weighted(&mut rng, &weights, &traits) {
            traits.push(second);
        }
    }
    sanitize_traits(&traits)
}

/// Ensure every player has deterministic traits and every club has a captain
/// and vice-captain. Existing valid values are always preserved.
pub fn ensure_world_personality(world: &mut World) {
    for player in &mut world.players {
        if player.traits.is_empty() {
            player.traits = seed_player_traits(player, world.seed);
        } else {
            let sanitized = sanitize_traits(&player.traits);
            if sanitized != player.traits {
                player.traits = sanitized;
            }
        }
    }
    ensure_world_club_captains(world);
}

/// Assign captains deterministically where missing or invalid, preserving any
/// valid existing captain and vice-captain.
pub fn ensure_world_club_captains(world: &mut World) {
    let mut assignments: Vec<(ClubId, Option<PlayerId>, Option<PlayerId>)> = Vec::new();

    for club in &world.clubs {
        let roster: Vec<&Player> = world
            .players
            .iter()
            .filter(|player| player.club_id == Some(club.id))
            .collect();
        if roster.is_empty() {
            assignments.push((club.id, None, None));
            continue;
        }
        let valid = |id: Option<PlayerId>| -> Option<PlayerId> {
            id.filter(|player_id| roster.iter().any(|player| player.id == *player_id))
        };
        let existing_captain = valid(club.captain_id);
        let existing_vice = valid(club.vice_captain_id).filter(|id| Some(*id) != existing_captain);
        if existing_captain.is_some() && existing_vice.is_some() {
            assignments.push((club.id, existing_captain, existing_vice));
            continue;
        }

        let mut ranked: Vec<(i32, PlayerId)> = roster
            .iter()
            .map(|player| {
                let senior = if player.squad_tier == SquadTier::Senior {
                    60
                } else {
                    0
                };
                let top_eleven = roster
                    .iter()
                    .filter(|candidate| {
                        candidate.squad_tier == SquadTier::Senior
                            && (candidate.hidden.current_ability > player.hidden.current_ability
                                || (candidate.hidden.current_ability
                                    == player.hidden.current_ability
                                    && candidate.id < player.id))
                    })
                    .count()
                    < 11;
                let first_team = if top_eleven { 22 } else { 0 };
                let score = i32::from(player.attributes.leadership) * 10
                    + i32::from(player.age) * 2
                    + senior
                    + first_team
                    + i32::from(player.hidden.consistency) * 2
                    + i32::from(player.attributes.work_rate) / 2;
                (score, player.id)
            })
            .collect();
        ranked.sort_by(|first, second| second.0.cmp(&first.0).then_with(|| first.1.cmp(&second.1)));

        let captain = existing_captain.or_else(|| ranked.first().map(|(_, id)| *id));
        let vice = existing_vice.filter(|id| Some(*id) != captain).or_else(|| {
            ranked
                .iter()
                .map(|(_, id)| *id)
                .find(|id| Some(*id) != captain)
        });
        assignments.push((club.id, captain, vice));
    }

    for (club_id, captain_id, vice_captain_id) in assignments {
        if let Some(club) = world.clubs.iter_mut().find(|club| club.id == club_id) {
            club.captain_id = captain_id;
            club.vice_captain_id = vice_captain_id;
        }
    }
}

/// Find the best candidate captain for a single club using the same weighted
/// rule as automatic assignment.
pub fn best_captain_for_club(world: &World, club_id: ClubId) -> Option<PlayerId> {
    let roster: Vec<&Player> = world
        .players
        .iter()
        .filter(|player| player.club_id == Some(club_id) && player.squad_tier == SquadTier::Senior)
        .collect();
    roster
        .iter()
        .max_by_key(|player| {
            (
                i32::from(player.attributes.leadership) * 10
                    + i32::from(player.age) * 2
                    + i32::from(player.hidden.consistency) * 2,
                std::cmp::Reverse(player.id),
            )
        })
        .map(|player| player.id)
}

/// True when the club has a senior player with the Cult Hero trait.
pub fn club_has_cult_hero(world: &World, club_id: ClubId) -> bool {
    world
        .players
        .iter()
        .any(|player| player.club_id == Some(club_id) && player.has_trait(PlayerTrait::CultHero))
}

/// Active on-pitch leader for a club: captain first, then vice-captain. Only
/// players who appeared in the match count.
pub fn active_match_leader(club: &Club, appeared: &HashSet<PlayerId>) -> Option<(PlayerId, u8)> {
    if let Some(captain) = club.captain_id {
        if appeared.contains(&captain) {
            return Some((captain, 0));
        }
    }
    if let Some(vice) = club.vice_captain_id {
        if appeared.contains(&vice) {
            return Some((vice, 1));
        }
    }
    None
}

/// Small deterministic hash used by mentoring nudges and trait inheritance.
pub fn deterministic_roll(seed: u64, salt_a: u64, salt_b: u64) -> u32 {
    (mix64(seed ^ salt_a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt_b) % 10_000) as u32
}

/// Validate traits stored on a player. Returns a human-readable error if the
/// list breaks the cap, repeats, or contains a contradictory pair.
pub fn validate_player_traits(traits: &[PlayerTrait]) -> Result<(), String> {
    if traits.len() > 2 {
        return Err(format!("carries {} traits; the cap is 2", traits.len()));
    }
    let mut seen = HashSet::new();
    for trait_kind in traits {
        if !seen.insert(*trait_kind) {
            return Err(format!("repeats trait '{}'", trait_kind.code()));
        }
    }
    for (index, first) in traits.iter().enumerate() {
        for second in traits.iter().skip(index + 1) {
            if contradictory_traits(*first, *second) {
                return Err(format!(
                    "combines contradictory traits '{}' and '{}'",
                    first.code(),
                    second.code()
                ));
            }
        }
    }
    Ok(())
}

/// Trait-aware helper used by the match engine for HotHead activation.
pub fn hot_head_active(
    traits: &[PlayerTrait],
    high_stakes: bool,
    pressing_high: bool,
    man_marking: bool,
) -> bool {
    traits.contains(&PlayerTrait::HotHead) && (high_stakes || pressing_high || man_marking)
}

/// Trait-aware helper used by match day morale. Returns a multiplier on the
/// chance of a team-wide morale dip after a defeat.
pub fn defeat_morale_dip_multiplier(player: &Player, active_leader_leadership: u8) -> f32 {
    let mut multiplier = 1.0f32;
    if player.has_trait(PlayerTrait::ModelPro) {
        multiplier *= 0.65;
    }
    if player.has_trait(PlayerTrait::CultHero) {
        multiplier *= 0.85;
    }
    if active_leader_leadership > 0 {
        let cushion = (1.0 - 0.025 * f32::from(active_leader_leadership)).clamp(0.45, 1.0);
        multiplier *= cushion;
    }
    multiplier
}

/// Weekly mentoring helpers. Returns the mentor id chosen for each young
/// player, keyed by mentee.
pub fn compute_mentoring_assignments(
    world: &World,
    starts_by_player: &HashMap<PlayerId, u16>,
) -> Vec<(PlayerId, PlayerId)> {
    let mut assignments = Vec::new();
    for club in &world.clubs {
        let roster: Vec<&Player> = world
            .players
            .iter()
            .filter(|player| player.club_id == Some(club.id))
            .collect();
        let mentors: Vec<(&Player, i32)> = roster
            .iter()
            .copied()
            .filter(|player| {
                player.squad_tier == SquadTier::Senior
                    && player.age >= 28
                    && (player.has_trait(PlayerTrait::ModelPro)
                        || player.attributes.leadership >= 15)
                    && starts_by_player.get(&player.id).copied().unwrap_or(0) >= 3
            })
            .map(|player| {
                let score = i32::from(player.attributes.leadership)
                    + if player.has_trait(PlayerTrait::ModelPro) {
                        8
                    } else {
                        0
                    };
                (player, score)
            })
            .collect();
        if mentors.is_empty() {
            continue;
        }
        for mentee in roster.iter().copied().filter(|player| player.age <= 21) {
            let mentor = mentors
                .iter()
                .filter(|(mentor, _)| {
                    mentor.id != mentee.id && mentor.position.group() == mentee.position.group()
                })
                .max_by_key(|(mentor, score)| (*score, std::cmp::Reverse(mentor.id)))
                .map(|(mentor, _)| *mentor);
            if let Some(mentor) = mentor {
                assignments.push((mentee.id, mentor.id));
            }
        }
    }
    assignments
}

/// Map of position group as a stable index, reused in tests.
pub fn position_group_index(group: PositionGroup) -> usize {
    match group {
        PositionGroup::Goalkeeper => 0,
        PositionGroup::Defence => 1,
        PositionGroup::Midfield => 2,
        PositionGroup::Attack => 3,
    }
}

/// Annual chance for a mentored young player to inherit one of the mentor's
/// positive traits if they have an open slot. Deterministic and bounded.
pub fn maybe_inherit_mentored_trait(
    player: &mut Player,
    mentor: &Player,
    world_seed: u64,
    season_start_year: u16,
) -> bool {
    if player.age > 21 || player.traits.len() >= 2 {
        return false;
    }
    let inherited: Option<PlayerTrait> = if mentor.has_trait(PlayerTrait::ModelPro) {
        Some(PlayerTrait::ModelPro)
    } else if mentor.has_trait(PlayerTrait::BigGamePlayer) {
        Some(PlayerTrait::BigGamePlayer)
    } else {
        // A high-leadership mentor can still pass on big-game temperament.
        if mentor.attributes.leadership >= 15 {
            Some(PlayerTrait::BigGamePlayer)
        } else {
            None
        }
    };
    let Some(inherited) = inherited else {
        return false;
    };
    if player.traits.contains(&inherited)
        || player
            .traits
            .iter()
            .any(|existing| contradictory_traits(*existing, inherited))
    {
        return false;
    }
    let roll = deterministic_roll(
        world_seed ^ u64::from(player.id),
        u64::from(season_start_year),
        0x4D45_4E54_4F52,
    );
    // 6% annual chance, deterministic per player and season.
    if roll >= 600 {
        return false;
    }
    player.traits.push(inherited);
    player.traits = sanitize_traits(&player.traits);
    true
}

/// Trait case for a player's maximum attribute clamp; kept here so validation
/// and seeding share one definition.
pub const MAX_TRAITS: usize = 2;

/// Clamp an attribute value used by trait descriptions.
pub fn clamp_attribute(value: u8) -> u8 {
    value.clamp(1, MAX_ATTRIBUTE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate_world, WorldGenConfig};

    #[test]
    fn trait_codes_round_trip_and_contradictions_are_filtered() {
        for trait_kind in PlayerTrait::ALL {
            assert_eq!(PlayerTrait::from_code(trait_kind.code()), Some(trait_kind));
            assert!(!trait_kind.label().is_empty());
            assert!(!trait_kind.description().is_empty());
        }
        assert!(contradictory_traits(
            PlayerTrait::ModelPro,
            PlayerTrait::Mercenary
        ));
        assert!(contradictory_traits(
            PlayerTrait::Mercenary,
            PlayerTrait::ModelPro
        ));
        let cleaned = sanitize_traits(&[
            PlayerTrait::ModelPro,
            PlayerTrait::Mercenary,
            PlayerTrait::ModelPro,
        ]);
        assert_eq!(cleaned, vec![PlayerTrait::ModelPro]);
        let repaired = sanitize_traits(&[
            PlayerTrait::HotHead,
            PlayerTrait::HotHead,
            PlayerTrait::SuperSub,
            PlayerTrait::BigGamePlayer,
        ]);
        assert_eq!(repaired.len(), 2);
        assert_eq!(validate_player_traits(&repaired), Ok(()));
        assert!(validate_player_traits(&[PlayerTrait::ModelPro, PlayerTrait::Mercenary]).is_err());
        assert!(validate_player_traits(&[
            PlayerTrait::BigGamePlayer,
            PlayerTrait::SuperSub,
            PlayerTrait::HotHead
        ])
        .is_err());
    }

    #[test]
    fn world_generation_seeds_traits_at_a_natural_rate_without_contradictions() {
        let world = generate_world(&WorldGenConfig::default());
        let with_traits = world
            .players
            .iter()
            .filter(|player| !player.traits.is_empty())
            .count();
        let rate = with_traits as f64 / world.players.len().max(1) as f64;
        assert!(
            (0.22..=0.34).contains(&rate),
            "expected roughly 25-30% of players to carry a trait, got {:.1}%",
            rate * 100.0
        );
        for player in &world.players {
            assert!(
                player.traits.len() <= 2,
                "{} has too many traits",
                player.name
            );
            validate_player_traits(&player.traits)
                .unwrap_or_else(|error| panic!("{}: {error}", player.name));
        }
        let model_pros = world
            .players
            .iter()
            .filter(|player| player.has_trait(PlayerTrait::ModelPro))
            .count();
        let mercenaries = world
            .players
            .iter()
            .filter(|player| player.has_trait(PlayerTrait::Mercenary))
            .count();
        assert!(model_pros > 0 && mercenaries > 0);
        assert!(world.players.iter().all(|player| {
            !(player.has_trait(PlayerTrait::ModelPro) && player.has_trait(PlayerTrait::Mercenary))
        }));
    }

    #[test]
    fn seeding_is_deterministic_and_idempotent() {
        let mut first = generate_world(&WorldGenConfig {
            seed: 77,
            ..WorldGenConfig::default()
        });
        let mut second = first.clone();
        let snapshot: Vec<(PlayerId, Vec<PlayerTrait>)> = first
            .players
            .iter()
            .map(|player| (player.id, player.traits.clone()))
            .collect();
        ensure_world_personality(&mut first);
        ensure_world_personality(&mut second);
        assert_eq!(first.players, second.players);
        for (index, player) in first.players.iter().enumerate() {
            assert_eq!(player.traits, snapshot[index].1);
        }
    }

    #[test]
    fn captains_are_assigned_and_reassigned_when_missing() {
        let mut world = generate_world(&WorldGenConfig::default());
        for club in &world.clubs {
            assert!(club.captain_id.is_some(), "{} has no captain", club.name);
            assert!(club.vice_captain_id.is_some(), "{} has no vice", club.name);
            assert_ne!(club.captain_id, club.vice_captain_id);
            let captain = world
                .player(club.captain_id.unwrap())
                .expect("captain exists");
            assert_eq!(captain.club_id, Some(club.id));
        }
        let club_id = world.clubs[0].id;
        let old_captain = world.clubs[0].captain_id.unwrap();
        let new_team = world
            .clubs
            .iter()
            .find(|club| club.id != club_id)
            .unwrap()
            .id;
        let player = world
            .players
            .iter_mut()
            .find(|player| player.id == old_captain)
            .unwrap();
        player.club_id = Some(new_team);
        ensure_world_club_captains(&mut world);
        let club = world.club(club_id).unwrap();
        assert_ne!(club.captain_id, Some(old_captain));
        assert_ne!(club.captain_id, club.vice_captain_id);
        let new_captain = world.player(club.captain_id.unwrap()).unwrap();
        assert_eq!(new_captain.club_id, Some(club_id));
    }
}
