//! From a world squad to a match-day team sheet.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position, PositionGroup};
use crate::familiarity::positional_familiarity_for;
use crate::personality::PlayerTrait;
use crate::synergy::{pair_starts_subset, PairKey};
use crate::{ClubId, PlayerId, World};

use super::tactics::{FormationSlot, Tactics};
use super::MatchError;

/// A player as the match engine sees him. Hidden potential and growth do not
/// matter for ninety minutes, so this is a deliberately smaller type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchPlayer {
    pub id: PlayerId,
    pub name: String,
    pub position: Position,
    /// Extra positions the player can cover, copied from the world player.
    #[serde(default)]
    pub secondary_positions: Vec<Position>,
    pub attributes: Attributes,
    /// 1–20, 10 is average.
    pub form: u8,
    /// 1–20.
    pub morale: u8,
    /// 0–100 at kick-off.
    pub fitness: u8,
    /// 1–20. High values mean more knocks.
    pub injury_proneness: u8,
    /// Visible personality traits copied from the world player.
    #[serde(default)]
    pub traits: Vec<PlayerTrait>,
}

impl MatchPlayer {
    /// Position-weighted current ability on the 1–200 editor scale, normalised
    /// to `0.0..=1.0`.
    pub fn ability(&self) -> f32 {
        f32::from(self.attributes.position_ability(self.position)) / 200.0
    }

    /// Form and morale are gentle multipliers. A 10 is neutral.
    pub fn form_factor(&self) -> f32 {
        0.90 + f32::from(self.form) / 100.0 + (f32::from(self.morale) - 10.0) / 200.0
    }

    pub fn fitness_factor(&self) -> f32 {
        0.85 + f32::from(self.fitness) / 100.0 * 0.15
    }

    /// The number the match engine uses for baseline quality.
    pub(crate) fn engine_quality(&self) -> f32 {
        (self.ability() * self.form_factor() * self.fitness_factor()).clamp(0.02, 1.15)
    }

    fn extra_bench_position(index: usize) -> Position {
        const EXTRA_POSITIONS: [Position; 5] = [
            Position::Goalkeeper,
            Position::CentreBack,
            Position::CentreMidfielder,
            Position::LeftWing,
            Position::Striker,
        ];
        EXTRA_POSITIONS[index % EXTRA_POSITIONS.len()]
    }
}

/// A complete team sheet: squad, starting XI, bench, and tactics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchTeam {
    pub club_id: ClubId,
    pub name: String,
    pub tactics: Tactics,
    pub players: Vec<MatchPlayer>,
    /// The eleven players that start the match.
    pub starters: Vec<PlayerId>,
    /// Club captain and vice-captain, ready for in-match leadership hooks.
    #[serde(default)]
    pub captain_id: Option<PlayerId>,
    #[serde(default)]
    pub vice_captain_id: Option<PlayerId>,
    /// Pair-start counts filtered to this squad's players.
    #[serde(default)]
    pub pair_starts: Vec<(PairKey, u16)>,
}

impl MatchTeam {
    /// Build a match team from a club in a generated or imported world.
    ///
    /// Selection optimises the whole XI with a small assignment pass over
    /// role-weighted attributes, positional familiarity, condition, and form.
    /// The remaining squad becomes a positionally balanced bench.
    pub fn from_world(
        world: &World,
        club_id: ClubId,
        tactics: Tactics,
    ) -> Result<Self, MatchError> {
        Self::from_world_with_unavailable(world, club_id, tactics, &HashSet::new())
    }

    /// Build a match team while skipping players the career layer knows are
    /// injured or otherwise unavailable. The team still needs eleven fit players.
    pub fn from_world_with_unavailable(
        world: &World,
        club_id: ClubId,
        tactics: Tactics,
        unavailable: &HashSet<PlayerId>,
    ) -> Result<Self, MatchError> {
        let club = world
            .club(club_id)
            .ok_or(MatchError::UnknownClub { club_id })?;
        let players: Vec<MatchPlayer> = world
            .senior_players_of_club(club_id)
            .map(|player| MatchPlayer {
                id: player.id,
                name: player.name.clone(),
                position: player.position,
                secondary_positions: player.secondary_positions.clone(),
                attributes: player.attributes,
                form: player.form,
                morale: player.morale,
                fitness: player.fitness,
                injury_proneness: player.hidden.injury_proneness,
                traits: player.traits.clone(),
            })
            .collect();

        if players.len() < 11 {
            return Err(MatchError::NotEnoughPlayers {
                club_id,
                found: players.len(),
            });
        }

        let available: Vec<usize> = (0..players.len())
            .filter(|index| !unavailable.contains(&players[*index].id))
            .collect();
        if available.len() < 11 {
            return Err(MatchError::InvalidLineup(format!(
                "{} has only {} available players for a {} shape",
                club.name,
                available.len(),
                tactics.formation.code()
            )));
        }

        let slots = tactics.formation.slots();
        let scores: Vec<Vec<f32>> = slots
            .iter()
            .map(|slot| {
                available
                    .iter()
                    .map(|index| selection_score(&players[*index], *slot, &tactics))
                    .collect()
            })
            .collect();
        let assignment = optimal_assignment(&scores).ok_or_else(|| {
            MatchError::InvalidLineup(format!(
                "could not assign an XI for the {} shape",
                tactics.formation.code()
            ))
        })?;
        let starters: Vec<PlayerId> = assignment
            .iter()
            .map(|column| players[available[*column]].id)
            .collect();
        let starter_set: HashSet<PlayerId> = starters.iter().copied().collect();
        let available_order = bench_order_indices(&players, &available, &starter_set, &tactics);
        let mut ordered_indices = Vec::with_capacity(players.len());
        for player in &starters {
            if let Some(index) = players.iter().position(|candidate| candidate.id == *player) {
                ordered_indices.push(index);
            }
        }
        ordered_indices.extend(available_order);
        let seen: HashSet<usize> = ordered_indices.iter().copied().collect();
        let mut remaining: Vec<usize> = (0..players.len())
            .filter(|index| !seen.contains(index))
            .collect();
        remaining.sort_by(|first, second| {
            players[*second]
                .engine_quality()
                .partial_cmp(&players[*first].engine_quality())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| players[*first].id.cmp(&players[*second].id))
        });
        ordered_indices.extend(remaining);
        let players: Vec<MatchPlayer> = ordered_indices
            .into_iter()
            .map(|index| players[index].clone())
            .collect();

        let mut team = Self::new(club_id, club.name.clone(), tactics, players, starters)?;
        team.captain_id = club.captain_id;
        team.vice_captain_id = club.vice_captain_id;
        Ok(team)
    }

    /// Attach pair-start continuity for the current squad.
    pub fn with_pair_starts(mut self, pair_starts: &HashMap<PairKey, u16>) -> Self {
        let ids: Vec<PlayerId> = self.players.iter().map(|player| player.id).collect();
        self.pair_starts = pair_starts_subset(pair_starts, &ids);
        self
    }

    /// Attach club captaincy metadata to an explicit team sheet.
    pub fn with_captains(
        mut self,
        captain_id: Option<PlayerId>,
        vice_captain_id: Option<PlayerId>,
    ) -> Self {
        self.captain_id = captain_id;
        self.vice_captain_id = vice_captain_id;
        self
    }

    /// Build a team from an explicit squad and starting XI. Useful for tests,
    /// scenario editors, and future squad-management screens.
    pub fn new(
        club_id: ClubId,
        name: impl Into<String>,
        tactics: Tactics,
        players: Vec<MatchPlayer>,
        starters: Vec<PlayerId>,
    ) -> Result<Self, MatchError> {
        if players.len() < 11 {
            return Err(MatchError::NotEnoughPlayers {
                club_id,
                found: players.len(),
            });
        }
        if starters.len() != 11 {
            return Err(MatchError::InvalidLineup(format!(
                "a starting XI must contain exactly 11 players, found {}",
                starters.len()
            )));
        }

        let ids: HashSet<PlayerId> = players.iter().map(|player| player.id).collect();
        if ids.len() != players.len() {
            return Err(MatchError::InvalidLineup(
                "squad contains duplicate player ids".to_string(),
            ));
        }
        let starter_ids: HashSet<PlayerId> = starters.iter().copied().collect();
        if starter_ids.len() != starters.len() {
            return Err(MatchError::InvalidLineup(
                "starting XI contains duplicate players".to_string(),
            ));
        }
        for id in &starters {
            if !ids.contains(id) {
                return Err(MatchError::UnknownPlayer { player_id: *id });
            }
        }

        Ok(Self {
            club_id,
            name: name.into(),
            tactics,
            players,
            starters,
            captain_id: None,
            vice_captain_id: None,
            pair_starts: Vec::new(),
        })
    }

    /// A synthetic team with every attribute set to `rating`.
    ///
    /// These are useful for calibration tests and for the match visualiser's
    /// "equal teams" mode. Ids are namespaced by club id so two synthetic teams
    /// never collide.
    pub fn uniform(club_id: ClubId, name: impl Into<String>, rating: u8, tactics: Tactics) -> Self {
        let rating = rating.clamp(1, 20);
        let attributes = Attributes {
            finishing: rating,
            passing: rating,
            dribbling: rating,
            tackling: rating,
            marking: rating,
            crossing: rating,
            goalkeeping: rating,
            decisions: rating,
            composure: rating,
            vision: rating,
            work_rate: rating,
            leadership: rating,
            pace: rating,
            stamina: rating,
            strength: rating,
        };
        let name = name.into();

        let mut players = Vec::with_capacity(16);
        let mut starters = Vec::with_capacity(11);
        for (index, slot) in tactics.formation.slots().iter().enumerate() {
            let id = synthetic_player_id(club_id, index);
            players.push(MatchPlayer {
                id,
                name: format!("{name} #{}", index + 1),
                position: slot.position,
                secondary_positions: Vec::new(),
                attributes,
                form: 10,
                morale: 14,
                fitness: 100,
                injury_proneness: 10,
                traits: Vec::new(),
            });
            starters.push(id);
        }

        for index in 0..5 {
            let id = synthetic_player_id(club_id, 11 + index);
            players.push(MatchPlayer {
                id,
                name: format!("{name} #{}", 12 + index),
                position: MatchPlayer::extra_bench_position(index),
                secondary_positions: Vec::new(),
                attributes,
                form: 10,
                morale: 14,
                fitness: 100,
                injury_proneness: 10,
                traits: Vec::new(),
            });
        }

        Self::new(club_id, name, tactics, players, starters)
            .expect("a uniform team always has a valid 16-player squad")
    }

    pub fn player(&self, player_id: PlayerId) -> Option<&MatchPlayer> {
        self.players.iter().find(|player| player.id == player_id)
    }

    pub fn bench(&self) -> Vec<PlayerId> {
        let starters: HashSet<PlayerId> = self.starters.iter().copied().collect();
        self.players
            .iter()
            .filter(|player| !starters.contains(&player.id))
            .map(|player| player.id)
            .collect()
    }

    /// Average engine quality of the starting XI, useful for previews.
    pub fn overall_rating(&self) -> f32 {
        let sum: f32 = self
            .starters
            .iter()
            .filter_map(|id| self.player(*id))
            .map(MatchPlayer::engine_quality)
            .sum();
        sum / 11.0
    }
}

fn synthetic_player_id(club_id: ClubId, index: usize) -> PlayerId {
    club_id
        .wrapping_mul(1_000)
        .wrapping_add(index as PlayerId + 1)
}

/// Role attribute weights in `Attributes::entries` order:
/// Fin, Pas, Dri, Tac, Mar, Cro, Gk, Dec, Vis, Com, Wor, Lea, Pac, Sta, Str.
fn base_slot_weights(position: Position) -> [f32; 15] {
    use Position::*;
    match position {
        Goalkeeper => [
            0.0, 0.4, 0.0, 0.0, 0.0, 0.0, 5.0, 1.2, 0.0, 1.0, 0.6, 0.8, 0.3, 0.5, 0.8,
        ],
        CentreBack => [
            0.0, 0.6, 0.2, 2.6, 2.6, 0.3, 0.0, 1.6, 0.2, 1.2, 1.0, 0.8, 0.9, 0.8, 1.8,
        ],
        LeftBack | RightBack => [
            0.0, 0.8, 0.4, 2.2, 1.8, 1.8, 0.0, 1.2, 0.3, 0.8, 1.4, 0.5, 1.8, 1.6, 0.8,
        ],
        DefensiveMidfielder => [
            0.0, 1.8, 0.5, 2.2, 1.6, 0.4, 0.0, 1.8, 1.0, 1.0, 1.8, 1.0, 0.8, 1.6, 1.2,
        ],
        CentreMidfielder => [
            0.4, 2.6, 1.0, 1.2, 0.6, 0.6, 0.0, 1.8, 2.2, 1.0, 1.6, 0.8, 0.8, 1.8, 0.6,
        ],
        AttackingMidfielder => [
            1.2, 2.4, 1.8, 0.2, 0.2, 0.8, 0.0, 1.6, 2.2, 1.6, 0.8, 0.5, 1.2, 1.0, 0.4,
        ],
        LeftWing | RightWing => [
            1.4, 1.2, 2.4, 0.2, 0.2, 2.2, 0.0, 1.0, 1.4, 1.4, 1.0, 0.3, 2.4, 1.4, 0.5,
        ],
        Striker => [
            3.0, 0.6, 1.6, 0.0, 0.0, 0.3, 0.0, 1.4, 0.6, 1.8, 0.5, 0.4, 2.0, 0.8, 1.8,
        ],
    }
}

/// Role-weighted attributes tailored to the slot and current tactical plan.
pub fn role_attribute_score(player: &MatchPlayer, slot: Position, tactics: &Tactics) -> f32 {
    let mut weights = base_slot_weights(slot);
    match tactics.pressing {
        super::Pressing::High => {
            weights[12] *= 1.35;
            weights[10] *= 1.35;
            weights[13] *= 1.35;
        }
        super::Pressing::Low => {
            weights[12] *= 0.85;
            weights[10] *= 0.85;
            weights[13] *= 0.85;
        }
        super::Pressing::Normal => {}
    }
    match tactics.passing {
        super::PassingStyle::Short => {
            weights[1] *= 1.35;
            weights[8] *= 1.35;
            weights[7] *= 1.15;
            weights[9] *= 1.10;
        }
        super::PassingStyle::Direct => {
            weights[12] *= 1.35;
            weights[14] *= 1.35;
            weights[1] *= 0.80;
            weights[8] *= 0.80;
        }
        super::PassingStyle::Mixed => {}
    }
    match tactics.mentality {
        super::Mentality::Defensive => {
            weights[3] *= 1.18;
            weights[4] *= 1.18;
            weights[10] *= 1.12;
            weights[7] *= 1.08;
        }
        super::Mentality::Attacking => {
            weights[0] *= 1.15;
            weights[2] *= 1.15;
            weights[12] *= 1.12;
            weights[9] *= 1.08;
        }
        super::Mentality::Overload => {
            weights[0] *= 1.25;
            weights[2] *= 1.25;
            weights[12] *= 1.20;
            weights[9] *= 1.12;
        }
        super::Mentality::Balanced => {}
    }
    if matches!(
        slot.group(),
        PositionGroup::Defence | PositionGroup::Midfield
    ) {
        match tactics.marking {
            super::Marking::Zonal => {
                weights[7] *= 1.25;
                weights[9] *= 1.20;
                weights[10] *= 1.20;
            }
            super::Marking::ManMarking => {
                weights[4] *= 1.25;
                weights[3] *= 1.20;
                weights[12] *= 1.15;
                weights[13] *= 1.15;
            }
            super::Marking::Mixed => {}
        }
    }
    let values = [
        player.attributes.finishing,
        player.attributes.passing,
        player.attributes.dribbling,
        player.attributes.tackling,
        player.attributes.marking,
        player.attributes.crossing,
        player.attributes.goalkeeping,
        player.attributes.decisions,
        player.attributes.vision,
        player.attributes.composure,
        player.attributes.work_rate,
        player.attributes.leadership,
        player.attributes.pace,
        player.attributes.stamina,
        player.attributes.strength,
    ];
    let mut total = 0.0f32;
    let mut weight_sum = 0.0f32;
    for (value, weight) in values.into_iter().zip(weights) {
        total += f32::from(value) * weight;
        weight_sum += weight;
    }
    if weight_sum <= 0.0 {
        return 0.0;
    }
    (total / weight_sum / 20.0).clamp(0.0, 1.0)
}

/// Score one player for one formation slot under the active tactics.
pub(crate) fn selection_score(player: &MatchPlayer, slot: FormationSlot, tactics: &Tactics) -> f32 {
    let familiarity =
        positional_familiarity_for(player.position, &player.secondary_positions, slot.position);
    let role_score = role_attribute_score(player, slot.position, tactics);
    (0.50 + 0.50 * role_score)
        * familiarity.multiplier
        * player.form_factor()
        * player.fitness_factor()
}

fn overall_score(player: &MatchPlayer, tactics: &Tactics) -> f32 {
    role_attribute_score(player, player.position, tactics)
        * player.form_factor()
        * player.fitness_factor()
}

/// Rectangular Hungarian assignment for `slots × players` scores. Returns the
/// chosen player column for each slot row, maximising total score.
fn optimal_assignment(scores: &[Vec<f32>]) -> Option<Vec<usize>> {
    let rows = scores.len();
    if rows == 0 {
        return Some(Vec::new());
    }
    let cols = scores[0].len();
    if rows > cols || scores.iter().any(|row| row.len() != cols) {
        return None;
    }
    let n = rows;
    let m = cols;
    let mut u = vec![0.0f64; n + 1];
    let mut v = vec![0.0f64; m + 1];
    let mut p = vec![0usize; m + 1];
    let mut way = vec![0usize; m + 1];
    for i in 1..=n {
        p[0] = i;
        let mut j0 = 0usize;
        let mut minv = vec![f64::INFINITY; m + 1];
        let mut used = vec![false; m + 1];
        loop {
            used[j0] = true;
            let i0 = p[j0];
            let mut delta = f64::INFINITY;
            let mut j1 = 0usize;
            for j in 1..=m {
                if used[j] {
                    continue;
                }
                let cost = -f64::from(scores[i0 - 1][j - 1]);
                let cur = cost - u[i0] - v[j];
                if cur < minv[j] {
                    minv[j] = cur;
                    way[j] = j0;
                }
                if minv[j] < delta {
                    delta = minv[j];
                    j1 = j;
                }
            }
            for j in 0..=m {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }
    let mut assignment = vec![usize::MAX; n];
    for j in 1..=m {
        if p[j] != 0 {
            assignment[p[j] - 1] = j - 1;
        }
    }
    if assignment.iter().any(|column| *column == usize::MAX) {
        return None;
    }
    Some(assignment)
}

fn bench_order_indices(
    players: &[MatchPlayer],
    available: &[usize],
    starters: &HashSet<PlayerId>,
    tactics: &Tactics,
) -> Vec<usize> {
    let mut remaining: Vec<usize> = available
        .iter()
        .copied()
        .filter(|index| !starters.contains(&players[*index].id))
        .collect();
    remaining.sort_by(|first, second| {
        overall_score(&players[*second], tactics)
            .partial_cmp(&overall_score(&players[*first], tactics))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| players[*first].id.cmp(&players[*second].id))
    });
    let mut ordered = Vec::with_capacity(remaining.len());
    let mut pick = |pool: &mut Vec<usize>, group: PositionGroup, count: usize| {
        let mut chosen_positions: Vec<Position> = Vec::new();
        for _ in 0..count {
            let distinct = pool.iter().position(|index| {
                players[*index].position.group() == group
                    && !chosen_positions.contains(&players[*index].position)
            });
            let any = pool
                .iter()
                .position(|index| players[*index].position.group() == group);
            let Some(position) = distinct.or(any) else {
                break;
            };
            let index = pool.remove(position);
            chosen_positions.push(players[index].position);
            ordered.push(index);
        }
    };
    pick(&mut remaining, PositionGroup::Goalkeeper, 1);
    pick(&mut remaining, PositionGroup::Defence, 2);
    pick(&mut remaining, PositionGroup::Midfield, 2);
    pick(&mut remaining, PositionGroup::Attack, 2);
    ordered.extend(remaining);
    ordered
}

/// Balanced bench order for an already selected starting XI: one goalkeeper,
/// then defenders, midfielders, and attackers, followed by the remaining squad.
pub fn balanced_bench_order(
    players: &[MatchPlayer],
    starters: &[PlayerId],
    tactics: &Tactics,
) -> Vec<PlayerId> {
    let starter_set: HashSet<PlayerId> = starters.iter().copied().collect();
    let available: Vec<usize> = (0..players.len()).collect();
    bench_order_indices(players, &available, &starter_set, tactics)
        .into_iter()
        .map(|index| players[index].id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_world;
    use crate::{Formation, Mentality, WorldGenConfig};

    #[test]
    fn marking_changes_slot_weighting_for_defenders_and_midfielders() {
        use crate::attributes::Attributes;
        use crate::match_engine::Marking;

        let mut attributes = Attributes {
            finishing: 10,
            passing: 10,
            dribbling: 10,
            tackling: 10,
            marking: 10,
            crossing: 10,
            goalkeeping: 1,
            decisions: 10,
            composure: 10,
            vision: 10,
            work_rate: 10,
            leadership: 10,
            pace: 10,
            stamina: 10,
            strength: 10,
        };
        let base = MatchPlayer {
            id: 1,
            name: "Test".to_string(),
            position: Position::CentreBack,
            secondary_positions: Vec::new(),
            attributes,
            form: 10,
            morale: 10,
            fitness: 100,
            injury_proneness: 10,
            traits: Vec::new(),
        };
        let zonal = Tactics::default().marking(Marking::Zonal);
        let mixed = Tactics::default();
        let man = Tactics::default().marking(Marking::ManMarking);
        let baseline = role_attribute_score(&base, Position::CentreBack, &mixed);

        attributes.decisions = 20;
        attributes.composure = 20;
        attributes.work_rate = 20;
        let mental_player = MatchPlayer {
            attributes,
            ..base.clone()
        };
        assert!(role_attribute_score(&mental_player, Position::CentreBack, &zonal) > baseline);
        assert!(
            role_attribute_score(&mental_player, Position::CentreBack, &zonal)
                > role_attribute_score(&mental_player, Position::CentreBack, &man)
        );

        let mut attributes = base.attributes;
        attributes.marking = 20;
        attributes.tackling = 20;
        attributes.pace = 20;
        attributes.stamina = 20;
        let physical_player = MatchPlayer {
            attributes,
            ..base.clone()
        };
        assert!(role_attribute_score(&physical_player, Position::CentreBack, &man) > baseline);
        assert!(
            role_attribute_score(&physical_player, Position::CentreBack, &man)
                > role_attribute_score(&physical_player, Position::CentreBack, &zonal)
        );
        assert_eq!(
            role_attribute_score(&base, Position::CentreBack, &mixed),
            baseline
        );
    }

    #[test]
    fn world_squad_produces_a_full_lineup_and_bench() {
        let world = generate_world(&WorldGenConfig::default());
        let club = &world.clubs[0];
        let team = MatchTeam::from_world(&world, club.id, Tactics::default()).expect("team sheet");

        assert_eq!(team.starters.len(), 11);
        assert_eq!(team.players.len(), 22);
        assert_eq!(team.bench().len(), 11);
        assert!(team.starters.iter().all(|id| team.player(*id).is_some()));
        let goalkeeper = team
            .player(team.starters[0])
            .expect("starting keeper exists");
        assert_eq!(goalkeeper.position, Position::Goalkeeper);
    }

    #[test]
    fn uniform_team_can_be_used_without_a_world() {
        let team = MatchTeam::uniform(7, "Test XI", 14, Tactics::default());
        assert_eq!(team.starters.len(), 11);
        assert_eq!(team.bench().len(), 5);
        assert!((team.overall_rating() - 0.70).abs() < 0.05);
        assert_ne!(
            team.players[0].id,
            MatchTeam::uniform(8, "Other XI", 14, Tactics::default()).players[0].id
        );
    }

    #[test]
    fn invalid_lineups_are_rejected() {
        let team = MatchTeam::uniform(1, "Test XI", 10, Tactics::default());
        let error = MatchTeam::new(
            1,
            "Broken XI",
            Tactics::default(),
            team.players.clone(),
            team.starters[..10].to_vec(),
        )
        .expect_err("ten starters must fail");
        assert!(matches!(error, MatchError::InvalidLineup(_)));
    }

    #[test]
    fn auto_pick_prefers_a_natural_fit_over_a_higher_rated_out_of_position_player() {
        let mut world = generate_world(&WorldGenConfig::default());
        let club_id = world.clubs[0].id;
        let club_player_ids: Vec<PlayerId> = world
            .senior_players_of_club(club_id)
            .map(|player| player.id)
            .collect();
        let natural_left_back = *club_player_ids
            .iter()
            .find(|id| {
                world
                    .player(**id)
                    .is_some_and(|player| player.position == Position::LeftBack)
            })
            .expect("generated left-back");
        let high_rated_forward = *club_player_ids
            .iter()
            .find(|id| {
                world.player(**id).is_some_and(|player| {
                    player.position == Position::Striker && player.id != natural_left_back
                })
            })
            .expect("generated forward");
        for player in &mut world.players {
            if player.club_id != Some(club_id) {
                continue;
            }
            let flat = if player.id == natural_left_back {
                13
            } else if player.id == high_rated_forward {
                17
            } else {
                1
            };
            player.attributes = Attributes {
                finishing: flat,
                passing: flat,
                dribbling: flat,
                tackling: flat,
                marking: flat,
                crossing: flat,
                goalkeeping: if player.position == Position::Goalkeeper {
                    13
                } else {
                    flat
                },
                decisions: flat,
                vision: flat,
                composure: flat,
                work_rate: flat,
                leadership: flat,
                pace: flat,
                stamina: flat,
                strength: flat,
            };
            player.secondary_positions = Vec::new();
            player.form = 10;
            player.morale = 10;
            player.fitness = 100;
        }
        let tactics = Tactics::with_formation(Formation::FourFourTwo);
        let team = MatchTeam::from_world(&world, club_id, tactics).expect("auto-pick");
        assert_eq!(
            team.starters[1], natural_left_back,
            "DL slot should prefer the natural fit once the 0.65 unfamiliar penalty applies"
        );
        assert!(team.starters.contains(&high_rated_forward));
    }

    #[test]
    fn role_weighting_adapts_to_tactical_instructions() {
        let mut template_team = MatchTeam::uniform(1, "Technical", 10, Tactics::default());
        let mut technical = template_team.players.remove(5);
        technical.position = Position::CentreMidfielder;
        technical.attributes = Attributes {
            finishing: 8,
            passing: 18,
            dribbling: 10,
            tackling: 8,
            marking: 8,
            crossing: 10,
            goalkeeping: 1,
            decisions: 17,
            vision: 18,
            composure: 15,
            work_rate: 8,
            leadership: 10,
            pace: 7,
            stamina: 10,
            strength: 8,
        };
        let mut physical = technical.clone();
        physical.attributes = Attributes {
            finishing: 10,
            passing: 7,
            dribbling: 12,
            tackling: 10,
            marking: 9,
            crossing: 11,
            goalkeeping: 1,
            decisions: 8,
            vision: 7,
            composure: 10,
            work_rate: 18,
            leadership: 10,
            pace: 18,
            stamina: 18,
            strength: 16,
        };
        let slot = Formation::FourFourTwo.slots()[6];
        let short_low = Tactics::new(
            Formation::FourFourTwo,
            Mentality::Balanced,
            super::super::PassingStyle::Short,
            super::super::Pressing::Low,
        );
        let direct_high = Tactics::new(
            Formation::FourFourTwo,
            Mentality::Balanced,
            super::super::PassingStyle::Direct,
            super::super::Pressing::High,
        );
        assert!(
            selection_score(&technical, slot, &short_low)
                > selection_score(&physical, slot, &short_low)
        );
        assert!(
            selection_score(&physical, slot, &direct_high)
                > selection_score(&technical, slot, &direct_high)
        );
    }
}
