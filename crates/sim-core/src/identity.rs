//! Club identity, tactical style measurement, and transparent player fit.
//!
//! Identity is deliberately descriptive, not a hidden modifier: a club chooses
//! a preset (or custom axes), the match engine stays untouched, and the career
//! measures how closely the actual pitch style follows the intended map. Every
//! number can be traced back to tactics, match statistics, and squad age.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::attributes::{Position, PositionGroup};
use crate::match_engine::{Formation, Mentality, PassingStyle, Pressing, Tactics, TeamMatchStats};
use crate::world::{ClubId, NationId, Player, World};

/// The six coherent club styles plus the custom bucket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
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
    pub const fn axes(self) -> TacticalAxes {
        match self {
            Self::FullPitchDomination => TacticalAxes {
                possession: 80,
                pressing: 76,
                tempo: 64,
                attacking_risk: 72,
            },
            Self::VerticalGegenpress => TacticalAxes {
                possession: 34,
                pressing: 88,
                tempo: 86,
                attacking_risk: 80,
            },
            Self::ControlledPossession => TacticalAxes {
                possession: 88,
                pressing: 40,
                tempo: 38,
                attacking_risk: 40,
            },
            Self::AbsorbAndAmbush => TacticalAxes {
                possession: 30,
                pressing: 30,
                tempo: 48,
                attacking_risk: 28,
            },
            Self::RelentlessAttack => TacticalAxes {
                possession: 60,
                pressing: 82,
                tempo: 86,
                attacking_risk: 92,
            },
            Self::PragmaticGrind => TacticalAxes {
                possession: 48,
                pressing: 48,
                tempo: 45,
                attacking_risk: 42,
            },
            Self::Custom => TacticalAxes::balanced(),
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
        Tactics::new(formation, mentality, passing, pressing)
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

/// One completed match measured against a club's identity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchIdentityPulse {
    pub club_id: ClubId,
    pub preset: IdentityPreset,
    pub alignment_score: u8,
    pub tactical_alignment: u8,
    pub ethos_alignment: u8,
    pub axes: TacticalAxes,
    pub tags: Vec<IdentityTag>,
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
        if ((club_id as usize) + formation_code_index(formation)) % 5 == 0 {
            SquadEthos::BalancedCore
        } else {
            SquadEthos::WinNow
        }
    } else if reputation <= 8 {
        if ((club_id as usize) + formation_code_index(formation)) % 4 == 0 {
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

/// Measure the actual four-axis style of one team from tactics and match stats.
///
/// Tactics carry the intent, while possession, fouls/recoveries, shots, and
/// chance quality nudge the realised numbers. This keeps the pulse legible and
/// independent of the match engine's underlying probability curves.
pub fn measure_match_axes(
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
    let axes = measure_match_axes(tactics, stats, possession_percent);
    let tactical_alignment = axes.alignment_score(identity.axes);
    let u23_percent = if total_minutes == 0 {
        0.0
    } else {
        f32::from(u23_minutes) / f32::from(total_minutes) * 100.0
    };
    let ethos_alignment = ethos_alignment(identity.squad_ethos, average_xi_age, u23_percent);
    let alignment_score = combine_alignment(tactical_alignment, ethos_alignment);
    MatchIdentityPulse {
        club_id,
        preset: identity.preset,
        alignment_score,
        tactical_alignment,
        ethos_alignment,
        axes,
        tags: build_tags(axes, identity.axes),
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

fn fit_attribute_pair(preset: IdentityPreset, best_axis: IdentityAxis) -> &'static str {
    match preset {
        IdentityPreset::FullPitchDomination => "Passing & Work Rate",
        IdentityPreset::VerticalGegenpress => "Work Rate & Pace",
        IdentityPreset::ControlledPossession => "Passing & Vision",
        IdentityPreset::AbsorbAndAmbush => "Tackling & Decisions",
        IdentityPreset::RelentlessAttack => "Finishing & Pace",
        IdentityPreset::PragmaticGrind => "Decisions & Stamina",
        IdentityPreset::Custom => match best_axis {
            IdentityAxis::Possession => "Passing & Vision",
            IdentityAxis::Pressing => "Work Rate & Stamina",
            IdentityAxis::Tempo => "Pace & Dribbling",
            IdentityAxis::AttackingRisk => "Finishing & Composure",
        },
    }
}

fn ethos_age_assessment(ethos: SquadEthos, age: u8) -> (u8, String) {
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

fn fit_gaps(player: &Player, club_identity: &ClubIdentity) -> ([u8; 4], IdentityAxis) {
    let affinity = player_axis_affinity(player);
    let axes = IdentityAxis::ALL;
    let mut gaps = [0u8; 4];
    let mut best_axis = IdentityAxis::Possession;
    let mut best_gap = u8::MAX;
    for (index, axis) in axes.into_iter().enumerate() {
        let gap = axis
            .value(affinity)
            .abs_diff(axis.value(club_identity.axes));
        gaps[index] = gap;
        if gap < best_gap {
            best_gap = gap;
            best_axis = axis;
        }
    }
    (gaps, best_axis)
}

/// Deterministic fit tier without building explanation strings. Used by AI
/// squad-building so thousands of transfer candidates stay cheap.
pub fn identity_fit_tier(player: &Player, club_identity: &ClubIdentity) -> IdentityFitTier {
    let (gaps, _) = fit_gaps(player, club_identity);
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

/// Deterministic, explainable fit of a player against a club identity.
pub fn evaluate_identity_fit(player: &Player, club_identity: &ClubIdentity) -> IdentityFit {
    let (gaps, best_axis) = fit_gaps(player, club_identity);
    let close_count = gaps.iter().filter(|gap| **gap <= 15).count();
    let strong_count = gaps.iter().filter(|gap| **gap <= 9).count();
    let (ethos_rank, ethos_reason) = ethos_age_assessment(club_identity.squad_ethos, player.age);
    let preset_label = club_identity.preset.label();
    let attribute_pair = fit_attribute_pair(club_identity.preset, best_axis);

    let tier = if strong_count >= 2 && close_count >= 3 && ethos_rank >= 1 {
        IdentityFitTier::StrongFit
    } else if (close_count >= 2 && ethos_rank >= 1)
        || (strong_count >= 2 && close_count >= 3)
        || close_count >= 3
    {
        IdentityFitTier::GoodFit
    } else {
        IdentityFitTier::Neutral
    };

    let attribute_reason = if tier == IdentityFitTier::Neutral {
        format!("{attribute_pair} only partly fit {preset_label}")
    } else {
        format!("{attribute_pair} fit {preset_label}")
    };
    let reasons = vec![attribute_reason, ethos_reason];
    IdentityFit { tier, reasons }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate_world, WorldGenConfig};

    fn sample_stats(tactics: Tactics) -> TeamMatchStats {
        let mut stats = TeamMatchStats::default();
        stats.shots = match tactics.mentality {
            Mentality::Defensive => 7,
            Mentality::Balanced => 11,
            Mentality::Attacking => 15,
            Mentality::Overload => 18,
        };
        stats.shots_on_target = stats.shots / 2;
        stats.xg = match tactics.mentality {
            Mentality::Defensive => 0.8,
            Mentality::Balanced => 1.3,
            Mentality::Attacking => 1.8,
            Mentality::Overload => 2.1,
        };
        stats.fouls = match tactics.pressing {
            Pressing::Low => 8,
            Pressing::Normal => 12,
            Pressing::High => 17,
        };
        stats.tackles_won = match tactics.pressing {
            Pressing::Low => 12,
            Pressing::Normal => 16,
            Pressing::High => 21,
        };
        stats.interceptions = match tactics.pressing {
            Pressing::Low => 20,
            Pressing::Normal => 26,
            Pressing::High => 33,
        };
        stats.passes = match tactics.passing {
            PassingStyle::Short => 520,
            PassingStyle::Mixed => 420,
            PassingStyle::Direct => 330,
        };
        stats.passes_completed = stats.passes * 8 / 10;
        stats.dribbles = match tactics.passing {
            PassingStyle::Short => 7,
            PassingStyle::Mixed => 10,
            PassingStyle::Direct => 13,
        };
        stats
    }

    fn possession_for(tactics: Tactics) -> f32 {
        match tactics.passing {
            PassingStyle::Short => 61.0,
            PassingStyle::Mixed => 50.0,
            PassingStyle::Direct => 41.0,
        }
    }

    #[test]
    fn presets_have_distinct_target_axes() {
        let mut seen = std::collections::HashSet::new();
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

            let clashing = match preset {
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
            };
            let clashing_axes =
                measure_match_axes(clashing, &sample_stats(clashing), possession_for(clashing));
            let clashing_score = clashing_axes.alignment_score(identity.axes);
            assert!(
                matching_score >= 75,
                "{} matching score {matching_score}",
                preset.label()
            );
            assert!(
                clashing_score <= 68,
                "{} clashing score {clashing_score}",
                preset.label()
            );
            assert!(
                matching_score > clashing_score + 15,
                "{} matching {matching_score} vs clashing {clashing_score}",
                preset.label()
            );
        }
    }

    #[test]
    fn simulated_matches_confirm_matching_tactics_score_above_clashing_ones() {
        use crate::match_engine::{simulate_match, MatchConfig, MatchTeam};
        for preset in IdentityPreset::ALL {
            let identity = ClubIdentity::from_preset(preset, SquadEthos::BalancedCore);
            let formation = Formation::FourThreeThree;
            let matching_tactics = preset.representative_tactics(formation);
            let clashing_tactics = match preset {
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
            };
            let mut matching_total = 0u32;
            let mut clashing_total = 0u32;
            for seed in [3u64, 17, 29, 41, 53] {
                let opponent = MatchTeam::uniform(2, "Opponent", 12, Tactics::default());
                let matching_team = MatchTeam::uniform(1, "Style XI", 12, matching_tactics);
                let report = simulate_match(MatchConfig::new(
                    seed,
                    matching_team.clone(),
                    opponent.clone(),
                ))
                .expect("matching match");
                let pulse = build_match_identity_pulse(
                    1,
                    &identity,
                    matching_tactics,
                    &report.stats.home,
                    report.stats.home_possession_percent(),
                    25.5,
                    180,
                    990,
                );
                matching_total += u32::from(pulse.alignment_score);

                let clashing_team = MatchTeam::uniform(1, "Style XI", 12, clashing_tactics);
                let report = simulate_match(MatchConfig::new(seed, clashing_team, opponent))
                    .expect("clashing match");
                let pulse = build_match_identity_pulse(
                    1,
                    &identity,
                    clashing_tactics,
                    &report.stats.home,
                    report.stats.home_possession_percent(),
                    25.5,
                    180,
                    990,
                );
                clashing_total += u32::from(pulse.alignment_score);
            }
            let matching_average = matching_total / 5;
            let clashing_average = clashing_total / 5;
            assert!(
                matching_average >= 78,
                "{} matching average {matching_average}",
                preset.label()
            );
            assert!(
                matching_average >= clashing_average + 12,
                "{} matching {matching_average} vs clashing {clashing_average}",
                preset.label()
            );
        }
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
            (60..=75).contains(&tactical),
            "tactical alignment {tactical}"
        );
        let ethos = ethos_alignment(identity.squad_ethos, 25.5, 20.0);
        let overall = combine_alignment(tactical, ethos);
        assert!(
            (65..=78).contains(&overall),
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
            fitting * 100 < world.players.len() * 30,
            "{fitting} of {} players fit; expected under 30%",
            world.players.len()
        );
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
        let axes = measure_match_axes(tactics, &sample_stats(tactics), 50.0);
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
