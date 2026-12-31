//! Club identity, tactical style measurement, and transparent player fit.
//!
//! Identity is deliberately descriptive, not a hidden modifier: a club chooses
//! a preset (or custom axes), the match engine stays untouched, and the career
//! measures how closely the actual pitch style follows the intended map. Every
//! number can be traced back to tactics, match statistics, and squad age.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position, PositionGroup};
use crate::match_engine::{
    Formation, Marking, Mentality, PassingStyle, Pressing, Tactics, TeamMatchStats,
};
use crate::world::{ClubId, NationId, Player, World};

/// The six coherent club styles plus the custom bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityPreset {
    FullPitchDomination,
    VerticalGegenpress,
    ControlledPossession,
    AbsorbAndAmbush,
    RelentlessAttack,
    PragmaticGrind,
    Custom,
}

impl IdentityPreset {
    /// The six modelled presets, in picker order.
    pub const ALL: [Self; 6] = [
        Self::FullPitchDomination,
        Self::VerticalGegenpress,
        Self::ControlledPossession,
        Self::AbsorbAndAmbush,
        Self::RelentlessAttack,
        Self::PragmaticGrind,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::FullPitchDomination => "Full-Pitch Domination",
            Self::VerticalGegenpress => "Vertical Gegenpress",
            Self::ControlledPossession => "Controlled Possession",
            Self::AbsorbAndAmbush => "Absorb & Ambush",
            Self::RelentlessAttack => "Relentless Attack",
            Self::PragmaticGrind => "Pragmatic Grind",
            Self::Custom => "Custom",
        }
    }

    /// One clear line describing what the side does with the ball.
    pub const fn in_possession(self) -> &'static str {
        match self {
            Self::FullPitchDomination => {
                "Short passing and territorial control, squeezing the pitch high."
            }
            Self::VerticalGegenpress => {
                "Direct, vertical balls in behind at speed before the defence resets."
            }
            Self::ControlledPossession => {
                "Short passing, patient circulation, and deliberate control of the rhythm."
            }
            Self::AbsorbAndAmbush => {
                "Direct counter-attacks into space once the opposition commits."
            }
            Self::RelentlessAttack => {
                "Fast, forward-first attacks with numbers committed to the box."
            }
            Self::PragmaticGrind => {
                "Mixed passing, measured tempo, and low-risk progress up the pitch."
            }
            Self::Custom => "Bespoke in-possession balance set by the manager.",
        }
    }

    /// One clear line describing what the side does without the ball.
    pub const fn out_of_possession(self) -> &'static str {
        match self {
            Self::FullPitchDomination => {
                "Aggressive high press, winning the ball back in the final third."
            }
            Self::VerticalGegenpress => {
                "Relentless high press, hunting turnovers immediately after losing the ball."
            }
            Self::ControlledPossession => {
                "Compact mid-block, staying patient and protecting central spaces."
            }
            Self::AbsorbAndAmbush => {
                "Deep compact block that absorbs pressure before springing forward."
            }
            Self::RelentlessAttack => "Front-foot high press with an aggressive defensive line.",
            Self::PragmaticGrind => {
                "Disciplined balanced block, keeping shape over chasing the ball."
            }
            Self::Custom => "Bespoke out-of-possession balance set by the manager.",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::FullPitchDomination => "full_pitch_domination",
            Self::VerticalGegenpress => "vertical_gegenpress",
            Self::ControlledPossession => "controlled_possession",
            Self::AbsorbAndAmbush => "absorb_and_ambush",
            Self::RelentlessAttack => "relentless_attack",
            Self::PragmaticGrind => "pragmatic_grind",
            Self::Custom => "custom",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "full_pitch_domination" => Some(Self::FullPitchDomination),
            "vertical_gegenpress" => Some(Self::VerticalGegenpress),
            "controlled_possession" => Some(Self::ControlledPossession),
            "absorb_and_ambush" => Some(Self::AbsorbAndAmbush),
            "relentless_attack" => Some(Self::RelentlessAttack),
            "pragmatic_grind" => Some(Self::PragmaticGrind),
            "custom" => Some(Self::Custom),
            _ => None,
        }
    }

    /// Target style map for a modelled preset. Custom starts from a neutral map.
    ///
    /// These targets are calibrated against the match engine's observed output
    /// ranges for each preset's representative tactics rather than an abstract
    /// 0–100 continuum. For example, direct high-tempo sides naturally sit in
    /// the low-40s for possession, so Relentless Attack asks for 45 rather than
    /// an impossible 60.
    pub const fn axes(self) -> TacticalAxes {
        match self {
            Self::FullPitchDomination => TacticalAxes {
                possession: 69,
                pressing: 60,
                tempo: 50,
                attacking_risk: 52,
            },
            Self::VerticalGegenpress => TacticalAxes {
                possession: 38,
                pressing: 79,
                tempo: 72,
                attacking_risk: 78,
            },
            Self::ControlledPossession => TacticalAxes {
                possession: 65,
                pressing: 26,
                tempo: 32,
                attacking_risk: 28,
            },
            Self::AbsorbAndAmbush => TacticalAxes {
                possession: 36,
                pressing: 36,
                tempo: 45,
                attacking_risk: 41,
            },
            Self::RelentlessAttack => TacticalAxes {
                possession: 45,
                pressing: 75,
                tempo: 72,
                attacking_risk: 72,
            },
            Self::PragmaticGrind => TacticalAxes {
                possession: 52,
                pressing: 46,
                tempo: 50,
                attacking_risk: 46,
            },
            Self::Custom => TacticalAxes::balanced(),
        }
    }

    /// The marking scheme that best expresses this preset. The six modelled
    /// presets split evenly across the three marking styles (2 / 2 / 2).
    pub const fn preferred_marking(self) -> Marking {
        match self {
            Self::ControlledPossession | Self::AbsorbAndAmbush => Marking::Zonal,
            Self::FullPitchDomination | Self::PragmaticGrind => Marking::Mixed,
            Self::VerticalGegenpress | Self::RelentlessAttack => Marking::ManMarking,
            Self::Custom => Marking::Mixed,
        }
    }

    /// Representative tactics used by tests and style previews.
    pub const fn representative_tactics(self, formation: Formation) -> Tactics {
        let (mentality, passing, pressing) = match self {
            Self::FullPitchDomination => {
                (Mentality::Attacking, PassingStyle::Short, Pressing::High)
            }
            Self::VerticalGegenpress => {
                (Mentality::Attacking, PassingStyle::Direct, Pressing::High)
            }
            Self::ControlledPossession => (Mentality::Balanced, PassingStyle::Short, Pressing::Low),
            Self::AbsorbAndAmbush => (Mentality::Defensive, PassingStyle::Direct, Pressing::Low),
            Self::RelentlessAttack => (Mentality::Overload, PassingStyle::Mixed, Pressing::High),
            Self::PragmaticGrind => (Mentality::Balanced, PassingStyle::Mixed, Pressing::Normal),
            Self::Custom => (Mentality::Balanced, PassingStyle::Mixed, Pressing::Normal),
        };
        Tactics::new(formation, mentality, passing, pressing).marking(self.preferred_marking())
    }
}

/// Deterministic matchday instructions for an AI club from its identity.
///
/// The preset (or custom axes) owns passing and pressing. A small mentality
/// nudge for a heavy favourite or underdog changes the tempo of the approach
/// without erasing the club's style. `reputation_edge` is the club's reputation
/// minus its opponent's; a value of zero leaves the core mentality untouched.
pub fn ai_tactics_for_identity(
    identity: &ClubIdentity,
    formation: Formation,
    reputation_edge: i8,
) -> Tactics {
    let (mentality, passing, pressing, marking) = match identity.preset {
        IdentityPreset::FullPitchDomination => (
            Mentality::Attacking,
            PassingStyle::Short,
            Pressing::High,
            IdentityPreset::FullPitchDomination.preferred_marking(),
        ),
        IdentityPreset::VerticalGegenpress => (
            Mentality::Attacking,
            PassingStyle::Direct,
            Pressing::High,
            IdentityPreset::VerticalGegenpress.preferred_marking(),
        ),
        IdentityPreset::ControlledPossession => (
            Mentality::Balanced,
            PassingStyle::Short,
            Pressing::Normal,
            IdentityPreset::ControlledPossession.preferred_marking(),
        ),
        IdentityPreset::AbsorbAndAmbush => (
            Mentality::Defensive,
            PassingStyle::Direct,
            Pressing::Low,
            IdentityPreset::AbsorbAndAmbush.preferred_marking(),
        ),
        IdentityPreset::RelentlessAttack => (
            Mentality::Attacking,
            PassingStyle::Mixed,
            Pressing::High,
            IdentityPreset::RelentlessAttack.preferred_marking(),
        ),
        IdentityPreset::PragmaticGrind => (
            Mentality::Balanced,
            PassingStyle::Mixed,
            Pressing::Normal,
            IdentityPreset::PragmaticGrind.preferred_marking(),
        ),
        IdentityPreset::Custom => custom_identity_matchday(identity.axes),
    };
    let mentality = if reputation_edge >= 5 {
        shift_mentality(mentality, 1)
    } else if reputation_edge <= -5 {
        shift_mentality(mentality, -1)
    } else {
        mentality
    };
    Tactics::new(formation, mentality, passing, pressing).marking(marking)
}

fn custom_identity_marking(axes: TacticalAxes) -> Marking {
    if axes.pressing >= 65 || (axes.tempo >= 70 && axes.attacking_risk >= 68) {
        Marking::ManMarking
    } else if axes.possession >= 62 || (axes.pressing <= 38 && axes.attacking_risk <= 42) {
        Marking::Zonal
    } else {
        Marking::Mixed
    }
}

fn custom_identity_matchday(axes: TacticalAxes) -> (Mentality, PassingStyle, Pressing, Marking) {
    let passing = if axes.possession >= 62 {
        PassingStyle::Short
    } else if axes.possession <= 42 || axes.tempo >= 70 {
        PassingStyle::Direct
    } else {
        PassingStyle::Mixed
    };
    let pressing = if axes.pressing >= 65 {
        Pressing::High
    } else if axes.pressing <= 38 {
        Pressing::Low
    } else {
        Pressing::Normal
    };
    let mentality = if axes.attacking_risk >= 78 || (axes.attacking_risk >= 58 && axes.tempo >= 68)
    {
        Mentality::Overload
    } else if axes.attacking_risk >= 55 || (axes.attacking_risk >= 48 && axes.tempo >= 65) {
        Mentality::Attacking
    } else if axes.attacking_risk <= 35 {
        Mentality::Defensive
    } else {
        Mentality::Balanced
    };
    (mentality, passing, pressing, custom_identity_marking(axes))
}

fn shift_mentality(mentality: Mentality, step: i8) -> Mentality {
    let index = match mentality {
        Mentality::Defensive => 0,
        Mentality::Balanced => 1,
        Mentality::Attacking => 2,
        Mentality::Overload => 3,
    };
    let shifted = (index + step).clamp(0, 3);
    match shifted {
        0 => Mentality::Defensive,
        1 => Mentality::Balanced,
        2 => Mentality::Attacking,
        _ => Mentality::Overload,
    }
}

/// The four tactical axes on a 0–100 scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TacticalAxes {
    /// Direct/transitional (0) -> territorial control (100).
    pub possession: u8,
    /// Deep compact block (0) -> aggressive high press (100).
    pub pressing: u8,
    /// Patient/structured (0) -> relentless/vertical (100).
    pub tempo: u8,
    /// Measured/pragmatic (0) -> front-foot/aggressive (100).
    pub attacking_risk: u8,
}

impl Default for TacticalAxes {
    fn default() -> Self {
        Self::balanced()
    }
}

impl TacticalAxes {
    pub const fn new(possession: u8, pressing: u8, tempo: u8, attacking_risk: u8) -> Self {
        Self {
            possession,
            pressing,
            tempo,
            attacking_risk,
        }
    }

    pub const fn balanced() -> Self {
        Self::new(50, 50, 50, 50)
    }

    pub fn clamped(self) -> Self {
        Self::new(
            self.possession.min(100),
            self.pressing.min(100),
            self.tempo.min(100),
            self.attacking_risk.min(100),
        )
    }

    pub fn is_valid(self) -> bool {
        self.possession <= 100
            && self.pressing <= 100
            && self.tempo <= 100
            && self.attacking_risk <= 100
    }

    pub fn values(self) -> [u8; 4] {
        [
            self.possession,
            self.pressing,
            self.tempo,
            self.attacking_risk,
        ]
    }

    /// 100 means every axis matches exactly; 0 means maximal mismatch.
    ///
    /// The penalty scales with both the average deviation and the worst single
    /// axis gap, so two clearly off-target axes land around 65–75 rather than
    /// hiding behind two on-target axes.
    pub fn alignment_score(self, target: Self) -> u8 {
        let gaps = [
            self.possession.abs_diff(target.possession) as f32,
            self.pressing.abs_diff(target.pressing) as f32,
            self.tempo.abs_diff(target.tempo) as f32,
            self.attacking_risk.abs_diff(target.attacking_risk) as f32,
        ];
        let average = gaps.iter().sum::<f32>() / gaps.len() as f32;
        let worst = gaps.iter().copied().fold(0.0f32, f32::max);
        let penalty = average * 1.55 + worst * 0.25;
        (100.0 - penalty).round().clamp(0.0, 100.0) as u8
    }

    pub fn largest_gap(self, target: Self) -> (IdentityAxis, u8) {
        let gaps = [
            (
                IdentityAxis::Possession,
                self.possession.abs_diff(target.possession),
            ),
            (
                IdentityAxis::Pressing,
                self.pressing.abs_diff(target.pressing),
            ),
            (IdentityAxis::Tempo, self.tempo.abs_diff(target.tempo)),
            (
                IdentityAxis::AttackingRisk,
                self.attacking_risk.abs_diff(target.attacking_risk),
            ),
        ];
        gaps.into_iter()
            .max_by_key(|(axis, gap)| (*gap, 3 - axis.index()))
            .unwrap_or((IdentityAxis::Possession, 0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityAxis {
    Possession,
    Pressing,
    Tempo,
    AttackingRisk,
}

impl IdentityAxis {
    pub const ALL: [Self; 4] = [
        Self::Possession,
        Self::Pressing,
        Self::Tempo,
        Self::AttackingRisk,
    ];

    pub const fn index(self) -> u8 {
        match self {
            Self::Possession => 0,
            Self::Pressing => 1,
            Self::Tempo => 2,
            Self::AttackingRisk => 3,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Possession => "Possession",
            Self::Pressing => "Pressing",
            Self::Tempo => "Tempo",
            Self::AttackingRisk => "Attacking risk",
        }
    }

    pub const fn left_label(self) -> &'static str {
        match self {
            Self::Possession => "Direct / transitional",
            Self::Pressing => "Deep compact block",
            Self::Tempo => "Patient / structured",
            Self::AttackingRisk => "Measured / pragmatic",
        }
    }

    pub const fn right_label(self) -> &'static str {
        match self {
            Self::Possession => "Territorial control",
            Self::Pressing => "Aggressive high press",
            Self::Tempo => "Relentless / vertical",
            Self::AttackingRisk => "Front-foot / aggressive",
        }
    }

    pub fn value(self, axes: TacticalAxes) -> u8 {
        match self {
            Self::Possession => axes.possession,
            Self::Pressing => axes.pressing,
            Self::Tempo => axes.tempo,
            Self::AttackingRisk => axes.attacking_risk,
        }
    }
}

/// The long-term squad-building ethos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SquadEthos {
    YouthFirst,
    BalancedCore,
    WinNow,
}

impl SquadEthos {
    pub const ALL: [Self; 3] = [Self::YouthFirst, Self::BalancedCore, Self::WinNow];

    pub const fn label(self) -> &'static str {
        match self {
            Self::YouthFirst => "Youth First",
            Self::BalancedCore => "Balanced Core",
            Self::WinNow => "Win Now",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::YouthFirst => {
                "Prioritise U23 minutes and academy development over short-term results."
            }
            Self::BalancedCore => {
                "Blend experience with a steady stream of young first-team minutes."
            }
            Self::WinNow => "Lean on proven peak-age players to chase results immediately.",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::YouthFirst => "youth_first",
            Self::BalancedCore => "balanced_core",
            Self::WinNow => "win_now",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "youth_first" => Some(Self::YouthFirst),
            "balanced_core" => Some(Self::BalancedCore),
            "win_now" => Some(Self::WinNow),
            _ => None,
        }
    }
}

/// A club's intended style and squad-building identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClubIdentity {
    pub preset: IdentityPreset,
    pub axes: TacticalAxes,
    pub squad_ethos: SquadEthos,
}

impl Default for ClubIdentity {
    fn default() -> Self {
        Self::from_preset(IdentityPreset::PragmaticGrind, SquadEthos::BalancedCore)
    }
}

impl ClubIdentity {
    pub fn new(preset: IdentityPreset, axes: TacticalAxes, squad_ethos: SquadEthos) -> Self {
        Self {
            preset,
            axes: axes.clamped(),
            squad_ethos,
        }
    }

    pub fn from_preset(preset: IdentityPreset, squad_ethos: SquadEthos) -> Self {
        Self {
            preset,
            axes: preset.axes(),
            squad_ethos,
        }
    }

    /// Preset changes refresh the axes unless the manager explicitly chose Custom.
    pub fn with_preset(
        mut self,
        preset: IdentityPreset,
        custom_axes: Option<TacticalAxes>,
    ) -> Self {
        self.preset = preset;
        self.axes = match (preset, custom_axes) {
            (IdentityPreset::Custom, Some(axes)) => axes.clamped(),
            _ => preset.axes(),
        };
        self
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.axes.is_valid() {
            return Err("identity axes must be between 0 and 100".to_string());
        }
        Ok(())
    }

    /// The marking style that fits this identity. Custom identities derive it
    /// from their chosen axes; modelled presets use their fixed mapping.
    pub fn preferred_marking(&self) -> Marking {
        if self.preset == IdentityPreset::Custom {
            custom_identity_marking(self.axes)
        } else {
            self.preset.preferred_marking()
        }
    }

    pub fn adjacent_axis(&self, profile: &ActualStyleProfile) -> Option<(IdentityAxis, u8, u8)> {
        if profile.matches == 0 {
            return None;
        }
        let (axis, _gap) = profile.axes.largest_gap(self.axes);
        Some((axis, axis.value(profile.axes), axis.value(self.axes)))
    }
}

/// Concise structured tags for a single-match identity pulse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityTag {
    PossessionOnTarget,
    PossessionTooLow,
    PossessionTooHigh,
    PressingHigh,
    PressingLow,
    PressingOnTarget,
    PressingTooLow,
    PressingTooHigh,
    TempoOnTarget,
    TempoTooSlow,
    TempoTooFast,
    RiskOnTarget,
    RiskTooLow,
    RiskTooHigh,
}

impl IdentityTag {
    pub const fn code(self) -> &'static str {
        match self {
            Self::PossessionOnTarget => "possession_on_target",
            Self::PossessionTooLow => "possession_too_low",
            Self::PossessionTooHigh => "possession_too_high",
            Self::PressingHigh => "pressing_high",
            Self::PressingLow => "pressing_low",
            Self::PressingOnTarget => "pressing_on_target",
            Self::PressingTooLow => "pressing_too_low",
            Self::PressingTooHigh => "pressing_too_high",
            Self::TempoOnTarget => "tempo_on_target",
            Self::TempoTooSlow => "tempo_too_slow",
            Self::TempoTooFast => "tempo_too_fast",
            Self::RiskOnTarget => "risk_on_target",
            Self::RiskTooLow => "risk_too_low",
            Self::RiskTooHigh => "risk_too_high",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::PossessionOnTarget => "Possession on target",
            Self::PossessionTooLow => "Possession too low",
            Self::PossessionTooHigh => "Possession too high",
            Self::PressingHigh => "Pressing high",
            Self::PressingLow => "Pressing low",
            Self::PressingOnTarget => "Pressing on target",
            Self::PressingTooLow => "Pressing too low",
            Self::PressingTooHigh => "Pressing too high",
            Self::TempoOnTarget => "Tempo on target",
            Self::TempoTooSlow => "Tempo too slow",
            Self::TempoTooFast => "Tempo too fast",
            Self::RiskOnTarget => "Risk on target",
            Self::RiskTooLow => "Risk too low",
            Self::RiskTooHigh => "Risk too high",
        }
    }

    pub const fn is_positive(self) -> bool {
        matches!(
            self,
            Self::PossessionOnTarget
                | Self::PressingHigh
                | Self::PressingLow
                | Self::PressingOnTarget
                | Self::TempoOnTarget
                | Self::RiskOnTarget
        )
    }
}

/// Structured verdict comparing tactical intent with match execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityVerdict {
    #[default]
    ExecutedToPlan,
    RightIntentOffDay,
    TacticalMismatch,
    OutperformedIntent,
    Legacy,
}

impl IdentityVerdict {
    pub const fn code(self) -> &'static str {
        match self {
            Self::ExecutedToPlan => "executed_to_plan",
            Self::RightIntentOffDay => "right_intent_off_day",
            Self::TacticalMismatch => "tactical_mismatch",
            Self::OutperformedIntent => "outperformed_intent",
            Self::Legacy => "legacy",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::ExecutedToPlan => "Executed to plan",
            Self::RightIntentOffDay => "Right intent, off day",
            Self::TacticalMismatch => "Tactical mismatch",
            Self::OutperformedIntent => "Outperformed intent",
            Self::Legacy => "Legacy / N/A",
        }
    }
}

/// One completed match measured against a club's identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchIdentityPulse {
    pub club_id: ClubId,
    pub preset: IdentityPreset,
    /// Tactics used for the match, kept for the analytics match log.
    #[serde(default)]
    pub tactics: Tactics,
    pub alignment_score: u8,
    pub tactical_alignment: u8,
    /// How closely the chosen tactics matched the target identity (0–100).
    #[serde(default)]
    pub intent_score: u8,
    /// How closely the 90-minute pitch statistics matched the target identity (0–100).
    #[serde(default)]
    pub outcome_score: u8,
    pub ethos_alignment: u8,
    pub axes: TacticalAxes,
    pub tags: Vec<IdentityTag>,
    #[serde(default)]
    pub verdict: IdentityVerdict,
    #[serde(default)]
    pub verdict_detail: String,
}

impl MatchIdentityPulse {
    pub fn is_legacy(&self) -> bool {
        self.verdict == IdentityVerdict::Legacy
            || (self.intent_score == 0 && self.outcome_score == 0)
    }
}

/// Rolling season average of actual style and squad ethos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActualStyleProfile {
    pub matches: u32,
    pub axes: TacticalAxes,
    pub tactical_alignment: u8,
    pub ethos_alignment: u8,
    pub alignment_score: u8,
    pub average_xi_age: f32,
    pub u23_minutes_percent: f32,
    pub perk_active: bool,
}

/// Season-by-season archive entry for the managed club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubIdentityHistoryEntry {
    pub season_start_year: u16,
    pub season_label: String,
    /// Club whose archive row this is. Missing on legacy saves until load backfill.
    #[serde(default)]
    pub club_id: Option<ClubId>,
    pub preset: IdentityPreset,
    pub target_axes: TacticalAxes,
    pub actual_axes: TacticalAxes,
    pub squad_ethos: SquadEthos,
    pub alignment_score: u8,
    pub league_position: Option<u16>,
}

/// Raw per-season totals, kept on the career so a target change recomputes alignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct SeasonStyleAccumulator {
    pub matches: u32,
    pub possession_sum: u64,
    pub pressing_sum: u64,
    pub tempo_sum: u64,
    pub attacking_risk_sum: u64,
    pub xi_age_tenths_sum: u64,
    pub u23_minutes_sum: u64,
    pub total_minutes_sum: u64,
}

impl SeasonStyleAccumulator {
    pub fn record(
        &mut self,
        axes: TacticalAxes,
        xi_average_age: f32,
        u23_minutes: u16,
        total_minutes: u16,
    ) {
        self.matches = self.matches.saturating_add(1);
        self.possession_sum += u64::from(axes.possession);
        self.pressing_sum += u64::from(axes.pressing);
        self.tempo_sum += u64::from(axes.tempo);
        self.attacking_risk_sum += u64::from(axes.attacking_risk);
        let age_tenths = if xi_average_age.is_finite() {
            (xi_average_age.max(0.0) * 10.0).round() as u64
        } else {
            0
        };
        self.xi_age_tenths_sum += age_tenths;
        self.u23_minutes_sum += u64::from(u23_minutes);
        self.total_minutes_sum += u64::from(total_minutes);
    }

    pub fn average_axes(&self) -> TacticalAxes {
        if self.matches == 0 {
            return TacticalAxes::balanced();
        }
        let count = u64::from(self.matches);
        let average = |sum: u64| ((sum as f64 / count as f64).round() as u8).min(100);
        TacticalAxes::new(
            average(self.possession_sum),
            average(self.pressing_sum),
            average(self.tempo_sum),
            average(self.attacking_risk_sum),
        )
    }

    pub fn average_xi_age(&self) -> f32 {
        if self.matches == 0 {
            return 0.0;
        }
        (self.xi_age_tenths_sum as f32 / 10.0) / self.matches as f32
    }

    pub fn u23_minutes_percent(&self) -> f32 {
        if self.total_minutes_sum == 0 {
            return 0.0;
        }
        (self.u23_minutes_sum as f64 / self.total_minutes_sum as f64 * 100.0) as f32
    }
}

/// Deterministic AI identity seeded from reputation, formation, and nation style.
pub fn seed_ai_identity(
    club_id: ClubId,
    reputation: u8,
    nation_code: &str,
    formation: Formation,
) -> ClubIdentity {
    let nation_primary = match nation_code.to_ascii_uppercase().as_str() {
        "ALB" => IdentityPreset::RelentlessAttack,
        "ESP" => IdentityPreset::ControlledPossession,
        "NOR" => IdentityPreset::VerticalGegenpress,
        _ => IdentityPreset::PragmaticGrind,
    };
    let formation_primary = match formation {
        Formation::FourFourTwo => IdentityPreset::PragmaticGrind,
        Formation::FourThreeThree => IdentityPreset::VerticalGegenpress,
        Formation::ThreeFiveTwo => IdentityPreset::ControlledPossession,
        Formation::FourTwoThreeOne => IdentityPreset::FullPitchDomination,
    };
    let reputation_primary = match reputation {
        17..=20 => match nation_code.to_ascii_uppercase().as_str() {
            "ESP" => IdentityPreset::ControlledPossession,
            "NOR" => IdentityPreset::VerticalGegenpress,
            _ => IdentityPreset::FullPitchDomination,
        },
        13..=16 => match nation_code.to_ascii_uppercase().as_str() {
            "ESP" | "NOR" => IdentityPreset::FullPitchDomination,
            _ => IdentityPreset::RelentlessAttack,
        },
        9..=12 => IdentityPreset::PragmaticGrind,
        _ => IdentityPreset::AbsorbAndAmbush,
    };
    let mix = ((club_id as usize).wrapping_mul(13)
        + (reputation as usize).wrapping_mul(5)
        + formation_code_index(formation).wrapping_mul(3))
        % 10;
    let preset = if mix < 4 {
        nation_primary
    } else if mix < 7 {
        formation_primary
    } else {
        reputation_primary
    };
    let squad_ethos = if reputation >= 17 {
        if ((club_id as usize) + formation_code_index(formation)).is_multiple_of(5) {
            SquadEthos::BalancedCore
        } else {
            SquadEthos::WinNow
        }
    } else if reputation <= 8 {
        if ((club_id as usize) + formation_code_index(formation)).is_multiple_of(4) {
            SquadEthos::BalancedCore
        } else {
            SquadEthos::YouthFirst
        }
    } else {
        match ((club_id as usize) + (reputation as usize)) % 3 {
            0 => SquadEthos::YouthFirst,
            1 => SquadEthos::BalancedCore,
            _ => SquadEthos::WinNow,
        }
    };
    ClubIdentity::from_preset(preset, squad_ethos)
}

fn formation_code_index(formation: Formation) -> usize {
    Formation::ALL
        .iter()
        .position(|candidate| *candidate == formation)
        .unwrap_or(0)
}

/// The deterministic default formation already used for AI clubs.
pub fn default_formation_for_club(club_id: ClubId) -> Formation {
    Formation::ALL[(club_id as usize) % Formation::ALL.len()]
}

/// Keep every division's modelled identity presets within the 40% diversity
/// ceiling. Newly generated worlds start inside this bound; later summer drift
/// is capped by Tactical Contagion.
pub fn balance_world_identity_diversity(world: &mut World) -> usize {
    let mut league_ids: Vec<crate::LeagueId> =
        world.leagues.iter().map(|league| league.id).collect();
    league_ids.sort_unstable();
    let mut changed = 0usize;
    for league_id in league_ids {
        let mut club_indices: Vec<usize> = world
            .clubs
            .iter()
            .enumerate()
            .filter(|(_, club)| club.league_id == league_id)
            .map(|(index, _)| index)
            .collect();
        club_indices.sort_by_key(|index| world.clubs[*index].id);
        let total = club_indices.len() as u32;
        if total == 0 {
            continue;
        }
        let ceiling = ((total * 2) / 5).max(1);
        loop {
            let mut counts: HashMap<IdentityPreset, u32> = HashMap::new();
            for index in &club_indices {
                let preset = world.clubs[*index]
                    .identity
                    .as_ref()
                    .map_or(IdentityPreset::PragmaticGrind, |identity| identity.preset);
                if preset != IdentityPreset::Custom {
                    *counts.entry(preset).or_insert(0) += 1;
                }
            }
            let over = IdentityPreset::ALL
                .into_iter()
                .filter(|preset| counts.get(preset).copied().unwrap_or(0) > ceiling)
                .max_by_key(|preset| {
                    (
                        counts.get(preset).copied().unwrap_or(0),
                        std::cmp::Reverse(*preset),
                    )
                });
            let Some(over) = over else {
                break;
            };
            let target = IdentityPreset::ALL
                .into_iter()
                .filter(|preset| *preset != over)
                .filter(|preset| counts.get(preset).copied().unwrap_or(0) < ceiling)
                .min_by_key(|preset| (counts.get(preset).copied().unwrap_or(0), *preset));
            let Some(target) = target else {
                break;
            };
            let Some(club_index) = club_indices.iter().copied().rev().find(|index| {
                world.clubs[*index]
                    .identity
                    .as_ref()
                    .is_some_and(|identity| identity.preset == over)
            }) else {
                break;
            };
            let ethos = world.clubs[club_index]
                .identity
                .as_ref()
                .map_or(SquadEthos::BalancedCore, |identity| identity.squad_ethos);
            world.clubs[club_index].identity = Some(ClubIdentity::from_preset(target, ethos));
            changed += 1;
        }
    }
    changed
}

/// Fill every club that lacks an identity with its deterministic default.
pub fn ensure_world_identities(world: &mut World) {
    let nation_codes: HashMap<NationId, String> = world
        .nations
        .iter()
        .map(|nation| (nation.id, nation.code.clone()))
        .collect();
    for club in &mut world.clubs {
        if club.identity.is_none() {
            let code = nation_codes.get(&club.nation_id).map_or("", String::as_str);
            club.identity = Some(seed_ai_identity(
                club.id,
                club.reputation,
                code,
                default_formation_for_club(club.id),
            ));
        }
    }
}

fn normalize(value: f32, low: f32, high: f32) -> f32 {
    if !value.is_finite() || high <= low {
        return 0.0;
    }
    ((value - low) / (high - low) * 100.0).clamp(0.0, 100.0)
}

fn axis_from_f32(value: f32) -> u8 {
    if !value.is_finite() {
        return 0;
    }
    value.round().clamp(0.0, 100.0) as u8
}

/// Calibration bounds measured from representative Mentality × Passing ×
/// Pressing combinations in the actual match engine (see `cli-soak
/// --calibrate-identity`). They intentionally span the engine's real output
/// ranges so ordinary match variance does not collapse an axis to 0 or 100.
const POSSESSION_LOW: f32 = 29.0;
const POSSESSION_HIGH: f32 = 68.0;
const FOULS_LOW: f32 = 0.0;
const FOULS_HIGH: f32 = 6.0;
const RECOVERIES_LOW: f32 = 6.0;
const RECOVERIES_HIGH: f32 = 22.0;
const SHOTS_LOW: f32 = 7.0;
const SHOTS_HIGH: f32 = 17.5;
const DRIBBLES_LOW: f32 = 11.0;
const DRIBBLES_HIGH: f32 = 20.0;
const XG_LOW: f32 = 0.7;
const XG_HIGH: f32 = 2.2;

fn formation_intent_delta(formation: Formation) -> [f32; 4] {
    match formation {
        Formation::FourFourTwo => [0.0, 0.0, 0.0, 0.0],
        Formation::FourThreeThree => [-1.0, 1.0, 0.5, 0.5],
        Formation::ThreeFiveTwo => [1.5, 0.0, 0.0, 0.0],
        Formation::FourTwoThreeOne => [2.0, 0.0, -1.5, -2.0],
    }
}

/// Planned four-axis style implied by the chosen tactics alone.
///
/// This is the "intent" half of the post-match split. The linear weights were
/// fitted to the engine's measured output across the full 36-combination
/// Mentality × Passing × Pressing matrix, with a small formation adjustment.
pub fn measure_intent_axes(tactics: Tactics) -> TacticalAxes {
    let [formation_possession, formation_pressing, formation_tempo, formation_risk] =
        formation_intent_delta(tactics.formation);

    let possession =
        31.0 + match tactics.passing {
            PassingStyle::Short => 35.0,
            PassingStyle::Mixed => 16.5,
            PassingStyle::Direct => 0.0,
        } + match tactics.mentality {
            Mentality::Defensive => 9.0,
            Mentality::Balanced => 3.0,
            Mentality::Attacking => -3.0,
            Mentality::Overload => -9.0,
        } + match tactics.pressing {
            Pressing::Low => -4.0,
            Pressing::Normal => 0.0,
            Pressing::High => 4.0,
        } + formation_possession;

    let pressing =
        53.5 + match tactics.passing {
            PassingStyle::Short => -17.0,
            PassingStyle::Mixed => -6.0,
            PassingStyle::Direct => 0.0,
        } + match tactics.mentality {
            Mentality::Defensive => -6.0,
            Mentality::Balanced => -2.0,
            Mentality::Attacking => 2.0,
            Mentality::Overload => 6.0,
        } + match tactics.pressing {
            Pressing::Low => -17.0,
            Pressing::Normal => 0.0,
            Pressing::High => 17.0,
        } + formation_pressing;

    let tempo =
        57.0 + match tactics.passing {
            PassingStyle::Short => -21.0,
            PassingStyle::Mixed => -7.0,
            PassingStyle::Direct => 0.0,
        } + match tactics.mentality {
            Mentality::Defensive => -11.0,
            Mentality::Balanced => -4.0,
            Mentality::Attacking => 4.0,
            Mentality::Overload => 11.0,
        } + match tactics.pressing {
            Pressing::Low => -6.0,
            Pressing::Normal => 0.0,
            Pressing::High => 6.0,
        } + formation_tempo;

    let attacking_risk =
        61.5 + match tactics.passing {
            PassingStyle::Short => -28.0,
            PassingStyle::Mixed => -13.0,
            PassingStyle::Direct => 0.0,
        } + match tactics.mentality {
            Mentality::Defensive => -18.0,
            Mentality::Balanced => -6.0,
            Mentality::Attacking => 6.0,
            Mentality::Overload => 18.0,
        } + match tactics.pressing {
            Pressing::Low => -6.0,
            Pressing::Normal => 0.0,
            Pressing::High => 6.0,
        } + formation_risk;

    TacticalAxes::new(
        axis_from_f32(possession),
        axis_from_f32(pressing),
        axis_from_f32(tempo),
        axis_from_f32(attacking_risk),
    )
}

const MARKING_FIT_BONUS: u8 = 6;
const MARKING_FIT_MISMATCH_PENALTY: u8 = 10;

/// Marking-fit penalty for a club identity. A mismatched marking scheme costs
/// a clear tactical-fit penalty while matching the preferred style earns a
/// small cohesion bonus.
pub fn marking_fit_penalty(identity: &ClubIdentity, tactics: Tactics) -> u8 {
    if tactics.marking == identity.preferred_marking() {
        0
    } else {
        MARKING_FIT_MISMATCH_PENALTY
    }
}

/// Combined identity fit score for the Lineup Summary and match pulse.
pub fn tactical_fit_score(identity: &ClubIdentity, tactics: Tactics) -> u8 {
    let intent = measure_intent_axes(tactics);
    let base = intent.alignment_score(identity.axes);
    if tactics.marking == identity.preferred_marking() {
        base.saturating_add(MARKING_FIT_BONUS).min(100)
    } else {
        base.saturating_sub(MARKING_FIT_MISMATCH_PENALTY)
    }
}

/// Four-axis pitch style realised from the 90-minute team statistics alone.
///
/// This is the "outcome" half of the post-match split. Possession uses the
/// engine's realistic band, pressing combines fouls with tackles/interceptions
/// (recoveries), tempo blends shots and dribbles, and attacking risk blends
/// shot volume with chance quality (xG).
pub fn measure_outcome_axes(stats: &TeamMatchStats, possession_percent: f32) -> TacticalAxes {
    let possession = normalize(possession_percent, POSSESSION_LOW, POSSESSION_HIGH);

    let fouls = normalize(f32::from(stats.fouls), FOULS_LOW, FOULS_HIGH);
    let recoveries = f32::from(stats.tackles_won) + f32::from(stats.interceptions);
    let challenges = normalize(recoveries, RECOVERIES_LOW, RECOVERIES_HIGH);
    let pressing = 0.45 * fouls + 0.55 * challenges;

    let shots = normalize(f32::from(stats.shots), SHOTS_LOW, SHOTS_HIGH);
    let dribbles = normalize(f32::from(stats.dribbles), DRIBBLES_LOW, DRIBBLES_HIGH);
    let tempo = 0.70 * shots + 0.30 * dribbles;

    let xg = normalize(stats.xg, XG_LOW, XG_HIGH);
    let attacking_risk = 0.50 * shots + 0.50 * xg;

    TacticalAxes::new(
        axis_from_f32(possession),
        axis_from_f32(pressing),
        axis_from_f32(tempo),
        axis_from_f32(attacking_risk),
    )
}

/// Measure the blended four-axis style of one team from tactics and match stats.
///
/// Kept as a concise combined view for previews and callers that want one
/// number per axis. The post-match pulse reports pure intent and outcome scores
/// alongside this measured style.
pub fn measure_match_axes(
    tactics: Tactics,
    stats: &TeamMatchStats,
    possession_percent: f32,
) -> TacticalAxes {
    let intent = measure_intent_axes(tactics);
    let outcome = measure_outcome_axes(stats, possession_percent);
    let blend = |planned: u8, actual: u8| {
        axis_from_f32(f32::from(planned) * 0.55 + f32::from(actual) * 0.45)
    };
    TacticalAxes::new(
        blend(intent.possession, outcome.possession),
        blend(intent.pressing, outcome.pressing),
        blend(intent.tempo, outcome.tempo),
        blend(intent.attacking_risk, outcome.attacking_risk),
    )
}

const VERDICT_ON_TARGET: u8 = 68;

fn axis_gap_phrase(actual: TacticalAxes, target: TacticalAxes) -> String {
    let mut gaps: Vec<(IdentityAxis, u8)> = IdentityAxis::ALL
        .into_iter()
        .map(|axis| (axis, axis.value(actual).abs_diff(axis.value(target))))
        .filter(|(_, gap)| *gap >= 8)
        .collect();
    gaps.sort_by(|first, second| {
        second
            .1
            .cmp(&first.1)
            .then_with(|| first.0.index().cmp(&second.0.index()))
    });
    let labels: Vec<String> = gaps
        .into_iter()
        .take(2)
        .map(|(axis, _)| axis.label().to_lowercase())
        .collect();
    match labels.as_slice() {
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        _ => "pitch execution".to_string(),
    }
}

/// Explain the relationship between the chosen tactics and the realised output.
pub fn build_identity_verdict(
    identity: &ClubIdentity,
    tactics: Tactics,
    intent_axes: TacticalAxes,
    outcome_axes: TacticalAxes,
    intent_score: u8,
    outcome_score: u8,
) -> (IdentityVerdict, String) {
    if intent_score == 0 && outcome_score == 0 {
        return (
            IdentityVerdict::Legacy,
            "Legacy pulse — recorded before intent/outcome tracking.".to_string(),
        );
    }
    let intent_ok = intent_score >= VERDICT_ON_TARGET;
    let outcome_ok = outcome_score >= VERDICT_ON_TARGET;
    let preset = identity.preset.label();
    let setup = format!("{}/{}", tactics.mentality.label(), tactics.pressing.label());
    let (verdict, detail) = match (intent_ok, outcome_ok) {
        (true, true) => (
            IdentityVerdict::ExecutedToPlan,
            format!("Tactics and pitch output both matched {preset}."),
        ),
        (true, false) => (
            IdentityVerdict::RightIntentOffDay,
            format!(
                "Tactical setup matched {preset}, but {} dipped on the day.",
                axis_gap_phrase(outcome_axes, identity.axes)
            ),
        ),
        (false, true) => (
            IdentityVerdict::OutperformedIntent,
            format!("Pitch output exceeded the {setup} setup and edged toward {preset}."),
        ),
        (false, false) => {
            let (axis, _) = intent_axes.largest_gap(identity.axes);
            if axis.value(intent_axes) < axis.value(identity.axes) {
                (
                    IdentityVerdict::TacticalMismatch,
                    format!("{setup} tactics were too conservative for {preset}."),
                )
            } else {
                (
                    IdentityVerdict::TacticalMismatch,
                    format!("{setup} tactics were too aggressive for {preset}."),
                )
            }
        }
    };
    (verdict, detail)
}

/// Combine tactical alignment with squad ethos alignment (75/25).
pub fn combine_alignment(tactical_alignment: u8, ethos_alignment: u8) -> u8 {
    ((u16::from(tactical_alignment) * 75 + u16::from(ethos_alignment) * 25 + 50) / 100) as u8
}

/// How closely a squad's age and U23 minutes match an ethos.
pub fn ethos_alignment(ethos: SquadEthos, average_xi_age: f32, u23_minutes_percent: f32) -> u8 {
    let age = if average_xi_age.is_finite() {
        average_xi_age
    } else {
        0.0
    };
    let usage = if u23_minutes_percent.is_finite() {
        u23_minutes_percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let (age_score, usage_score) = match ethos {
        SquadEthos::YouthFirst => (
            ((27.0 - age) / 5.0 * 100.0).clamp(0.0, 100.0),
            (usage / 40.0 * 100.0).clamp(0.0, 100.0),
        ),
        SquadEthos::BalancedCore => (
            (100.0 - (age - 26.0).abs() * 14.0).clamp(0.0, 100.0),
            (100.0 - (usage - 20.0).abs() * 2.0).clamp(0.0, 100.0),
        ),
        SquadEthos::WinNow => (
            ((age - 24.0) / 4.5 * 100.0).clamp(0.0, 100.0),
            if usage <= 15.0 {
                100.0
            } else {
                (100.0 - (usage - 15.0) * 2.5).clamp(0.0, 100.0)
            },
        ),
    };
    let (age_weight, usage_weight) = match ethos {
        SquadEthos::YouthFirst => (0.55, 0.45),
        SquadEthos::BalancedCore => (0.60, 0.40),
        SquadEthos::WinNow => (0.75, 0.25),
    };
    axis_from_f32(age_score * age_weight + usage_score * usage_weight)
}

fn build_tags(actual: TacticalAxes, target: TacticalAxes) -> Vec<IdentityTag> {
    let axis_tag = |axis: IdentityAxis, actual: TacticalAxes, target: TacticalAxes| {
        let value = axis.value(actual);
        let wanted = axis.value(target);
        let gap = value.abs_diff(wanted);
        let tag = match axis {
            IdentityAxis::Possession => {
                if gap <= 10 {
                    IdentityTag::PossessionOnTarget
                } else if value < wanted {
                    IdentityTag::PossessionTooLow
                } else {
                    IdentityTag::PossessionTooHigh
                }
            }
            IdentityAxis::Pressing => {
                if gap <= 10 {
                    if value >= 68 {
                        IdentityTag::PressingHigh
                    } else if value <= 32 {
                        IdentityTag::PressingLow
                    } else {
                        IdentityTag::PressingOnTarget
                    }
                } else if value < wanted {
                    IdentityTag::PressingTooLow
                } else {
                    IdentityTag::PressingTooHigh
                }
            }
            IdentityAxis::Tempo => {
                if gap <= 10 {
                    IdentityTag::TempoOnTarget
                } else if value < wanted {
                    IdentityTag::TempoTooSlow
                } else {
                    IdentityTag::TempoTooFast
                }
            }
            IdentityAxis::AttackingRisk => {
                if gap <= 10 {
                    IdentityTag::RiskOnTarget
                } else if value < wanted {
                    IdentityTag::RiskTooLow
                } else {
                    IdentityTag::RiskTooHigh
                }
            }
        };
        (gap, axis.index(), tag)
    };
    let mut candidates: Vec<(u8, u8, IdentityTag)> = IdentityAxis::ALL
        .into_iter()
        .map(|axis| axis_tag(axis, actual, target))
        .collect();
    candidates.sort_by(|first, second| second.0.cmp(&first.0).then_with(|| first.1.cmp(&second.1)));
    candidates
        .into_iter()
        .take(3)
        .map(|(_, _, tag)| tag)
        .collect()
}

/// Build a single-match pulse from tactics, statistics, and XI usage.
#[allow(clippy::too_many_arguments)]
pub fn build_match_identity_pulse(
    club_id: ClubId,
    identity: &ClubIdentity,
    tactics: Tactics,
    stats: &TeamMatchStats,
    possession_percent: f32,
    average_xi_age: f32,
    u23_minutes: u16,
    total_minutes: u16,
) -> MatchIdentityPulse {
    let intent_axes = measure_intent_axes(tactics);
    let outcome_axes = measure_outcome_axes(stats, possession_percent);
    let intent_score = tactical_fit_score(identity, tactics);
    let outcome_score = outcome_axes.alignment_score(identity.axes);
    let (verdict, verdict_detail) = build_identity_verdict(
        identity,
        tactics,
        intent_axes,
        outcome_axes,
        intent_score,
        outcome_score,
    );
    let u23_percent = if total_minutes == 0 {
        0.0
    } else {
        f32::from(u23_minutes) / f32::from(total_minutes) * 100.0
    };
    let ethos_alignment = ethos_alignment(identity.squad_ethos, average_xi_age, u23_percent);
    let tactical_alignment =
        ((u16::from(intent_score) * 55 + u16::from(outcome_score) * 45 + 50) / 100) as u8;
    let alignment_score = combine_alignment(tactical_alignment, ethos_alignment);
    MatchIdentityPulse {
        club_id,
        preset: identity.preset,
        tactics,
        alignment_score,
        tactical_alignment,
        intent_score,
        outcome_score,
        ethos_alignment,
        axes: outcome_axes,
        tags: build_tags(outcome_axes, identity.axes),
        verdict,
        verdict_detail,
    }
}

/// Build the rolling season profile from accumulated samples.
pub fn season_style_profile(
    identity: &ClubIdentity,
    accumulator: Option<&SeasonStyleAccumulator>,
) -> ActualStyleProfile {
    let Some(accumulator) = accumulator.filter(|accumulator| accumulator.matches > 0) else {
        return ActualStyleProfile {
            matches: 0,
            axes: TacticalAxes::balanced(),
            tactical_alignment: 0,
            ethos_alignment: 0,
            alignment_score: 0,
            average_xi_age: 0.0,
            u23_minutes_percent: 0.0,
            perk_active: false,
        };
    };
    let axes = accumulator.average_axes();
    let tactical_alignment = axes.alignment_score(identity.axes);
    let average_xi_age = accumulator.average_xi_age();
    let u23_minutes_percent = accumulator.u23_minutes_percent();
    let ethos_alignment =
        ethos_alignment(identity.squad_ethos, average_xi_age, u23_minutes_percent);
    let alignment_score = combine_alignment(tactical_alignment, ethos_alignment);
    ActualStyleProfile {
        matches: accumulator.matches,
        axes,
        tactical_alignment,
        ethos_alignment,
        alignment_score,
        average_xi_age,
        u23_minutes_percent,
        perk_active: accumulator.matches >= 5 && alignment_score >= 75,
    }
}

/// Fit tier shown on scouting screens. No opaque score is exposed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityFitTier {
    StrongFit,
    GoodFit,
    Neutral,
}

impl IdentityFitTier {
    pub const fn label(self) -> &'static str {
        match self {
            Self::StrongFit => "Strong Fit",
            Self::GoodFit => "Good Fit",
            Self::Neutral => "Neutral",
        }
    }
}

/// A deterministic, explainable identity fit assessment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityFit {
    pub tier: IdentityFitTier,
    pub reasons: Vec<String>,
}

/// Player attribute affinity along the four identity axes (0–100).
pub fn player_axis_affinity(player: &Player) -> TacticalAxes {
    let attrs = player.attributes;
    let f = |value: u8| f32::from(value);
    let is_keeper = player.position == Position::Goalkeeper;
    let possession = if is_keeper {
        0.35 * f(attrs.passing)
            + 0.25 * f(attrs.composure)
            + 0.25 * f(attrs.decisions)
            + 0.15 * f(attrs.goalkeeping)
    } else {
        0.45 * f(attrs.passing)
            + 0.25 * f(attrs.vision)
            + 0.20 * f(attrs.composure)
            + 0.10 * f(attrs.decisions)
    };
    let pressing = if is_keeper {
        0.40 * f(attrs.work_rate) + 0.30 * f(attrs.stamina) + 0.30 * f(attrs.decisions)
    } else {
        0.50 * f(attrs.work_rate) + 0.30 * f(attrs.stamina) + 0.20 * f(attrs.tackling)
    };
    let tempo = if is_keeper {
        0.40 * f(attrs.decisions) + 0.30 * f(attrs.composure) + 0.30 * f(attrs.passing)
    } else {
        0.40 * f(attrs.pace)
            + 0.25 * f(attrs.dribbling)
            + 0.20 * f(attrs.passing)
            + 0.15 * f(attrs.stamina)
    };
    let attacking_risk = if is_keeper {
        0.50 * f(attrs.composure) + 0.30 * f(attrs.decisions) + 0.20 * f(attrs.goalkeeping)
    } else if player.position.group() == PositionGroup::Defence {
        0.35 * f(attrs.tackling)
            + 0.25 * f(attrs.work_rate)
            + 0.20 * f(attrs.pace)
            + 0.20 * f(attrs.decisions)
    } else {
        0.35 * f(attrs.finishing)
            + 0.25 * f(attrs.dribbling)
            + 0.20 * f(attrs.pace)
            + 0.20 * f(attrs.composure)
    };
    TacticalAxes::new(
        axis_from_f32(possession * 5.0),
        axis_from_f32(pressing * 5.0),
        axis_from_f32(tempo * 5.0),
        axis_from_f32(attacking_risk * 5.0),
    )
}

const FIT_ATTRIBUTE_CODES: [&str; 15] = [
    "finishing",
    "passing",
    "dribbling",
    "tackling",
    "marking",
    "crossing",
    "goalkeeping",
    "decisions",
    "vision",
    "composure",
    "work_rate",
    "leadership",
    "pace",
    "stamina",
    "strength",
];

fn fit_attribute_index(code: &str) -> usize {
    FIT_ATTRIBUTE_CODES
        .iter()
        .position(|candidate| *candidate == code)
        .unwrap_or(14)
}

pub(crate) fn fit_attribute_value(attributes: Attributes, code: &str) -> f32 {
    match code {
        "finishing" => f32::from(attributes.finishing),
        "passing" => f32::from(attributes.passing),
        "dribbling" => f32::from(attributes.dribbling),
        "tackling" => f32::from(attributes.tackling),
        "marking" => f32::from(attributes.marking),
        "crossing" => f32::from(attributes.crossing),
        "goalkeeping" => f32::from(attributes.goalkeeping),
        "decisions" => f32::from(attributes.decisions),
        "vision" => f32::from(attributes.vision),
        "composure" => f32::from(attributes.composure),
        "work_rate" => f32::from(attributes.work_rate),
        "leadership" => f32::from(attributes.leadership),
        "pace" => f32::from(attributes.pace),
        "stamina" => f32::from(attributes.stamina),
        _ => f32::from(attributes.strength),
    }
}

fn fit_group_index(group: PositionGroup) -> usize {
    match group {
        PositionGroup::Goalkeeper => 0,
        PositionGroup::Defence => 1,
        PositionGroup::Midfield => 2,
        PositionGroup::Attack => 3,
    }
}

/// League-average positional attribute baselines used to grade identity fit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IdentityFitBaseline {
    groups: [[f32; 15]; 4],
    average_ability_tenths: [f32; 4],
}

impl Default for IdentityFitBaseline {
    fn default() -> Self {
        // Generated-world overall senior averages by position group. Used when
        // no career/world context is available; world-aware callers replace
        // these with the club's division positional baselines.
        Self {
            groups: [
                [
                    3.8, 7.5, 4.6, 2.9, 3.0, 4.5, 14.7, 10.7, 8.5, 10.8, 9.5, 10.2, 7.5, 7.8, 9.4,
                ],
                [
                    5.3, 8.5, 7.6, 12.5, 11.8, 10.9, 2.3, 10.5, 8.5, 11.4, 11.4, 10.5, 10.8, 10.6,
                    12.4,
                ],
                [
                    9.6, 12.9, 11.2, 10.6, 8.2, 10.1, 2.3, 10.5, 12.1, 10.3, 10.6, 10.3, 9.4, 11.5,
                    9.1,
                ],
                [
                    12.5, 8.5, 10.3, 4.4, 4.8, 10.9, 2.1, 9.8, 10.0, 11.4, 9.3, 9.1, 11.1, 9.7, 9.4,
                ],
            ],
            average_ability_tenths: [11.5, 11.6, 11.4, 11.1],
        }
    }
}

impl IdentityFitBaseline {
    fn tier_default(tier: u8) -> Self {
        if tier >= 2 {
            Self {
                groups: [
                    [
                        2.07, 5.54, 2.80, 1.56, 1.54, 2.86, 13.34, 9.12, 6.64, 9.17, 7.74, 8.71,
                        5.70, 6.40, 7.49,
                    ],
                    [
                        3.52, 6.79, 5.91, 11.09, 10.40, 9.05, 1.20, 9.08, 6.77, 9.55, 9.65, 8.57,
                        9.50, 9.07, 10.92,
                    ],
                    [
                        7.69, 11.57, 9.82, 8.83, 6.29, 8.35, 1.22, 9.10, 10.73, 8.51, 9.17, 8.41,
                        7.68, 10.09, 7.30,
                    ],
                    [
                        11.67, 7.63, 9.52, 2.97, 3.16, 9.02, 1.19, 8.07, 8.40, 10.57, 7.61, 7.28,
                        10.27, 8.11, 7.57,
                    ],
                ],
                average_ability_tenths: [9.9, 10.0, 9.9, 10.0],
            }
        } else {
            Self {
                groups: [
                    [
                        5.48, 9.37, 6.45, 4.22, 4.42, 6.18, 16.13, 12.28, 10.46, 12.34, 11.33,
                        11.67, 9.30, 9.27, 11.26,
                    ],
                    [
                        7.09, 10.27, 9.29, 13.96, 13.27, 12.65, 3.35, 11.92, 10.27, 13.15, 13.18,
                        12.33, 12.15, 12.03, 13.82,
                    ],
                    [
                        11.43, 14.18, 12.61, 12.35, 10.01, 11.92, 3.39, 11.98, 13.39, 12.09, 12.07,
                        12.20, 11.17, 12.81, 10.95,
                    ],
                    [
                        13.33, 9.39, 11.15, 5.90, 6.35, 12.76, 2.90, 11.54, 11.55, 12.20, 10.96,
                        10.81, 11.96, 11.21, 11.12,
                    ],
                ],
                average_ability_tenths: [13.1, 13.1, 12.8, 12.1],
            }
        }
    }

    /// Fallback tier baseline inferred from the player's overall level when no
    /// league/world context is available. World-aware callers should use
    /// [`Self::for_league`] instead.
    pub fn for_player_level(player: &Player) -> Self {
        if player.hidden.current_ability >= 128 {
            Self::tier_default(1)
        } else {
            Self::tier_default(2)
        }
    }

    fn from_players<'a>(players: impl Iterator<Item = &'a Player>) -> Self {
        let mut sums = [[0.0f64; 15]; 4];
        let mut ability_sums = [0.0f64; 4];
        let mut counts = [0u32; 4];
        for player in players {
            let group = fit_group_index(player.position.group());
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
            for (index, value) in values.into_iter().enumerate() {
                sums[group][index] += f64::from(value);
            }
            ability_sums[group] += f64::from(player.hidden.current_ability) / 10.0;
            counts[group] += 1;
        }
        let fallback = Self::default();
        let mut groups = fallback.groups;
        let mut average_ability_tenths = fallback.average_ability_tenths;
        for group in 0..4 {
            if counts[group] > 0 {
                for (index, sum) in sums[group].iter().enumerate() {
                    groups[group][index] = (*sum / f64::from(counts[group])) as f32;
                }
                average_ability_tenths[group] =
                    (ability_sums[group] / f64::from(counts[group])) as f32;
            }
        }
        Self {
            groups,
            average_ability_tenths,
        }
    }

    /// League-average positional baselines for one division.
    pub fn for_league(world: &World, league_id: u32) -> Self {
        let club_ids: Vec<ClubId> = world
            .clubs_in_league(league_id)
            .map(|club| club.id)
            .collect();
        let players = world.players.iter().filter(|player| {
            player
                .club_id
                .is_some_and(|club_id| club_ids.contains(&club_id))
        });
        Self::from_players(players)
    }

    /// League-average positional baselines across all senior players.
    pub fn for_world(world: &World) -> Self {
        Self::from_players(
            world
                .players
                .iter()
                .filter(|player| player.club_id.is_some()),
        )
    }

    /// League-average positional baselines for a division tier (1 or 2).
    pub fn for_tier(world: &World, tier: u8) -> Self {
        let club_ids: std::collections::HashSet<ClubId> = world
            .leagues
            .iter()
            .filter(|league| league.tier == tier)
            .flat_map(|league| world.clubs_in_league(league.id).map(|club| club.id))
            .collect();
        let players = world.players.iter().filter(|player| {
            player
                .club_id
                .is_some_and(|club_id| club_ids.contains(&club_id))
        });
        Self::from_players(players)
    }

    pub fn attribute(&self, group: PositionGroup, code: &str) -> f32 {
        self.groups[fit_group_index(group)][fit_attribute_index(code)]
    }

    pub fn average_ability_tenths(&self, group: PositionGroup) -> f32 {
        self.average_ability_tenths[fit_group_index(group)]
    }
}

/// One role-appropriate attribute in a club identity's player-fit profile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IdentityFitAttribute {
    pub code: &'static str,
    pub label: &'static str,
    pub weight: f32,
    pub expected_offset: f32,
}

const fn fit_attr(
    code: &'static str,
    label: &'static str,
    weight: f32,
    expected_offset: f32,
) -> IdentityFitAttribute {
    IdentityFitAttribute {
        code,
        label,
        weight,
        expected_offset,
    }
}

/// Role-aware attribute weights tailored to the active identity preset.
///
/// Goalkeepers are graded on goalkeeping, composure, decisions and only a
/// modest passing weight using their positional baseline. Centre-backs are
/// never judged on finishing. Each position group gets the attributes that
/// actually express the preset on the pitch.
pub fn identity_fit_profile(
    identity: &ClubIdentity,
    group: PositionGroup,
) -> &'static [IdentityFitAttribute] {
    match (identity.preset, group) {
        (IdentityPreset::FullPitchDomination, PositionGroup::Goalkeeper) => {
            &const {
                [
                    fit_attr("goalkeeping", "Goalkeeping", 0.35, 0.5),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("passing", "Passing", 0.15, 0.25),
                    fit_attr("work_rate", "Work Rate", 0.10, 0.25),
                ]
            }
        }
        (IdentityPreset::FullPitchDomination, PositionGroup::Defence) => {
            &const {
                [
                    fit_attr("passing", "Passing", 0.25, 0.5),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("tackling", "Tackling", 0.20, 0.35),
                    fit_attr("marking", "Marking", 0.15, 0.25),
                    fit_attr("decisions", "Decisions", 0.10, 0.25),
                    fit_attr("pace", "Pace", 0.10, 0.25),
                ]
            }
        }
        (IdentityPreset::FullPitchDomination, PositionGroup::Midfield) => {
            &const {
                [
                    fit_attr("passing", "Passing", 0.25, 0.5),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("stamina", "Stamina", 0.15, 0.25),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("vision", "Vision", 0.20, 0.30),
                ]
            }
        }
        (IdentityPreset::FullPitchDomination, PositionGroup::Attack) => {
            &const {
                [
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("passing", "Passing", 0.20, 0.35),
                    fit_attr("dribbling", "Dribbling", 0.20, 0.35),
                    fit_attr("pace", "Pace", 0.20, 0.35),
                    fit_attr("finishing", "Finishing", 0.20, 0.35),
                ]
            }
        }

        (IdentityPreset::VerticalGegenpress, PositionGroup::Goalkeeper) => {
            &const {
                [
                    fit_attr("goalkeeping", "Goalkeeping", 0.35, 0.5),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.15, 0.30),
                    fit_attr("passing", "Passing", 0.10, 0.20),
                ]
            }
        }
        (IdentityPreset::VerticalGegenpress, PositionGroup::Defence) => {
            &const {
                [
                    fit_attr("pace", "Pace", 0.25, 0.5),
                    fit_attr("tackling", "Tackling", 0.20, 0.35),
                    fit_attr("marking", "Marking", 0.15, 0.25),
                    fit_attr("work_rate", "Work Rate", 0.25, 0.45),
                    fit_attr("decisions", "Decisions", 0.15, 0.30),
                ]
            }
        }
        (IdentityPreset::VerticalGegenpress, PositionGroup::Midfield) => {
            &const {
                [
                    fit_attr("work_rate", "Work Rate", 0.25, 0.45),
                    fit_attr("stamina", "Stamina", 0.20, 0.35),
                    fit_attr("pace", "Pace", 0.15, 0.30),
                    fit_attr("passing", "Passing", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.30),
                ]
            }
        }
        (IdentityPreset::VerticalGegenpress, PositionGroup::Attack) => {
            &const {
                [
                    fit_attr("pace", "Pace", 0.25, 0.5),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("finishing", "Finishing", 0.20, 0.35),
                    fit_attr("dribbling", "Dribbling", 0.15, 0.25),
                    fit_attr("crossing", "Crossing", 0.20, 0.30),
                ]
            }
        }

        (IdentityPreset::ControlledPossession, PositionGroup::Goalkeeper) => {
            &const {
                [
                    fit_attr("goalkeeping", "Goalkeeping", 0.35, 0.5),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("passing", "Passing", 0.15, 0.25),
                    fit_attr("vision", "Vision", 0.10, 0.20),
                ]
            }
        }
        (IdentityPreset::ControlledPossession, PositionGroup::Defence) => {
            &const {
                [
                    fit_attr("passing", "Passing", 0.25, 0.5),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("tackling", "Tackling", 0.20, 0.30),
                    fit_attr("marking", "Marking", 0.15, 0.25),
                    fit_attr("composure", "Composure", 0.20, 0.30),
                ]
            }
        }
        (IdentityPreset::ControlledPossession, PositionGroup::Midfield) => {
            &const {
                [
                    fit_attr("passing", "Passing", 0.30, 0.6),
                    fit_attr("vision", "Vision", 0.25, 0.5),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("composure", "Composure", 0.15, 0.25),
                    fit_attr("work_rate", "Work Rate", 0.10, 0.20),
                ]
            }
        }
        (IdentityPreset::ControlledPossession, PositionGroup::Attack) => {
            &const {
                [
                    fit_attr("passing", "Passing", 0.20, 0.35),
                    fit_attr("vision", "Vision", 0.20, 0.30),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                    fit_attr("dribbling", "Dribbling", 0.20, 0.30),
                    fit_attr("finishing", "Finishing", 0.20, 0.35),
                ]
            }
        }

        (IdentityPreset::AbsorbAndAmbush, PositionGroup::Goalkeeper) => {
            &const {
                [
                    fit_attr("goalkeeping", "Goalkeeping", 0.40, 0.5),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.10, 0.20),
                    fit_attr("passing", "Passing", 0.10, 0.15),
                ]
            }
        }
        (IdentityPreset::AbsorbAndAmbush, PositionGroup::Defence) => {
            &const {
                [
                    fit_attr("tackling", "Tackling", 0.25, 0.5),
                    fit_attr("marking", "Marking", 0.25, 0.5),
                    fit_attr("work_rate", "Work Rate", 0.15, 0.25),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("strength", "Strength", 0.15, 0.25),
                ]
            }
        }
        (IdentityPreset::AbsorbAndAmbush, PositionGroup::Midfield) => {
            &const {
                [
                    fit_attr("tackling", "Tackling", 0.25, 0.45),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.30),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("stamina", "Stamina", 0.15, 0.25),
                    fit_attr("passing", "Passing", 0.20, 0.30),
                ]
            }
        }
        (IdentityPreset::AbsorbAndAmbush, PositionGroup::Attack) => {
            &const {
                [
                    fit_attr("pace", "Pace", 0.25, 0.45),
                    fit_attr("finishing", "Finishing", 0.25, 0.45),
                    fit_attr("dribbling", "Dribbling", 0.20, 0.35),
                    fit_attr("composure", "Composure", 0.15, 0.25),
                    fit_attr("work_rate", "Work Rate", 0.15, 0.25),
                ]
            }
        }

        (IdentityPreset::RelentlessAttack, PositionGroup::Goalkeeper) => {
            &const {
                [
                    fit_attr("goalkeeping", "Goalkeeping", 0.40, 0.5),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("passing", "Passing", 0.10, 0.20),
                    fit_attr("work_rate", "Work Rate", 0.10, 0.25),
                ]
            }
        }
        (IdentityPreset::RelentlessAttack, PositionGroup::Defence) => {
            &const {
                [
                    fit_attr("pace", "Pace", 0.25, 0.5),
                    fit_attr("tackling", "Tackling", 0.20, 0.35),
                    fit_attr("marking", "Marking", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.25, 0.45),
                    fit_attr("decisions", "Decisions", 0.10, 0.25),
                ]
            }
        }
        (IdentityPreset::RelentlessAttack, PositionGroup::Midfield) => {
            &const {
                [
                    fit_attr("passing", "Passing", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.25, 0.45),
                    fit_attr("stamina", "Stamina", 0.20, 0.35),
                    fit_attr("vision", "Vision", 0.20, 0.30),
                    fit_attr("decisions", "Decisions", 0.15, 0.25),
                ]
            }
        }
        (IdentityPreset::RelentlessAttack, PositionGroup::Attack) => {
            &const {
                [
                    fit_attr("finishing", "Finishing", 0.25, 0.5),
                    fit_attr("pace", "Pace", 0.25, 0.45),
                    fit_attr("dribbling", "Dribbling", 0.20, 0.35),
                    fit_attr("crossing", "Crossing", 0.15, 0.25),
                    fit_attr("work_rate", "Work Rate", 0.15, 0.30),
                ]
            }
        }

        (IdentityPreset::PragmaticGrind, PositionGroup::Goalkeeper) => {
            &const {
                [
                    fit_attr("goalkeeping", "Goalkeeping", 0.40, 0.5),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("composure", "Composure", 0.15, 0.25),
                    fit_attr("passing", "Passing", 0.10, 0.20),
                    fit_attr("work_rate", "Work Rate", 0.15, 0.25),
                ]
            }
        }
        (IdentityPreset::PragmaticGrind, PositionGroup::Defence) => {
            &const {
                [
                    fit_attr("tackling", "Tackling", 0.25, 0.45),
                    fit_attr("marking", "Marking", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("stamina", "Stamina", 0.15, 0.25),
                ]
            }
        }
        (IdentityPreset::PragmaticGrind, PositionGroup::Midfield) => {
            &const {
                [
                    fit_attr("decisions", "Decisions", 0.25, 0.5),
                    fit_attr("stamina", "Stamina", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("passing", "Passing", 0.20, 0.35),
                    fit_attr("tackling", "Tackling", 0.15, 0.25),
                ]
            }
        }
        (IdentityPreset::PragmaticGrind, PositionGroup::Attack) => {
            &const {
                [
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("stamina", "Stamina", 0.15, 0.25),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("finishing", "Finishing", 0.25, 0.45),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                ]
            }
        }

        (IdentityPreset::Custom, PositionGroup::Goalkeeper) => {
            &const {
                [
                    fit_attr("goalkeeping", "Goalkeeping", 0.40, 0.5),
                    fit_attr("composure", "Composure", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("passing", "Passing", 0.10, 0.20),
                    fit_attr("work_rate", "Work Rate", 0.10, 0.20),
                ]
            }
        }
        (IdentityPreset::Custom, PositionGroup::Defence) => {
            &const {
                [
                    fit_attr("tackling", "Tackling", 0.25, 0.45),
                    fit_attr("marking", "Marking", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("pace", "Pace", 0.15, 0.25),
                ]
            }
        }
        (IdentityPreset::Custom, PositionGroup::Midfield) => {
            &const {
                [
                    fit_attr("passing", "Passing", 0.25, 0.45),
                    fit_attr("work_rate", "Work Rate", 0.20, 0.35),
                    fit_attr("stamina", "Stamina", 0.20, 0.35),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                    fit_attr("vision", "Vision", 0.15, 0.25),
                ]
            }
        }
        (IdentityPreset::Custom, PositionGroup::Attack) => {
            &const {
                [
                    fit_attr("finishing", "Finishing", 0.25, 0.45),
                    fit_attr("pace", "Pace", 0.20, 0.35),
                    fit_attr("dribbling", "Dribbling", 0.20, 0.35),
                    fit_attr("work_rate", "Work Rate", 0.15, 0.25),
                    fit_attr("decisions", "Decisions", 0.20, 0.35),
                ]
            }
        }
    }
}

fn fit_delta(
    player: &Player,
    club_identity: &ClubIdentity,
    baseline: &IdentityFitBaseline,
) -> (f32, f32, f32) {
    let group = player.position.group();
    let profile = identity_fit_profile(club_identity, group);
    // Scale expectations to the player's overall level relative to the league
    // positional baseline so a strong Tier 1 player is judged against Tier 1
    // peers and a Tier 2 player is not automatically labelled Misaligned.
    let ability_tenths = f32::from(player.hidden.current_ability) / 10.0;
    let level_shift = (ability_tenths - baseline.average_ability_tenths(group)) * 0.5;
    let mut role_delta = 0.0f32;
    for attribute in profile {
        let actual = fit_attribute_value(player.attributes, attribute.code);
        let expected =
            baseline.attribute(group, attribute.code) + attribute.expected_offset + level_shift;
        role_delta += attribute.weight * (actual - expected);
    }
    let (ethos_rank, _) = ethos_age_assessment(club_identity.squad_ethos, player.age);
    let ethos_adjust = match ethos_rank {
        2 => 0.35,
        1 => 0.0,
        _ => -0.5,
    };
    let adjusted = role_delta + ethos_adjust;
    (role_delta, ethos_adjust, adjusted)
}

fn fit_tier_from_delta(delta: f32) -> IdentityFitTier {
    if delta >= 1.0 {
        IdentityFitTier::StrongFit
    } else if delta >= 0.0 {
        IdentityFitTier::GoodFit
    } else {
        IdentityFitTier::Neutral
    }
}

fn fit_attribute_reason(
    player: &Player,
    club_identity: &ClubIdentity,
    tier: IdentityFitTier,
) -> String {
    let group = player.position.group();
    let profile = identity_fit_profile(club_identity, group);
    let mut indices: Vec<usize> = (0..profile.len()).collect();
    indices.sort_by(|first, second| {
        profile[*second]
            .weight
            .partial_cmp(&profile[*first].weight)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| profile[*first].code.cmp(profile[*second].code))
    });
    let first = profile[indices[0]];
    let second = profile[indices[1]];
    let first_value = fit_attribute_value(player.attributes, first.code) as u8;
    let second_value = fit_attribute_value(player.attributes, second.code) as u8;
    let position = match group {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    };
    let fit_phrase = if tier == IdentityFitTier::Neutral {
        "only partly fit"
    } else {
        "fit"
    };
    format!(
        "{position} {} {first_value} & {} {second_value} {fit_phrase} {}",
        first.label,
        second.label,
        club_identity.preset.label()
    )
}

pub(crate) fn ethos_age_assessment(ethos: SquadEthos, age: u8) -> (u8, String) {
    match ethos {
        SquadEthos::YouthFirst => {
            let label = ethos.label();
            if age <= 23 {
                (2, format!("Age {age} fits {label}"))
            } else if age <= 25 {
                (1, format!("Age {age} is workable for {label}"))
            } else {
                (0, format!("Age {age} drifts from {label}"))
            }
        }
        SquadEthos::BalancedCore => {
            let label = ethos.label();
            if (22..=29).contains(&age) {
                (2, format!("Age {age} fits {label}"))
            } else if (20..=31).contains(&age) {
                (1, format!("Age {age} is workable for {label}"))
            } else {
                (0, format!("Age {age} drifts from {label}"))
            }
        }
        SquadEthos::WinNow => {
            let label = ethos.label();
            if age >= 27 {
                (2, format!("Age {age} fits {label}"))
            } else if age >= 24 {
                (1, format!("Age {age} is workable for {label}"))
            } else {
                (0, format!("Age {age} drifts from {label}"))
            }
        }
    }
}

/// Pre-calibration match-axis measurement kept only to reproduce the AI
/// weekly identity perk that simulation balance was tuned against.
pub(crate) fn legacy_measure_match_axes(
    tactics: Tactics,
    stats: &TeamMatchStats,
    possession_percent: f32,
) -> TacticalAxes {
    let mut possession_tactics = match tactics.passing {
        PassingStyle::Short => 84.0,
        PassingStyle::Mixed => 54.0,
        PassingStyle::Direct => 24.0,
    };
    possession_tactics += match tactics.mentality {
        Mentality::Defensive => -4.0,
        Mentality::Balanced => 0.0,
        Mentality::Attacking => 4.0,
        Mentality::Overload => 8.0,
    };
    let possession_actual = normalize(possession_percent, 28.0, 72.0);
    let possession = axis_from_f32(0.72 * possession_tactics + 0.28 * possession_actual);

    let mut pressing_tactics = match tactics.pressing {
        Pressing::Low => 26.0,
        Pressing::Normal => 50.0,
        Pressing::High => 82.0,
    };
    pressing_tactics += match tactics.mentality {
        Mentality::Defensive => -3.0,
        Mentality::Balanced => 0.0,
        Mentality::Attacking => 4.0,
        Mentality::Overload => 8.0,
    };
    let challenges = f32::from(stats.tackles_won) + f32::from(stats.interceptions);
    let pressing_actual = 0.45 * normalize(f32::from(stats.fouls), 6.0, 18.0)
        + 0.55 * normalize(challenges, 22.0, 58.0);
    let pressing = axis_from_f32(0.72 * pressing_tactics + 0.28 * pressing_actual);

    let mut tempo_tactics = match tactics.mentality {
        Mentality::Defensive => 28.0,
        Mentality::Balanced => 45.0,
        Mentality::Attacking => 68.0,
        Mentality::Overload => 86.0,
    };
    tempo_tactics += match tactics.passing {
        PassingStyle::Short => -6.0,
        PassingStyle::Mixed => 0.0,
        PassingStyle::Direct => 10.0,
    };
    if tactics.pressing == Pressing::High {
        tempo_tactics += 4.0;
    }
    let shots = normalize(f32::from(stats.shots), 5.0, 22.0);
    let dribbles = normalize(f32::from(stats.dribbles), 4.0, 18.0);
    let tempo_actual = 0.60 * shots + 0.40 * dribbles;
    let tempo = axis_from_f32(0.72 * tempo_tactics + 0.28 * tempo_actual);

    let mut risk_tactics = match tactics.mentality {
        Mentality::Defensive => 22.0,
        Mentality::Balanced => 45.0,
        Mentality::Attacking => 72.0,
        Mentality::Overload => 90.0,
    };
    if tactics.passing == PassingStyle::Direct {
        risk_tactics += 4.0;
    }
    let xg = normalize(stats.xg, 0.5, 2.6);
    let risk_actual = 0.55 * shots + 0.45 * xg;
    let attacking_risk = axis_from_f32(0.72 * risk_tactics + 0.28 * risk_actual);

    TacticalAxes::new(possession, pressing, tempo, attacking_risk)
}

/// The pre-calibration target maps used by AI squad-building tie-breaks.
///
/// Identity targets now track the match engine's real output range, which is
/// lower than the original abstract 0–100 maps. AI transfer volume and club
/// finances are calibrated against the old tie-break ordering, so keep that
/// narrow preference stable while player-facing fit uses the calibrated axes.
pub(crate) const fn legacy_ai_axes(preset: IdentityPreset) -> TacticalAxes {
    match preset {
        IdentityPreset::FullPitchDomination => TacticalAxes::new(80, 76, 64, 72),
        IdentityPreset::VerticalGegenpress => TacticalAxes::new(34, 88, 86, 80),
        IdentityPreset::ControlledPossession => TacticalAxes::new(88, 40, 38, 40),
        IdentityPreset::AbsorbAndAmbush => TacticalAxes::new(30, 30, 48, 28),
        IdentityPreset::RelentlessAttack => TacticalAxes::new(60, 82, 86, 92),
        IdentityPreset::PragmaticGrind => TacticalAxes::new(48, 48, 45, 42),
        IdentityPreset::Custom => TacticalAxes::balanced(),
    }
}

pub(crate) fn legacy_ai_identity_fit_tier(
    player: &Player,
    club_identity: &ClubIdentity,
) -> IdentityFitTier {
    let affinity = player_axis_affinity(player);
    let axes = legacy_ai_axes(club_identity.preset);
    let gaps = IdentityAxis::ALL.map(|axis| axis.value(affinity).abs_diff(axis.value(axes)));
    let close_count = gaps.iter().filter(|gap| **gap <= 15).count();
    let strong_count = gaps.iter().filter(|gap| **gap <= 9).count();
    let (ethos_rank, _) = ethos_age_assessment(club_identity.squad_ethos, player.age);
    if strong_count >= 2 && close_count >= 3 && ethos_rank >= 1 {
        IdentityFitTier::StrongFit
    } else if (close_count >= 2 && ethos_rank >= 1)
        || (strong_count >= 2 && close_count >= 3)
        || close_count >= 3
    {
        IdentityFitTier::GoodFit
    } else {
        IdentityFitTier::Neutral
    }
}

/// Deterministic fit tier without building explanation strings.
pub fn identity_fit_tier(player: &Player, club_identity: &ClubIdentity) -> IdentityFitTier {
    identity_fit_tier_with_baseline(
        player,
        club_identity,
        &IdentityFitBaseline::for_player_level(player),
    )
}

/// Position-aware fit tier graded against explicit positional baselines.
pub fn identity_fit_tier_with_baseline(
    player: &Player,
    club_identity: &ClubIdentity,
    baseline: &IdentityFitBaseline,
) -> IdentityFitTier {
    let (_, _, adjusted) = fit_delta(player, club_identity, baseline);
    fit_tier_from_delta(adjusted)
}

/// Numeric fit score (0–100) relative to positional baselines and squad ethos.
pub fn identity_fit_score(player: &Player, club_identity: &ClubIdentity) -> u8 {
    identity_fit_score_with_baseline(
        player,
        club_identity,
        &IdentityFitBaseline::for_player_level(player),
    )
}

/// Numeric fit score using explicit positional baselines.
pub fn identity_fit_score_with_baseline(
    player: &Player,
    club_identity: &ClubIdentity,
    baseline: &IdentityFitBaseline,
) -> u8 {
    let (_, _, adjusted) = fit_delta(player, club_identity, baseline);
    (60.0 + adjusted * 12.5).round().clamp(0.0, 100.0) as u8
}

/// Role-aware tactical alignment score (0–100) without the ethos adjustment.
pub fn identity_fit_tactical_score(
    player: &Player,
    club_identity: &ClubIdentity,
    baseline: &IdentityFitBaseline,
) -> u8 {
    let (role_delta, _, _) = fit_delta(player, club_identity, baseline);
    (60.0 + role_delta * 12.5).round().clamp(0.0, 100.0) as u8
}

/// Deterministic, explainable position-aware fit against explicit baselines.
pub fn evaluate_identity_fit_with_baseline(
    player: &Player,
    club_identity: &ClubIdentity,
    baseline: &IdentityFitBaseline,
) -> IdentityFit {
    let (_, _, adjusted) = fit_delta(player, club_identity, baseline);
    let tier = fit_tier_from_delta(adjusted);
    let (_, ethos_reason) = ethos_age_assessment(club_identity.squad_ethos, player.age);
    let reasons = vec![
        fit_attribute_reason(player, club_identity, tier),
        ethos_reason,
    ];
    IdentityFit { tier, reasons }
}

/// Deterministic, explainable fit of a player against a club identity.
pub fn evaluate_identity_fit(player: &Player, club_identity: &ClubIdentity) -> IdentityFit {
    evaluate_identity_fit_with_baseline(
        player,
        club_identity,
        &IdentityFitBaseline::for_player_level(player),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::match_engine::{simulate_match, MatchConfig, MatchTeam};
    use crate::{generate_world, WorldGenConfig};
    use std::collections::HashSet;

    fn sample_stats(tactics: Tactics) -> TeamMatchStats {
        let mut shots = match tactics.mentality {
            Mentality::Defensive => 10,
            Mentality::Balanced => 11,
            Mentality::Attacking => 13,
            Mentality::Overload => 15,
        };
        if tactics.passing == PassingStyle::Direct {
            shots += 1;
        }
        TeamMatchStats {
            shots,
            shots_on_target: shots / 2,
            xg: match tactics.mentality {
                Mentality::Defensive => 1.1,
                Mentality::Balanced => 1.3,
                Mentality::Attacking => 1.6,
                Mentality::Overload => 1.8,
            },
            fouls: match tactics.pressing {
                Pressing::Low => 2,
                Pressing::Normal => 3,
                Pressing::High => 5,
            },
            tackles_won: match tactics.pressing {
                Pressing::Low => 6,
                Pressing::Normal => 7,
                Pressing::High => 8,
            },
            interceptions: match tactics.pressing {
                Pressing::Low => 6,
                Pressing::Normal => 8,
                Pressing::High => 11,
            },
            dribbles: match tactics.passing {
                PassingStyle::Short => 14,
                PassingStyle::Mixed => 16,
                PassingStyle::Direct => 16,
            },
            ..TeamMatchStats::default()
        }
    }

    fn possession_for(tactics: Tactics) -> f32 {
        let base = match tactics.passing {
            PassingStyle::Short => 55.0,
            PassingStyle::Mixed => 49.0,
            PassingStyle::Direct => 42.0,
        };
        base + match tactics.mentality {
            Mentality::Defensive => 2.0,
            Mentality::Balanced => 0.0,
            Mentality::Attacking => -1.0,
            Mentality::Overload => -2.0,
        }
    }

    fn clashing_tactics(preset: IdentityPreset, formation: Formation) -> Tactics {
        match preset {
            IdentityPreset::AbsorbAndAmbush => Tactics::new(
                formation,
                Mentality::Overload,
                PassingStyle::Short,
                Pressing::High,
            ),
            IdentityPreset::ControlledPossession => Tactics::new(
                formation,
                Mentality::Overload,
                PassingStyle::Direct,
                Pressing::High,
            ),
            IdentityPreset::FullPitchDomination => Tactics::new(
                formation,
                Mentality::Defensive,
                PassingStyle::Direct,
                Pressing::Low,
            ),
            IdentityPreset::PragmaticGrind => Tactics::new(
                formation,
                Mentality::Overload,
                PassingStyle::Direct,
                Pressing::High,
            ),
            IdentityPreset::RelentlessAttack => Tactics::new(
                formation,
                Mentality::Defensive,
                PassingStyle::Short,
                Pressing::Low,
            ),
            IdentityPreset::VerticalGegenpress => Tactics::new(
                formation,
                Mentality::Balanced,
                PassingStyle::Short,
                Pressing::Low,
            ),
            IdentityPreset::Custom => unreachable!(),
        }
    }

    fn league_average_clubs(world: &World) -> (ClubId, ClubId) {
        let mut ranked: Vec<(ClubId, f64)> = world
            .clubs_in_league(1)
            .map(|club| {
                let players: Vec<&Player> = world.senior_players_of_club(club.id).collect();
                let average = players
                    .iter()
                    .map(|player| f64::from(player.hidden.current_ability))
                    .sum::<f64>()
                    / players.len().max(1) as f64;
                (club.id, average)
            })
            .collect();
        ranked.sort_by(|first, second| {
            first
                .1
                .partial_cmp(&second.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| first.0.cmp(&second.0))
        });
        let league_average =
            ranked.iter().map(|(_, ability)| ability).sum::<f64>() / ranked.len() as f64;
        ranked.sort_by(|first, second| {
            (first.1 - league_average)
                .abs()
                .partial_cmp(&(second.1 - league_average).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| first.0.cmp(&second.0))
        });
        let first = ranked[0].0;
        let second = ranked
            .iter()
            .find(|(club_id, _)| *club_id != first)
            .map_or(first, |(club_id, _)| *club_id);
        (first, second)
    }

    fn team_usage(world: &World, team: &MatchTeam) -> (f32, u16, u16) {
        let mut age_sum = 0.0f32;
        let mut u23_minutes = 0u16;
        let mut total_minutes = 0u16;
        for player_id in &team.starters {
            let Some(player) = world.player(*player_id) else {
                continue;
            };
            age_sum += f32::from(player.age);
            total_minutes = total_minutes.saturating_add(90);
            if player.age <= 23 {
                u23_minutes = u23_minutes.saturating_add(90);
            }
        }
        let average_age = if team.starters.is_empty() {
            0.0
        } else {
            age_sum / team.starters.len() as f32
        };
        (average_age, u23_minutes, total_minutes)
    }

    #[test]
    fn ai_matchday_tactics_follow_identity_and_context() {
        let formation = Formation::FourThreeThree;
        let expected = [
            (
                IdentityPreset::FullPitchDomination,
                Mentality::Attacking,
                PassingStyle::Short,
                Pressing::High,
                Marking::Mixed,
            ),
            (
                IdentityPreset::VerticalGegenpress,
                Mentality::Attacking,
                PassingStyle::Direct,
                Pressing::High,
                Marking::ManMarking,
            ),
            (
                IdentityPreset::ControlledPossession,
                Mentality::Balanced,
                PassingStyle::Short,
                Pressing::Normal,
                Marking::Zonal,
            ),
            (
                IdentityPreset::AbsorbAndAmbush,
                Mentality::Defensive,
                PassingStyle::Direct,
                Pressing::Low,
                Marking::Zonal,
            ),
            (
                IdentityPreset::RelentlessAttack,
                Mentality::Attacking,
                PassingStyle::Mixed,
                Pressing::High,
                Marking::ManMarking,
            ),
            (
                IdentityPreset::PragmaticGrind,
                Mentality::Balanced,
                PassingStyle::Mixed,
                Pressing::Normal,
                Marking::Mixed,
            ),
        ];
        for (preset, mentality, passing, pressing, marking) in expected {
            let identity = ClubIdentity::from_preset(preset, SquadEthos::BalancedCore);
            let tactics = ai_tactics_for_identity(&identity, formation, 0);
            assert_eq!(tactics.formation, formation);
            assert_eq!(tactics.mentality, mentality, "{}", preset.label());
            assert_eq!(tactics.passing, passing, "{}", preset.label());
            assert_eq!(tactics.pressing, pressing, "{}", preset.label());
            assert_eq!(tactics.marking, marking, "{}", preset.label());
        }

        let controlled = ClubIdentity::from_preset(
            IdentityPreset::ControlledPossession,
            SquadEthos::BalancedCore,
        );
        let favourite = ai_tactics_for_identity(&controlled, formation, 5);
        assert_eq!(favourite.mentality, Mentality::Attacking);
        assert_eq!(favourite.passing, PassingStyle::Short);
        assert_eq!(favourite.pressing, Pressing::Normal);
        assert_eq!(favourite.marking, Marking::Zonal);
        let underdog = ai_tactics_for_identity(&controlled, formation, -5);
        assert_eq!(underdog.mentality, Mentality::Defensive);
        assert_eq!(underdog.passing, PassingStyle::Short);
        assert_eq!(underdog.pressing, Pressing::Normal);
        assert_eq!(underdog.marking, Marking::Zonal);
        // Clamped at the ends of the mentality ladder.
        let maxed = ai_tactics_for_identity(
            &ClubIdentity::from_preset(IdentityPreset::RelentlessAttack, SquadEthos::BalancedCore),
            formation,
            9,
        );
        assert_eq!(maxed.mentality, Mentality::Overload);
        assert_eq!(maxed.marking, Marking::ManMarking);

        let custom = ClubIdentity::new(
            IdentityPreset::Custom,
            TacticalAxes::new(80, 80, 70, 80),
            SquadEthos::BalancedCore,
        );
        let custom_tactics = ai_tactics_for_identity(&custom, formation, 0);
        assert_eq!(custom_tactics.mentality, Mentality::Overload);
        assert_eq!(custom_tactics.passing, PassingStyle::Short);
        assert_eq!(custom_tactics.pressing, Pressing::High);
        assert_eq!(custom_tactics.marking, Marking::ManMarking);

        for preset in IdentityPreset::ALL {
            let identity = ClubIdentity::from_preset(preset, SquadEthos::BalancedCore);
            let matching = preset.representative_tactics(formation);
            let aligned = tactical_fit_score(&identity, matching);
            let wrong_marking = if matching.marking == Marking::Zonal {
                Marking::ManMarking
            } else {
                Marking::Zonal
            };
            let mismatched = tactical_fit_score(&identity, matching.marking(wrong_marking));
            assert!(
                aligned >= mismatched + 10,
                "{} aligned {aligned} vs mismatched {mismatched}",
                preset.label()
            );
            assert_eq!(
                marking_fit_penalty(&identity, matching.marking(wrong_marking)),
                10,
                "{} marking fit penalty",
                preset.label()
            );
        }
    }

    #[test]
    fn presets_split_marking_styles_evenly() {
        let mut counts = [0u8; 3];
        for preset in IdentityPreset::ALL {
            let index = match preset.preferred_marking() {
                Marking::Zonal => 0,
                Marking::Mixed => 1,
                Marking::ManMarking => 2,
            };
            counts[index] += 1;
        }
        assert_eq!(counts, [2, 2, 2]);
    }

    #[test]
    fn presets_have_distinct_target_axes() {
        let mut seen = HashSet::new();
        for preset in IdentityPreset::ALL {
            assert!(seen.insert(preset.axes().values()), "{}", preset.label());
            assert!(preset.axes().is_valid());
            assert!(!preset.in_possession().is_empty());
            assert!(!preset.out_of_possession().is_empty());
        }
        assert_eq!(seen.len(), 6);
    }

    #[test]
    fn matching_tactics_beat_clashing_tactics_for_every_preset() {
        let formation = Formation::FourThreeThree;
        for preset in IdentityPreset::ALL {
            let identity = ClubIdentity::from_preset(preset, SquadEthos::BalancedCore);
            let matching = preset.representative_tactics(formation);
            let matching_axes =
                measure_match_axes(matching, &sample_stats(matching), possession_for(matching));
            let matching_score = matching_axes.alignment_score(identity.axes);

            let clashing = clashing_tactics(preset, formation);
            let clashing_axes =
                measure_match_axes(clashing, &sample_stats(clashing), possession_for(clashing));
            let clashing_score = clashing_axes.alignment_score(identity.axes);
            assert!(
                matching_score >= 75,
                "{} matching score {matching_score}",
                preset.label()
            );
            assert!(
                clashing_score <= 70,
                "{} clashing score {clashing_score}",
                preset.label()
            );
            assert!(
                matching_score > clashing_score + 12,
                "{} matching {matching_score} vs clashing {clashing_score}",
                preset.label()
            );
        }
    }

    #[test]
    fn simulated_matches_confirm_matching_tactics_score_above_clashing_ones() {
        let world = generate_world(&WorldGenConfig::default());
        let (club_id, opponent_id) = league_average_clubs(&world);
        let formation = Formation::FourThreeThree;
        let opponent_tactics = Tactics::with_formation(Formation::FourFourTwo);
        let opponent = MatchTeam::from_world(&world, opponent_id, opponent_tactics)
            .expect("league-average opponent");

        for preset in IdentityPreset::ALL {
            let identity = ClubIdentity::from_preset(preset, SquadEthos::BalancedCore);
            let matching_tactics = preset.representative_tactics(formation);
            let clashing_tactics = clashing_tactics(preset, formation);
            let matching_team = MatchTeam::from_world(&world, club_id, matching_tactics)
                .expect("league-average matching squad");
            let clashing_team = MatchTeam::from_world(&world, club_id, clashing_tactics)
                .expect("league-average clashing squad");
            let usage = team_usage(&world, &matching_team);

            let mut matching_total = 0u32;
            let mut clashing_total = 0u32;
            let seeds = [3u64, 17, 29, 41, 53, 71, 89, 101];
            for seed in seeds {
                let report = simulate_match(MatchConfig::new(
                    seed,
                    matching_team.clone(),
                    opponent.clone(),
                ))
                .expect("matching match");
                let pulse = build_match_identity_pulse(
                    club_id,
                    &identity,
                    matching_tactics,
                    &report.stats.home,
                    report.stats.home_possession_percent(),
                    usage.0,
                    usage.1,
                    usage.2,
                );
                matching_total += u32::from(pulse.alignment_score);

                let report = simulate_match(MatchConfig::new(
                    seed,
                    clashing_team.clone(),
                    opponent.clone(),
                ))
                .expect("clashing match");
                let pulse = build_match_identity_pulse(
                    club_id,
                    &identity,
                    clashing_tactics,
                    &report.stats.home,
                    report.stats.home_possession_percent(),
                    usage.0,
                    usage.1,
                    usage.2,
                );
                clashing_total += u32::from(pulse.alignment_score);
            }
            let sample = seeds.len() as u32;
            let matching_average = matching_total / sample;
            let clashing_average = clashing_total / sample;
            assert!(
                matching_average >= 78,
                "{} matching average {matching_average}",
                preset.label()
            );
            assert!(
                matching_average >= clashing_average + 10,
                "{} matching {matching_average} vs clashing {clashing_average}",
                preset.label()
            );
        }
    }

    #[test]
    fn outcome_possession_uses_the_engine_band() {
        let stats = TeamMatchStats {
            shots: 20,
            shots_on_target: 9,
            xg: 2.4,
            dribbles: 16,
            fouls: 4,
            tackles_won: 8,
            interceptions: 10,
            ..TeamMatchStats::default()
        };
        let axes = measure_outcome_axes(&stats, 41.0);
        assert!(
            axes.possession >= 30,
            "41% possession collapsed to {}",
            axes.possession
        );
        assert!(axes.tempo >= 75, "20 shots tempo {}", axes.tempo);
        assert!(
            axes.attacking_risk >= 75,
            "20 shots / 2.4 xG risk {}",
            axes.attacking_risk
        );
    }

    #[test]
    fn pulse_splits_intent_outcome_and_verdict() {
        let identity =
            ClubIdentity::from_preset(IdentityPreset::RelentlessAttack, SquadEthos::BalancedCore);
        let matching = identity
            .preset
            .representative_tactics(Formation::FourThreeThree);
        let pulse = build_match_identity_pulse(
            1,
            &identity,
            matching,
            &sample_stats(matching),
            possession_for(matching),
            25.5,
            180,
            990,
        );
        assert!(pulse.intent_score >= 70, "intent {}", pulse.intent_score);
        assert!(pulse.outcome_score >= 65, "outcome {}", pulse.outcome_score);
        assert_eq!(pulse.tactics, matching);
        assert!(!pulse.verdict_detail.is_empty());

        let conservative = Tactics::new(
            Formation::FourThreeThree,
            Mentality::Balanced,
            PassingStyle::Mixed,
            Pressing::Normal,
        );
        let pulse = build_match_identity_pulse(
            1,
            &identity,
            conservative,
            &sample_stats(conservative),
            possession_for(conservative),
            25.5,
            180,
            990,
        );
        assert!(pulse.intent_score < 70, "intent {}", pulse.intent_score);
        assert_eq!(pulse.verdict, IdentityVerdict::TacticalMismatch);
        assert!(pulse
            .verdict_detail
            .contains("too conservative for Relentless Attack"));
    }

    #[test]
    fn alignment_penalises_multiple_off_target_axes() {
        let identity = ClubIdentity::from_preset(
            IdentityPreset::ControlledPossession,
            SquadEthos::BalancedCore,
        );
        let actual = TacticalAxes::new(51, 55, 45, 45);
        let tactical = actual.alignment_score(identity.axes);
        assert!(
            (50..=80).contains(&tactical),
            "tactical alignment {tactical}"
        );
        let ethos = ethos_alignment(identity.squad_ethos, 25.5, 20.0);
        let overall = combine_alignment(tactical, ethos);
        assert!(
            (60..=82).contains(&overall),
            "overall alignment {overall} (tactical {tactical}, ethos {ethos})"
        );
    }

    #[test]
    fn fit_filter_is_selective_on_a_generated_world() {
        let world = generate_world(&WorldGenConfig::default());
        let identity = world.clubs[0]
            .identity
            .clone()
            .expect("generated club identity");
        let fitting = world
            .players
            .iter()
            .filter(|player| identity_fit_tier(player, &identity) != IdentityFitTier::Neutral)
            .count();
        assert!(fitting > 0, "some players should fit");
        assert!(
            fitting * 100 < world.players.len() * 50,
            "{fitting} of {} players fit; expected under 50%",
            world.players.len()
        );
    }

    #[test]
    fn role_profiles_are_position_aware_for_keepers_and_defenders() {
        let world = generate_world(&WorldGenConfig::default());
        let baseline = IdentityFitBaseline::for_league(&world, 1);
        for preset in IdentityPreset::ALL {
            let identity = ClubIdentity::from_preset(preset, SquadEthos::BalancedCore);
            let gk_profile = identity_fit_profile(&identity, PositionGroup::Goalkeeper);
            assert!(!gk_profile
                .iter()
                .any(|attribute| attribute.code == "finishing"));
            assert!(!gk_profile
                .iter()
                .any(|attribute| attribute.code == "tackling"));
            let passing = gk_profile
                .iter()
                .find(|attribute| attribute.code == "passing");
            if let Some(passing) = passing {
                assert!(passing.weight <= 0.15);
                let base_passing = baseline.attribute(PositionGroup::Goalkeeper, "passing");
                let expected = base_passing + passing.expected_offset;
                assert!(
                    expected <= base_passing + 0.5,
                    "{preset:?} GK passing target {expected} inflated above baseline {base_passing}"
                );
                assert!(expected < 10.0, "{preset:?} GK passing target {expected}");
            }
            let def_profile = identity_fit_profile(&identity, PositionGroup::Defence);
            assert!(!def_profile
                .iter()
                .any(|attribute| attribute.code == "finishing"));
        }

        // A keeper's finishing and an outfield passing target must not drive fit.
        let identity =
            ClubIdentity::from_preset(IdentityPreset::RelentlessAttack, SquadEthos::BalancedCore);
        let keeper = world
            .players
            .iter()
            .find(|player| player.position == Position::Goalkeeper && player.club_id.is_some())
            .expect("keeper");
        let mut low_finishing = keeper.clone();
        low_finishing.attributes.finishing = 1;
        let mut high_finishing = keeper.clone();
        high_finishing.attributes.finishing = 20;
        let baseline = IdentityFitBaseline::for_league(&world, 1);
        assert_eq!(
            identity_fit_score_with_baseline(&low_finishing, &identity, &baseline),
            identity_fit_score_with_baseline(&high_finishing, &identity, &baseline)
        );
        let fit = evaluate_identity_fit_with_baseline(keeper, &identity, &baseline);
        assert!(!fit.reasons[0].contains("Finishing"));
        assert!(fit.reasons[0].starts_with("GK "));

        let centre_back = world
            .players
            .iter()
            .find(|player| player.position == Position::CentreBack && player.club_id.is_some())
            .expect("centre-back");
        let mut low = centre_back.clone();
        low.attributes.finishing = 1;
        let mut high = centre_back.clone();
        high.attributes.finishing = 20;
        assert_eq!(
            identity_fit_score_with_baseline(&low, &identity, &baseline),
            identity_fit_score_with_baseline(&high, &identity, &baseline)
        );
        let fit = evaluate_identity_fit_with_baseline(centre_back, &identity, &baseline);
        assert!(fit.reasons[0].starts_with("DEF "));
        assert!(!fit.reasons[0].contains("Finishing"));
    }

    #[test]
    fn seeded_tier_squads_have_a_mix_of_fit_tiers() {
        let world = generate_world(&WorldGenConfig::default());
        for (club_id, label) in [(1u32, "tier 1"), (21u32, "tier 2")] {
            let club = world.club(club_id).expect("club");
            let identity = club.identity.clone().expect("identity");
            let baseline = IdentityFitBaseline::for_league(&world, club.league_id);
            let mut strong = 0;
            let mut good = 0;
            let mut neutral = 0;
            let mut total = 0;
            for player in world.senior_players_of_club(club_id) {
                total += 1;
                match evaluate_identity_fit_with_baseline(player, &identity, &baseline).tier {
                    IdentityFitTier::StrongFit => strong += 1,
                    IdentityFitTier::GoodFit => good += 1,
                    IdentityFitTier::Neutral => neutral += 1,
                }
            }
            assert!(total > 0);
            assert!(
                strong > 0 && good > 0 && neutral > 0,
                "{label} fit tiers were {strong}/{good}/{neutral}"
            );
        }
    }

    #[test]
    fn zero_scores_never_emit_executed_to_plan() {
        let identity =
            ClubIdentity::from_preset(IdentityPreset::PragmaticGrind, SquadEthos::BalancedCore);
        let tactics = Tactics::default();
        let (verdict, detail) = build_identity_verdict(
            &identity,
            tactics,
            TacticalAxes::balanced(),
            TacticalAxes::balanced(),
            0,
            0,
        );
        assert_eq!(verdict, IdentityVerdict::Legacy);
        assert!(!detail.is_empty());
        assert_ne!(verdict, IdentityVerdict::ExecutedToPlan);
    }

    #[test]
    fn pulse_tags_are_concise_and_structured() {
        let identity =
            ClubIdentity::from_preset(IdentityPreset::PragmaticGrind, SquadEthos::BalancedCore);
        let tactics =
            IdentityPreset::RelentlessAttack.representative_tactics(Formation::FourFourTwo);
        let pulse = build_match_identity_pulse(
            1,
            &identity,
            tactics,
            &sample_stats(tactics),
            50.0,
            25.5,
            180,
            990,
        );
        assert!((2..=3).contains(&pulse.tags.len()));
        assert!(pulse.alignment_score <= 100);
        assert!(pulse.tags.iter().any(|tag| !tag.label().is_empty()));
    }

    #[test]
    fn fit_is_deterministic_and_explainable() {
        let world = generate_world(&WorldGenConfig::default());
        let identity =
            ClubIdentity::from_preset(IdentityPreset::FullPitchDomination, SquadEthos::YouthFirst);
        let player = world
            .players
            .iter()
            .filter(|player| player.age <= 22)
            .max_by_key(|player| {
                player.attributes.passing as u16
                    + player.attributes.work_rate as u16
                    + player.attributes.vision as u16
            })
            .expect("young midfielder exists");
        let first = evaluate_identity_fit(player, &identity);
        let second = evaluate_identity_fit(player, &identity);
        assert_eq!(first, second);
        assert!(!first.reasons.is_empty());
        assert!(first.reasons.len() <= 2);
        assert_ne!(first.tier, IdentityFitTier::Neutral);
        assert!(first
            .reasons
            .iter()
            .any(|reason| reason.contains("Full-Pitch Domination")));
        assert!(first
            .reasons
            .iter()
            .any(|reason| reason.contains(&format!("Age {}", player.age))));
    }

    #[test]
    fn season_profile_tracks_accumulated_samples() {
        let identity =
            ClubIdentity::from_preset(IdentityPreset::PragmaticGrind, SquadEthos::BalancedCore);
        let tactics = IdentityPreset::PragmaticGrind.representative_tactics(Formation::FourFourTwo);
        let axes = measure_outcome_axes(&sample_stats(tactics), possession_for(tactics));
        let mut accumulator = SeasonStyleAccumulator::default();
        for _ in 0..6 {
            accumulator.record(axes, 25.5, 180, 990);
        }
        let profile = season_style_profile(&identity, Some(&accumulator));
        assert_eq!(profile.matches, 6);
        assert!(profile.alignment_score >= 75);
        assert!(profile.perk_active);
        assert!((profile.average_xi_age - 25.5).abs() < 0.05);
    }
}
