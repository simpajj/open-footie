//! The decoupled match event stream and aggregate stats.
//!
//! The simulation returns data, never prose. A commentary layer, a live ticker,
//! or a database writer can all consume the same `MatchEvent` values without the
//! match maths knowing anything about presentation.

use serde::{Deserialize, Serialize};

use crate::{ClubId, PlayerId};

use super::pressure::{PressureState, PressureTrigger};
use super::zone::Zone;

/// A final score, home first.
pub type Score = (u8, u8);

/// Which team an event belongs to. `FullTime` events have no side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TeamSide {
    Home,
    Away,
}

impl TeamSide {
    pub const fn other(self) -> Self {
        match self {
            Self::Home => Self::Away,
            Self::Away => Self::Home,
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Home => 0,
            Self::Away => 1,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Away => "Away",
        }
    }
}

/// Small machine-readable notes that make an event more than a bare action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatTag {
    /// A pass that directly created a shot.
    KeyPass,
    /// A chance the engine considers clear.
    BigChance,
    /// A fast break against a committed opponent.
    CounterAttack,
    /// A defence-splitting ball.
    ThroughBall,
    /// A direct, long pass.
    LongBall,
    /// A run that beat more than one line.
    SoloRun,
    /// The finish was a header.
    Header,
    /// The chance came from a set piece.
    SetPiece,
    /// The shot came from distance.
    LongRange,
    /// The ball was won from the opponent.
    Interception,
    /// A clean tackle.
    TackleWon,
    /// A misplaced pass or heavy touch.
    Error,
    /// A challenge that stopped the move illegally.
    Foul,
}

/// The reason a card was shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardReason {
    Foul,
    SecondYellow,
    SeriousFoul,
}

impl CardReason {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Foul => "foul",
            Self::SecondYellow => "second yellow",
            Self::SeriousFoul => "serious foul play",
        }
    }
}

/// How badly a player is hurt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InjurySeverity {
    Knock,
    Minor,
    Serious,
}

impl InjurySeverity {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Knock => "knock",
            Self::Minor => "minor injury",
            Self::Serious => "serious injury",
        }
    }
}

/// Common fields carried by every event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EventContext {
    /// Match minute. Kick-off is minute 0, full time is 90.
    pub minute: u8,
    /// Where the ball was when the event happened.
    pub zone: Zone,
    /// The side performing or owning the action. `None` for match-wide events.
    pub side: Option<TeamSide>,
    pub tags: Vec<StatTag>,
}

impl EventContext {
    pub fn new(minute: u8, zone: Zone, side: Option<TeamSide>) -> Self {
        Self {
            minute,
            zone,
            side,
            tags: Vec::new(),
        }
    }

    pub fn with_tags(mut self, tags: Vec<StatTag>) -> Self {
        self.tags = tags;
        self
    }
}

/// Everything interesting that can happen in a match.
///
/// Actor references are ids, not names. The same stream can feed a text
/// commentary renderer, a 2D view, or a statistics database.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MatchEvent {
    KickOff {
        ctx: EventContext,
    },
    HighlightStart {
        ctx: EventContext,
    },
    Pass {
        ctx: EventContext,
        from: PlayerId,
        to: PlayerId,
        completed: bool,
        /// Present when the pass was cut out, or illegally stopped, by an opponent.
        interceptor: Option<PlayerId>,
    },
    Dribble {
        ctx: EventContext,
        player: PlayerId,
        completed: bool,
        /// Present when the run was stopped by an opponent.
        tackler: Option<PlayerId>,
    },
    ShotOnTarget {
        ctx: EventContext,
        shooter: PlayerId,
        xg: f32,
    },
    ShotOffTarget {
        ctx: EventContext,
        shooter: PlayerId,
        xg: f32,
    },
    Save {
        ctx: EventContext,
        keeper: PlayerId,
        shooter: PlayerId,
        xg: f32,
    },
    Goal {
        ctx: EventContext,
        scorer: PlayerId,
        assist: Option<PlayerId>,
        score: Score,
        xg: f32,
    },
    Woodwork {
        ctx: EventContext,
        shooter: PlayerId,
        xg: f32,
    },
    YellowCard {
        ctx: EventContext,
        player: PlayerId,
        reason: CardReason,
    },
    RedCard {
        ctx: EventContext,
        player: PlayerId,
        reason: CardReason,
    },
    Injury {
        ctx: EventContext,
        player: PlayerId,
        severity: InjurySeverity,
    },
    Substitution {
        ctx: EventContext,
        player_off: PlayerId,
        player_on: PlayerId,
    },
    FullTime {
        ctx: EventContext,
        home_goals: u8,
        away_goals: u8,
    },
    /// A player crossed into `Rattled` or `Locked In` after a dramatic swing.
    PressureShift {
        ctx: EventContext,
        player: PlayerId,
        state: PressureState,
        trigger: PressureTrigger,
    },
}

impl MatchEvent {
    pub fn ctx(&self) -> &EventContext {
        match self {
            Self::KickOff { ctx }
            | Self::HighlightStart { ctx }
            | Self::Pass { ctx, .. }
            | Self::Dribble { ctx, .. }
            | Self::ShotOnTarget { ctx, .. }
            | Self::ShotOffTarget { ctx, .. }
            | Self::Save { ctx, .. }
            | Self::Goal { ctx, .. }
            | Self::Woodwork { ctx, .. }
            | Self::YellowCard { ctx, .. }
            | Self::RedCard { ctx, .. }
            | Self::Injury { ctx, .. }
            | Self::Substitution { ctx, .. }
            | Self::FullTime { ctx, .. }
            | Self::PressureShift { ctx, .. } => ctx,
        }
    }

    pub fn minute(&self) -> u8 {
        self.ctx().minute
    }

    pub fn zone(&self) -> Zone {
        self.ctx().zone
    }

    pub fn side(&self) -> Option<TeamSide> {
        self.ctx().side
    }

    pub fn tags(&self) -> &[StatTag] {
        &self.ctx().tags
    }

    /// The primary player involved, if any.
    pub fn actor(&self) -> Option<PlayerId> {
        match self {
            Self::Pass { from, .. } => Some(*from),
            Self::Dribble { player, .. }
            | Self::ShotOnTarget {
                shooter: player, ..
            }
            | Self::ShotOffTarget {
                shooter: player, ..
            }
            | Self::Woodwork {
                shooter: player, ..
            } => Some(*player),
            Self::Save { keeper, .. } => Some(*keeper),
            Self::Goal { scorer, .. } => Some(*scorer),
            Self::YellowCard { player, .. }
            | Self::RedCard { player, .. }
            | Self::Injury { player, .. } => Some(*player),
            Self::PressureShift { player, .. } => Some(*player),
            Self::Substitution { player_off, .. } => Some(*player_off),
            Self::KickOff { .. } | Self::HighlightStart { .. } | Self::FullTime { .. } => None,
        }
    }

    pub const fn kind(&self) -> &'static str {
        match self {
            Self::KickOff { .. } => "kick_off",
            Self::HighlightStart { .. } => "highlight_start",
            Self::Pass { .. } => "pass",
            Self::Dribble { .. } => "dribble",
            Self::ShotOnTarget { .. } => "shot_on_target",
            Self::ShotOffTarget { .. } => "shot_off_target",
            Self::Save { .. } => "save",
            Self::Goal { .. } => "goal",
            Self::Woodwork { .. } => "woodwork",
            Self::YellowCard { .. } => "yellow_card",
            Self::RedCard { .. } => "red_card",
            Self::Injury { .. } => "injury",
            Self::Substitution { .. } => "substitution",
            Self::FullTime { .. } => "full_time",
            Self::PressureShift { .. } => "pressure_shift",
        }
    }
}

/// Per-team aggregate statistics for one match.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TeamMatchStats {
    pub goals: u8,
    pub shots: u16,
    pub shots_on_target: u16,
    pub woodwork: u16,
    pub xg: f32,
    pub saves: u16,
    pub passes: u16,
    pub passes_completed: u16,
    pub dribbles: u16,
    pub dribbles_completed: u16,
    pub tackles_won: u16,
    pub interceptions: u16,
    pub fouls: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
    pub injuries: u16,
    pub substitutions: u16,
    /// Minutes in which this side had the ball.
    pub possession_ticks: u16,
    /// Average remaining stamina of the players on the pitch when the report was taken.
    pub average_stamina_end: f32,
}

impl TeamMatchStats {
    pub fn pass_completion_percent(&self) -> f32 {
        if self.passes == 0 {
            0.0
        } else {
            100.0 * f32::from(self.passes_completed) / f32::from(self.passes)
        }
    }

    pub fn on_target_percent(&self) -> f32 {
        if self.shots == 0 {
            0.0
        } else {
            100.0 * f32::from(self.shots_on_target) / f32::from(self.shots)
        }
    }
}

/// Both teams' statistics.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MatchStats {
    pub home: TeamMatchStats,
    pub away: TeamMatchStats,
}

impl MatchStats {
    pub fn side(&self, side: TeamSide) -> &TeamMatchStats {
        match side {
            TeamSide::Home => &self.home,
            TeamSide::Away => &self.away,
        }
    }

    pub fn side_mut(&mut self, side: TeamSide) -> &mut TeamMatchStats {
        match side {
            TeamSide::Home => &mut self.home,
            TeamSide::Away => &mut self.away,
        }
    }

    /// Home possession percentage across completed minutes.
    pub fn home_possession_percent(&self) -> f32 {
        let total = self.home.possession_ticks + self.away.possession_ticks;
        if total == 0 {
            50.0
        } else {
            100.0 * f32::from(self.home.possession_ticks) / f32::from(total)
        }
    }
}

/// One penalty in a shootout, kept for a compact match-report summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShootoutKick {
    pub side: TeamSide,
    pub taker: PlayerId,
    pub scored: bool,
}

/// The outcome of one penalty in the structured shootout detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PenaltyKickOutcome {
    Goal,
    Saved,
    Woodwork,
    Missed,
}

/// One penalty kick with presentation-ready names and running score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PenaltyKickEvent {
    pub round: u8,
    pub side: TeamSide,
    pub kicker_name: String,
    pub keeper_name: String,
    pub outcome: PenaltyKickOutcome,
    pub perk_proc: Option<String>,
    pub home_score_after: u8,
    pub away_score_after: u8,
    pub is_sudden_death: bool,
}

/// Structured kick-by-kick shootout detail used by the Casino arena.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PenaltyShootoutDetail {
    pub home_penalties: u8,
    pub away_penalties: u8,
    pub winner: TeamSide,
    pub sudden_death: bool,
    pub kicks: Vec<PenaltyKickEvent>,
}

/// The result of a knockout penalty shootout.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShootoutResult {
    pub home_penalties: u8,
    pub away_penalties: u8,
    pub winner: TeamSide,
    pub sudden_death: bool,
    pub kicks: Vec<ShootoutKick>,
    /// Detailed kick sequence. Populated for Casino shootouts; omitted from
    /// standard Career Mode JSON to keep its output byte-for-byte stable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<PenaltyShootoutDetail>,
}

impl ShootoutResult {
    pub fn scoreline(&self) -> String {
        format!(
            "{}-{} on penalties",
            self.home_penalties, self.away_penalties
        )
    }
}

/// A complete or partial match snapshot produced by the engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchReport {
    pub seed: u64,
    pub home_club_id: ClubId,
    pub away_club_id: ClubId,
    pub home_name: String,
    pub away_name: String,
    pub home_goals: u8,
    pub away_goals: u8,
    pub minute: u8,
    pub finished: bool,
    pub events: Vec<MatchEvent>,
    pub stats: MatchStats,
    #[serde(default)]
    pub extra_time: bool,
    #[serde(default)]
    pub shootout: Option<ShootoutResult>,
}

impl MatchReport {
    pub fn score(&self) -> Score {
        (self.home_goals, self.away_goals)
    }

    pub fn is_draw(&self) -> bool {
        self.home_goals == self.away_goals
    }

    pub fn winner(&self) -> Option<TeamSide> {
        if let Some(shootout) = &self.shootout {
            return Some(shootout.winner);
        }
        if self.home_goals > self.away_goals {
            Some(TeamSide::Home)
        } else if self.away_goals > self.home_goals {
            Some(TeamSide::Away)
        } else {
            None
        }
    }

    pub fn total_goals(&self) -> u8 {
        self.home_goals + self.away_goals
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_accessors_expose_common_fields() {
        let event = MatchEvent::Goal {
            ctx: EventContext::new(37, Zone::new(4, 1).expect("valid"), Some(TeamSide::Away))
                .with_tags(vec![StatTag::BigChance]),
            scorer: 10,
            assist: Some(9),
            score: (1, 2),
            xg: 0.31,
        };
        assert_eq!(event.minute(), 37);
        assert_eq!(event.side(), Some(TeamSide::Away));
        assert_eq!(event.kind(), "goal");
        assert_eq!(event.actor(), Some(10));
        assert_eq!(event.tags(), &[StatTag::BigChance]);
    }

    #[test]
    fn score_helpers_follow_the_result() {
        let mut report = MatchReport {
            seed: 1,
            home_club_id: 1,
            away_club_id: 2,
            home_name: "Home".to_string(),
            away_name: "Away".to_string(),
            home_goals: 3,
            away_goals: 1,
            minute: 90,
            finished: true,
            events: Vec::new(),
            stats: MatchStats::default(),
            extra_time: false,
            shootout: None,
        };
        assert_eq!(report.score(), (3, 1));
        assert_eq!(report.winner(), Some(TeamSide::Home));
        report.away_goals = 3;
        assert!(report.is_draw());
        assert_eq!(report.winner(), None);
    }
}
