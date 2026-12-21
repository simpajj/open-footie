//! Pitch synergies and pairwise starting continuity.
//!
//! Five adjacent-slot micro-synergies reward a settled XI without adding
//! spreadsheet management. Evaluation is pure over the active formation slots,
//! player attributes, and pair-start counts.

use std::collections::{HashMap, HashSet};

use serde::de::{self, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::attributes::{Attributes, Position};
use crate::match_engine::Formation;
use crate::PlayerId;

pub type PairKey = (PlayerId, PlayerId);

/// Competitive starts together required to move a pair from Developing to Active.
pub const SYNERGY_ACTIVE_STARTS: u16 = 5;

/// A micro-synergy between two adjacent formation slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynergyKind {
    OverlappingFlank,
    TelepathicLink,
    BrickWall,
    MidfieldEngine,
    StrikePartnership,
}

impl SynergyKind {
    pub const ALL: [Self; 5] = [
        Self::OverlappingFlank,
        Self::TelepathicLink,
        Self::BrickWall,
        Self::MidfieldEngine,
        Self::StrikePartnership,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::OverlappingFlank => "overlapping_flank",
            Self::TelepathicLink => "telepathic_link",
            Self::BrickWall => "brick_wall",
            Self::MidfieldEngine => "midfield_engine",
            Self::StrikePartnership => "strike_partnership",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::OverlappingFlank => "Overlapping Flank",
            Self::TelepathicLink => "Telepathic Link",
            Self::BrickWall => "Brick Wall",
            Self::MidfieldEngine => "Midfield Engine",
            Self::StrikePartnership => "Strike Partnership",
        }
    }

    /// One-line description of what the link improves.
    pub const fn effect(self) -> &'static str {
        match self {
            Self::OverlappingFlank => "wide chance creation",
            Self::TelepathicLink => "through-ball completion",
            Self::BrickWall => "central box defence",
            Self::MidfieldEngine => "midfield ball retention",
            Self::StrikePartnership => "striker combination play",
        }
    }
}

/// How settled a qualifying pair is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SynergyTier {
    Developing,
    Active,
    Iconic,
}

impl SynergyTier {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Developing => "developing",
            Self::Active => "active",
            Self::Iconic => "iconic",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Developing => "Developing",
            Self::Active => "Active",
            Self::Iconic => "Iconic",
        }
    }

    pub const fn from_starts(starts_together: u16) -> Self {
        if starts_together >= 20 {
            Self::Iconic
        } else if starts_together >= SYNERGY_ACTIVE_STARTS {
            Self::Active
        } else {
            Self::Developing
        }
    }

    /// Modest symmetrical match-engine multiplier on the relevant check.
    pub const fn multiplier(self) -> f32 {
        match self {
            Self::Developing => 1.0,
            Self::Active => 1.025,
            Self::Iconic => 1.04,
        }
    }

    pub const fn bonus_percent(self) -> f32 {
        match self {
            Self::Developing => 0.0,
            Self::Active => 2.5,
            Self::Iconic => 4.0,
        }
    }

    pub fn effect_sentence(self, kind: SynergyKind) -> String {
        match self {
            Self::Developing => format!(
                "Developing — {} more starts together unlocks +2.5% {}.",
                5,
                kind.effect()
            ),
            Self::Active => format!(
                "+{:.1}% {} (5+ starts together).",
                self.bonus_percent(),
                kind.effect()
            ),
            Self::Iconic => format!(
                "+{:.1}% {} — iconic partnership (20+ starts together).",
                self.bonus_percent(),
                kind.effect()
            ),
        }
    }
}

/// One qualifying synergy in the active lineup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineupSynergy {
    pub kind: SynergyKind,
    pub tier: SynergyTier,
    pub slot_a: u8,
    pub slot_b: u8,
    pub player_a: PlayerId,
    pub player_b: PlayerId,
    pub starts_together: u16,
}

impl LineupSynergy {
    pub fn name(&self) -> &'static str {
        self.kind.label()
    }

    pub fn effect_sentence(&self) -> String {
        self.tier.effect_sentence(self.kind)
    }

    /// Starts needed to unlock the Active tier, when the pair is still Developing.
    pub fn starts_remaining(&self) -> Option<u16> {
        (self.starts_together < SYNERGY_ACTIVE_STARTS)
            .then(|| SYNERGY_ACTIVE_STARTS - self.starts_together)
    }

    pub fn is_near_unlocked(&self) -> bool {
        self.starts_remaining().is_some()
    }
}

/// Canonical pair key used by `pair_starts`.
pub fn canonical_pair(first: PlayerId, second: PlayerId) -> PairKey {
    if first <= second {
        (first, second)
    } else {
        (second, first)
    }
}

pub fn pair_starts_for(
    pair_starts: &HashMap<PairKey, u16>,
    first: PlayerId,
    second: PlayerId,
) -> u16 {
    if first == second {
        return 0;
    }
    pair_starts
        .get(&canonical_pair(first, second))
        .copied()
        .unwrap_or(0)
}

/// Increment every distinct pair of starters by one competitive start.
pub fn record_pair_starts(pair_starts: &mut HashMap<PairKey, u16>, starters: &[PlayerId]) {
    let unique: Vec<PlayerId> = {
        let mut seen = HashSet::new();
        starters
            .iter()
            .copied()
            .filter(|id| seen.insert(*id))
            .collect()
    };
    for (index, first) in unique.iter().enumerate() {
        for second in unique.iter().skip(index + 1) {
            let key = canonical_pair(*first, *second);
            let entry = pair_starts.entry(key).or_insert(0);
            *entry = entry.saturating_add(1);
        }
    }
}

/// Filter a career pair-start map down to pairs present in a team sheet.
pub fn pair_starts_subset(
    pair_starts: &HashMap<PairKey, u16>,
    player_ids: &[PlayerId],
) -> Vec<(PairKey, u16)> {
    let ids: HashSet<PlayerId> = player_ids.iter().copied().collect();
    let mut entries: Vec<(PairKey, u16)> = pair_starts
        .iter()
        .filter(|((first, second), _)| ids.contains(first) && ids.contains(second))
        .map(|(key, starts)| (*key, *starts))
        .collect();
    entries.sort_by_key(|(key, _)| *key);
    entries
}

fn qualifies_flank(fullback: &Attributes, winger: &Attributes) -> bool {
    fullback.pace >= 12 && fullback.stamina >= 12 && winger.crossing >= 12 && winger.dribbling >= 12
}

fn qualifies_telepathic(midfielder: &Attributes, striker: &Attributes) -> bool {
    midfielder.vision >= 12
        && midfielder.passing >= 12
        && striker.pace >= 12
        && striker.finishing >= 12
}

fn qualifies_brick_wall(first: &Attributes, second: &Attributes) -> bool {
    first.marking >= 12 && first.composure >= 12 && second.marking >= 12 && second.composure >= 12
}

fn qualifies_midfield_engine(first: &Attributes, second: &Attributes) -> bool {
    let engine = |attributes: &Attributes| {
        attributes.work_rate >= 12 && attributes.stamina >= 12 && attributes.passing >= 12
    };
    engine(first) && engine(second)
}

fn qualifies_strike_partnership(first: &Attributes, second: &Attributes) -> bool {
    let finisher =
        |attributes: &Attributes| attributes.finishing >= 12 && attributes.strength >= 12;
    let runner = |attributes: &Attributes| attributes.pace >= 12 && attributes.vision >= 12;
    (finisher(first) && runner(second)) || (runner(first) && finisher(second))
}

/// Evaluate all qualifying micro-synergies for the active formation slots.
///
/// `attributes_of` resolves each starter's visible attributes. The result is
/// ordered by slot pair so pitch links and hover cards stay stable.
pub fn evaluate_lineup_synergies(
    formation: Formation,
    starters: &[PlayerId],
    attributes_of: impl Fn(PlayerId) -> Option<Attributes>,
    pair_starts: &HashMap<PairKey, u16>,
) -> Vec<LineupSynergy> {
    let slots = formation.slots();
    let mut result = Vec::new();
    for first_index in 0..slots.len() {
        let Some(first_id) = starters.get(first_index).copied() else {
            continue;
        };
        let Some(first_attributes) = attributes_of(first_id) else {
            continue;
        };
        for second_index in (first_index + 1)..slots.len() {
            let Some(second_id) = starters.get(second_index).copied() else {
                continue;
            };
            let Some(second_attributes) = attributes_of(second_id) else {
                continue;
            };
            let first_position = slots[first_index].position;
            let second_position = slots[second_index].position;
            let kind = match (first_position, second_position) {
                (Position::LeftBack, Position::LeftWing)
                | (Position::RightBack, Position::RightWing) => {
                    if qualifies_flank(&first_attributes, &second_attributes) {
                        Some(SynergyKind::OverlappingFlank)
                    } else {
                        None
                    }
                }
                (Position::CentreMidfielder, Position::Striker)
                | (Position::AttackingMidfielder, Position::Striker) => {
                    if qualifies_telepathic(&first_attributes, &second_attributes) {
                        Some(SynergyKind::TelepathicLink)
                    } else {
                        None
                    }
                }
                (Position::Striker, Position::CentreMidfielder)
                | (Position::Striker, Position::AttackingMidfielder) => {
                    if qualifies_telepathic(&second_attributes, &first_attributes) {
                        Some(SynergyKind::TelepathicLink)
                    } else {
                        None
                    }
                }
                (Position::CentreBack, Position::CentreBack) => {
                    if qualifies_brick_wall(&first_attributes, &second_attributes) {
                        Some(SynergyKind::BrickWall)
                    } else {
                        None
                    }
                }
                (Position::CentreMidfielder, Position::CentreMidfielder)
                | (Position::DefensiveMidfielder, Position::CentreMidfielder)
                | (Position::CentreMidfielder, Position::DefensiveMidfielder) => {
                    if qualifies_midfield_engine(&first_attributes, &second_attributes) {
                        Some(SynergyKind::MidfieldEngine)
                    } else {
                        None
                    }
                }
                (Position::Striker, Position::Striker) => {
                    if qualifies_strike_partnership(&first_attributes, &second_attributes) {
                        Some(SynergyKind::StrikePartnership)
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let Some(kind) = kind else {
                continue;
            };
            let starts_together = pair_starts_for(pair_starts, first_id, second_id);
            result.push(LineupSynergy {
                kind,
                tier: SynergyTier::from_starts(starts_together),
                slot_a: first_index as u8,
                slot_b: second_index as u8,
                player_a: first_id,
                player_b: second_id,
                starts_together,
            });
        }
    }
    result.sort_by_key(|synergy| (synergy.slot_a, synergy.slot_b, synergy.kind));
    result
}

/// Maximum match multiplier for one synergy kind in a set of active synergies.
pub fn best_synergy_multiplier(synergies: &[LineupSynergy], kind: SynergyKind) -> f32 {
    synergies
        .iter()
        .filter(|synergy| synergy.kind == kind)
        .map(|synergy| synergy.tier.multiplier())
        .fold(1.0f32, f32::max)
}

/// Serde bridge for the tuple-keyed pair-start map in the career JSON payload.
pub mod pair_starts_serde {
    use super::*;

    pub fn serialize<S>(map: &HashMap<PairKey, u16>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut entries: Vec<(PairKey, u16)> =
            map.iter().map(|(key, value)| (*key, *value)).collect();
        entries.sort_by_key(|(key, _)| *key);
        let mut state = serializer.serialize_map(Some(entries.len()))?;
        for ((first, second), value) in entries {
            state.serialize_entry(&format!("{first}:{second}"), &value)?;
        }
        state.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<HashMap<PairKey, u16>, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PairStartsVisitor;

        impl<'de> Visitor<'de> for PairStartsVisitor {
            type Value = HashMap<PairKey, u16>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a map of 'min:max' pair keys to start counts")
            }

            fn visit_map<M>(self, mut access: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                let mut map = HashMap::new();
                while let Some((key, value)) = access.next_entry::<String, u16>()? {
                    let mut parts = key.split(':');
                    let first = parts
                        .next()
                        .and_then(|part| part.parse::<PlayerId>().ok())
                        .ok_or_else(|| de::Error::custom("invalid pair key"))?;
                    let second = parts
                        .next()
                        .and_then(|part| part.parse::<PlayerId>().ok())
                        .ok_or_else(|| de::Error::custom("invalid pair key"))?;
                    if parts.next().is_some() {
                        return Err(de::Error::custom("invalid pair key"));
                    }
                    map.insert(canonical_pair(first, second), value);
                }
                Ok(map)
            }
        }

        deserializer.deserialize_map(PairStartsVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributes::Position;
    use crate::match_engine::Formation;

    fn attrs(value: u8) -> Attributes {
        Attributes {
            finishing: value,
            passing: value,
            dribbling: value,
            tackling: value,
            marking: value,
            crossing: value,
            goalkeeping: value,
            decisions: value,
            vision: value,
            composure: value,
            work_rate: value,
            leadership: value,
            pace: value,
            stamina: value,
            strength: value,
        }
    }

    fn qualities(formation: Formation) -> Vec<Position> {
        formation.slots().iter().map(|slot| slot.position).collect()
    }

    #[test]
    fn detects_each_micro_synergy_on_adjacent_slots() {
        let formation = Formation::FourFourTwo;
        let positions = qualities(formation);
        let high = attrs(15);
        let starters: Vec<PlayerId> = (1..=11).collect();
        let map: HashMap<PlayerId, Attributes> = starters.iter().map(|id| (*id, high)).collect();
        let synergies = evaluate_lineup_synergies(
            formation,
            &starters,
            |id| map.get(&id).copied(),
            &HashMap::new(),
        );
        let kinds: HashSet<SynergyKind> = synergies.iter().map(|s| s.kind).collect();
        assert!(kinds.contains(&SynergyKind::OverlappingFlank));
        assert!(kinds.contains(&SynergyKind::TelepathicLink));
        assert!(kinds.contains(&SynergyKind::BrickWall));
        assert!(kinds.contains(&SynergyKind::MidfieldEngine));
        assert!(kinds.contains(&SynergyKind::StrikePartnership));
        // Flank pairs are only DL+AML and DR+AMR in 4-4-2.
        let flank_slots: Vec<(u8, u8)> = synergies
            .iter()
            .filter(|s| s.kind == SynergyKind::OverlappingFlank)
            .map(|s| (s.slot_a, s.slot_b))
            .collect();
        let left_back = positions
            .iter()
            .position(|p| *p == Position::LeftBack)
            .unwrap() as u8;
        let left_wing = positions
            .iter()
            .position(|p| *p == Position::LeftWing)
            .unwrap() as u8;
        assert!(flank_slots.contains(&(left_back, left_wing)));
    }

    #[test]
    fn tiers_advance_from_developing_to_active_to_iconic() {
        let formation = Formation::FourFourTwo;
        let positions = qualities(formation);
        let left_back = positions
            .iter()
            .position(|p| *p == Position::LeftBack)
            .unwrap() as PlayerId
            + 1;
        let left_wing = positions
            .iter()
            .position(|p| *p == Position::LeftWing)
            .unwrap() as PlayerId
            + 1;
        let starters: Vec<PlayerId> = (1..=11).collect();

        let flank_tier = |starts: u16| -> SynergyTier {
            let mut pair_starts = HashMap::new();
            pair_starts.insert(canonical_pair(left_back, left_wing), starts);
            let high = attrs(15);
            evaluate_lineup_synergies(formation, &starters, |_| Some(high), &pair_starts)
                .into_iter()
                .find(|s| {
                    s.kind == SynergyKind::OverlappingFlank
                        && s.player_a == left_back
                        && s.player_b == left_wing
                })
                .expect("left flank synergy")
                .tier
        };

        assert_eq!(flank_tier(0), SynergyTier::Developing);
        assert_eq!(flank_tier(4), SynergyTier::Developing);
        assert_eq!(flank_tier(5), SynergyTier::Active);
        assert_eq!(flank_tier(19), SynergyTier::Active);
        assert_eq!(flank_tier(20), SynergyTier::Iconic);
        assert!(SynergyTier::Active.multiplier() > 1.0);
        assert!(SynergyTier::Iconic.multiplier() >= 1.039);
        assert_eq!(SynergyTier::Developing.multiplier(), 1.0);
    }

    #[test]
    fn weak_attributes_do_not_create_a_synergy() {
        let formation = Formation::FourFourTwo;
        let starters: Vec<PlayerId> = (1..=11).collect();
        let low = attrs(8);
        let synergies =
            evaluate_lineup_synergies(formation, &starters, |_| Some(low), &HashMap::new());
        assert!(synergies.is_empty());
    }

    #[test]
    fn pair_starts_use_canonical_keys_and_round_trip_serde() {
        let mut pair_starts = HashMap::new();
        record_pair_starts(&mut pair_starts, &[3, 1, 2, 1, 3]);
        assert_eq!(pair_starts_for(&pair_starts, 1, 3), 1);
        assert_eq!(pair_starts_for(&pair_starts, 3, 1), 1);
        assert_eq!(pair_starts_for(&pair_starts, 2, 3), 1);
        assert_eq!(pair_starts.len(), 3);

        #[derive(Serialize, Deserialize)]
        struct Wrapper {
            #[serde(with = "pair_starts_serde")]
            pair_starts: HashMap<PairKey, u16>,
        }
        let wrapper = Wrapper { pair_starts };
        let encoded = serde_json::to_string(&wrapper).expect("serialize map");
        let decoded: Wrapper = serde_json::from_str(&encoded).expect("deserialize map");
        assert_eq!(decoded.pair_starts, wrapper.pair_starts);
    }
}
