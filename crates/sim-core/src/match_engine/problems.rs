//! Structured touchline diagnostics derived from live match state.
//!
//! The analyzer is read-only: it inspects the session's current team state and
//! recent event history without consuming RNG or changing simulation state.

use serde::{Deserialize, Serialize};

use crate::PlayerId;

/// The five tactical problems the touchline can diagnose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchProblemKind {
    ExposedFlank,
    PressBeingBypassed,
    MidfieldOverrun,
    FatigueCliff,
    RedCardRisk,
}

impl PitchProblemKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::ExposedFlank => "exposed_flank",
            Self::PressBeingBypassed => "press_being_bypassed",
            Self::MidfieldOverrun => "midfield_overrun",
            Self::FatigueCliff => "fatigue_cliff",
            Self::RedCardRisk => "red_card_risk",
        }
    }
}

/// How urgent a pitch problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PitchProblemSeverity {
    Warning,
    Critical,
}

impl PitchProblemSeverity {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Critical => "critical",
        }
    }
}

/// One active, actionable problem on the pitch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitchProblem {
    pub kind: PitchProblemKind,
    pub severity: PitchProblemSeverity,
    pub headline: String,
    pub detail: String,
    pub involved_player_ids: Vec<PlayerId>,
    /// The real football tool that answers the problem, never a magic button.
    pub suggested_lever: String,
}
