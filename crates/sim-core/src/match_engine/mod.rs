//! Zone-and-tick match simulation.
//!
//! The engine turns two team sheets and a seed into a deterministic stream of
//! [`MatchEvent`] values. It owns no presentation strings and no persistence:
//!
//! - [`MatchSession`] advances one minute at a time, so a UI can pause at any
//!   minute, change tactics, make substitutions, and resume from the same RNG.
//! - [`simulate_match`] is the fire-and-forget form used by the season soak.
//! - [`season_soak`] runs a whole league in parallel with `rayon`.
//! - [`Commentary`] is an optional presentation layer that turns events into
//!   English after the simulation has already finished.

use std::fmt;

mod commentary;
mod event;
mod pressure;
mod problems;
mod sim;
mod soak;
mod tactics;
mod team;
mod zone;

pub use commentary::Commentary;
pub use event::{
    CardReason, EventContext, InjurySeverity, MatchEvent, MatchReport, MatchStats,
    PenaltyKickEvent, PenaltyKickOutcome, PenaltyShootoutDetail, Score, ShootoutKick,
    ShootoutResult, StatTag, TeamMatchStats, TeamSide,
};
pub use pressure::{PressureState, PressureTrigger};
pub use problems::{PitchProblem, PitchProblemKind, PitchProblemSeverity};
pub use sim::{
    simulate_match, simulate_match_with_auto_subs, MatchConfig, MatchPlayerState, MatchSession,
};
pub use soak::{
    season_soak, PositionalGoalShare, ScorerTally, SeasonSoakReport, ShotRoleShare,
    TacticalMatrixReport,
};
pub use tactics::{
    Formation, FormationLine, FormationSlot, Marking, Mentality, PassingStyle, Pressing, Tactics,
};
pub use team::{balanced_bench_order, role_attribute_score, MatchPlayer, MatchTeam};
pub use zone::{Zone, LENGTH_ZONES, WIDTH_LANES};

/// Errors raised while building or running a match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatchError {
    UnknownClub {
        club_id: crate::ClubId,
    },
    UnknownLeague {
        league_id: crate::LeagueId,
    },
    NoFixtures {
        league_id: crate::LeagueId,
    },
    NotEnoughPlayers {
        club_id: crate::ClubId,
        found: usize,
    },
    InvalidLineup(String),
    UnknownPlayer {
        player_id: crate::PlayerId,
    },
    PlayerNotInLineup(crate::PlayerId),
    PlayerNotOnBench(crate::PlayerId),
    NoSubstitutionsRemaining,
    MatchFinished,
    Paused,
}

impl fmt::Display for MatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownClub { club_id } => write!(f, "club {club_id} does not exist"),
            Self::UnknownLeague { league_id } => {
                write!(f, "league {league_id} does not exist")
            }
            Self::NoFixtures { league_id } => {
                write!(f, "league {league_id} has no fixtures")
            }
            Self::NotEnoughPlayers { club_id, found } => write!(
                f,
                "club {club_id} has {found} players; a match needs at least 11"
            ),
            Self::InvalidLineup(message) => write!(f, "invalid lineup: {message}"),
            Self::UnknownPlayer { player_id } => {
                write!(f, "player {player_id} is not in the squad")
            }
            Self::PlayerNotInLineup(player_id) => {
                write!(f, "player {player_id} is not on the pitch")
            }
            Self::PlayerNotOnBench(player_id) => {
                write!(f, "player {player_id} is not available on the bench")
            }
            Self::NoSubstitutionsRemaining => write!(f, "no substitutions remain"),
            Self::MatchFinished => write!(f, "the match has already finished"),
            Self::Paused => write!(f, "the session is paused; resume before advancing"),
        }
    }
}

impl std::error::Error for MatchError {}
