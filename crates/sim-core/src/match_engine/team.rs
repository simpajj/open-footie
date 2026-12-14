//! From a world squad to a match-day team sheet.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position};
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
    pub attributes: Attributes,
    /// 1–20, 10 is average.
    pub form: u8,
    /// 1–20.
    pub morale: u8,
    /// 0–100 at kick-off.
    pub fitness: u8,
    /// 1–20. High values mean more knocks.
    pub injury_proneness: u8,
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
}

impl MatchTeam {
    /// Build a match team from a club in a generated or imported world.
    ///
    /// Selection is greedy: each formation slot takes the best available player
    /// by natural-position fit and ability. The remaining squad becomes the
    /// bench, so substitutions do not need a second data source.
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
                attributes: player.attributes,
                form: player.form,
                morale: player.morale,
                fitness: player.fitness,
                injury_proneness: player.hidden.injury_proneness,
            })
            .collect();

        if players.len() < 11 {
            return Err(MatchError::NotEnoughPlayers {
                club_id,
                found: players.len(),
            });
        }

        let mut available: Vec<usize> = (0..players.len()).collect();
        let mut starters = Vec::with_capacity(11);

        for slot in tactics.formation.slots() {
            let best = available
                .iter()
                .copied()
                .filter(|index| !unavailable.contains(&players[*index].id))
                .filter(|index| slot.positional_fit(players[*index].position) > 0.0)
                .max_by(|first, second| {
                    selection_score(&players[*first], *slot)
                        .partial_cmp(&selection_score(&players[*second], *slot))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });

            let Some(best) = best else {
                return Err(MatchError::InvalidLineup(format!(
                    "no {} available for a {} slot",
                    slot.position.label(),
                    tactics.formation.code()
                )));
            };

            available.retain(|index| *index != best);
            starters.push(players[best].id);
        }

        Self::new(club_id, club.name.clone(), tactics, players, starters)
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
                attributes,
                form: 10,
                morale: 14,
                fitness: 100,
                injury_proneness: 10,
            });
            starters.push(id);
        }

        for index in 0..5 {
            let id = synthetic_player_id(club_id, 11 + index);
            players.push(MatchPlayer {
                id,
                name: format!("{name} #{}", 12 + index),
                position: MatchPlayer::extra_bench_position(index),
                attributes,
                form: 10,
                morale: 14,
                fitness: 100,
                injury_proneness: 10,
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

fn selection_score(player: &MatchPlayer, slot: FormationSlot) -> f32 {
    let fit = slot.positional_fit(player.position);
    if fit <= 0.0 {
        return 0.0;
    }
    (0.40 + 0.60 * player.ability()) * fit * player.form_factor() * player.fitness_factor()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_world;
    use crate::WorldGenConfig;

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
}
