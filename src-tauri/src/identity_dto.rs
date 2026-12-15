//! Typed IPC views for club identity, style maps, pulses, and player fit.

use serde::{Deserialize, Serialize};
use sim_core::{
    ActualStyleProfile, ClubIdentity, ClubIdentityHistoryEntry, Game, IdentityFit, IdentityFitTier,
    IdentityPreset, IdentityVerdict, MatchIdentityPulse, Player, SquadEthos, TacticalAxes,
};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IdentityPresetView {
    FullPitchDomination,
    VerticalGegenpress,
    ControlledPossession,
    AbsorbAndAmbush,
    RelentlessAttack,
    PragmaticGrind,
    Custom,
}

impl From<IdentityPreset> for IdentityPresetView {
    fn from(preset: IdentityPreset) -> Self {
        match preset {
            IdentityPreset::FullPitchDomination => Self::FullPitchDomination,
            IdentityPreset::VerticalGegenpress => Self::VerticalGegenpress,
            IdentityPreset::ControlledPossession => Self::ControlledPossession,
            IdentityPreset::AbsorbAndAmbush => Self::AbsorbAndAmbush,
            IdentityPreset::RelentlessAttack => Self::RelentlessAttack,
            IdentityPreset::PragmaticGrind => Self::PragmaticGrind,
            IdentityPreset::Custom => Self::Custom,
        }
    }
}

impl IdentityPresetView {
    pub fn parse(self) -> IdentityPreset {
        match self {
            Self::FullPitchDomination => IdentityPreset::FullPitchDomination,
            Self::VerticalGegenpress => IdentityPreset::VerticalGegenpress,
            Self::ControlledPossession => IdentityPreset::ControlledPossession,
            Self::AbsorbAndAmbush => IdentityPreset::AbsorbAndAmbush,
            Self::RelentlessAttack => IdentityPreset::RelentlessAttack,
            Self::PragmaticGrind => IdentityPreset::PragmaticGrind,
            Self::Custom => IdentityPreset::Custom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SquadEthosView {
    YouthFirst,
    BalancedCore,
    WinNow,
}

impl From<SquadEthos> for SquadEthosView {
    fn from(ethos: SquadEthos) -> Self {
        match ethos {
            SquadEthos::YouthFirst => Self::YouthFirst,
            SquadEthos::BalancedCore => Self::BalancedCore,
            SquadEthos::WinNow => Self::WinNow,
        }
    }
}

impl SquadEthosView {
    pub fn parse(self) -> SquadEthos {
        match self {
            Self::YouthFirst => SquadEthos::YouthFirst,
            Self::BalancedCore => SquadEthos::BalancedCore,
            Self::WinNow => SquadEthos::WinNow,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IdentityFitTierView {
    StrongFit,
    GoodFit,
    Neutral,
}

impl From<IdentityFitTier> for IdentityFitTierView {
    fn from(tier: IdentityFitTier) -> Self {
        match tier {
            IdentityFitTier::StrongFit => Self::StrongFit,
            IdentityFitTier::GoodFit => Self::GoodFit,
            IdentityFitTier::Neutral => Self::Neutral,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TacticalAxesView {
    pub possession: u8,
    pub pressing: u8,
    pub tempo: u8,
    pub attacking_risk: u8,
}

impl From<TacticalAxes> for TacticalAxesView {
    fn from(axes: TacticalAxes) -> Self {
        Self {
            possession: axes.possession,
            pressing: axes.pressing,
            tempo: axes.tempo,
            attacking_risk: axes.attacking_risk,
        }
    }
}

impl TacticalAxesView {
    pub fn to_core(self) -> TacticalAxes {
        TacticalAxes::new(
            self.possession,
            self.pressing,
            self.tempo,
            self.attacking_risk,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityFitView {
    pub tier: IdentityFitTierView,
    pub tier_label: String,
    pub reasons: Vec<String>,
}

impl From<IdentityFit> for IdentityFitView {
    fn from(fit: IdentityFit) -> Self {
        Self {
            tier: fit.tier.into(),
            tier_label: fit.tier.label().to_string(),
            reasons: fit.reasons,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubIdentitySummaryView {
    pub preset: IdentityPresetView,
    pub preset_label: String,
    pub in_possession: String,
    pub out_of_possession: String,
    pub squad_ethos: SquadEthosView,
    pub squad_ethos_label: String,
    pub axes: TacticalAxesView,
}

impl From<&ClubIdentity> for ClubIdentitySummaryView {
    fn from(identity: &ClubIdentity) -> Self {
        Self {
            preset: identity.preset.into(),
            preset_label: identity.preset.label().to_string(),
            in_possession: identity.preset.in_possession().to_string(),
            out_of_possession: identity.preset.out_of_possession().to_string(),
            squad_ethos: identity.squad_ethos.into(),
            squad_ethos_label: identity.squad_ethos.label().to_string(),
            axes: identity.axes.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPresetOptionView {
    pub id: IdentityPresetView,
    pub label: String,
    pub in_possession: String,
    pub out_of_possession: String,
    pub axes: TacticalAxesView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SquadEthosOptionView {
    pub id: SquadEthosView,
    pub label: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ActualStyleProfileView {
    pub matches: u32,
    pub axes: TacticalAxesView,
    pub tactical_alignment: u8,
    pub ethos_alignment: u8,
    pub alignment_score: u8,
    pub average_xi_age: f32,
    pub u23_minutes_percent: f32,
    pub perk_active: bool,
}

impl From<ActualStyleProfile> for ActualStyleProfileView {
    fn from(profile: ActualStyleProfile) -> Self {
        Self {
            matches: profile.matches,
            axes: profile.axes.into(),
            tactical_alignment: profile.tactical_alignment,
            ethos_alignment: profile.ethos_alignment,
            alignment_score: profile.alignment_score,
            average_xi_age: profile.average_xi_age,
            u23_minutes_percent: profile.u23_minutes_percent,
            perk_active: profile.perk_active,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPerkView {
    pub active: bool,
    pub label: String,
    pub description: String,
    pub matches_required: u32,
    pub alignment_threshold: u8,
    pub matches_played: u32,
    pub alignment_score: u8,
}

impl IdentityPerkView {
    fn new(profile: &ActualStyleProfile) -> Self {
        Self {
            active: profile.perk_active,
            label: if profile.perk_active {
                "Identity perk active".to_string()
            } else {
                "Identity perk locked".to_string()
            },
            description:
                "Morale recovery +1 step and a modest Strong Fit signing willingness bonus."
                    .to_string(),
            matches_required: 5,
            alignment_threshold: 75,
            matches_played: profile.matches,
            alignment_score: profile.alignment_score,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubIdentityHistoryView {
    pub season_start_year: u16,
    pub season_label: String,
    pub preset: IdentityPresetView,
    pub preset_label: String,
    pub target_axes: TacticalAxesView,
    pub actual_axes: TacticalAxesView,
    pub squad_ethos: SquadEthosView,
    pub squad_ethos_label: String,
    pub alignment_score: u8,
    pub league_position: Option<u16>,
}

impl From<&ClubIdentityHistoryEntry> for ClubIdentityHistoryView {
    fn from(entry: &ClubIdentityHistoryEntry) -> Self {
        Self {
            season_start_year: entry.season_start_year,
            season_label: entry.season_label.clone(),
            preset: entry.preset.into(),
            preset_label: entry.preset.label().to_string(),
            target_axes: entry.target_axes.into(),
            actual_axes: entry.actual_axes.into(),
            squad_ethos: entry.squad_ethos.into(),
            squad_ethos_label: entry.squad_ethos.label().to_string(),
            alignment_score: entry.alignment_score,
            league_position: entry.league_position,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityPulseTagView {
    pub code: String,
    pub label: String,
    pub positive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum IdentityVerdictView {
    ExecutedToPlan,
    RightIntentOffDay,
    TacticalMismatch,
    OutperformedIntent,
    Legacy,
}

impl From<IdentityVerdict> for IdentityVerdictView {
    fn from(verdict: IdentityVerdict) -> Self {
        match verdict {
            IdentityVerdict::ExecutedToPlan => Self::ExecutedToPlan,
            IdentityVerdict::RightIntentOffDay => Self::RightIntentOffDay,
            IdentityVerdict::TacticalMismatch => Self::TacticalMismatch,
            IdentityVerdict::OutperformedIntent => Self::OutperformedIntent,
            IdentityVerdict::Legacy => Self::Legacy,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchIdentityPulseView {
    pub club_id: u32,
    pub preset: IdentityPresetView,
    pub preset_label: String,
    pub alignment_score: u8,
    pub tactical_alignment: u8,
    pub intent_score: u8,
    pub outcome_score: u8,
    pub ethos_alignment: u8,
    pub axes: TacticalAxesView,
    pub tags: Vec<IdentityPulseTagView>,
    pub verdict: IdentityVerdictView,
    pub verdict_label: String,
    pub verdict_detail: String,
    pub is_legacy: bool,
}

impl From<&MatchIdentityPulse> for MatchIdentityPulseView {
    fn from(pulse: &MatchIdentityPulse) -> Self {
        let legacy = pulse.is_legacy();
        let verdict = if legacy {
            IdentityVerdict::Legacy
        } else {
            pulse.verdict
        };
        let verdict_detail = if legacy && pulse.verdict_detail.is_empty() {
            "Legacy pulse — recorded before intent/outcome tracking.".to_string()
        } else {
            pulse.verdict_detail.clone()
        };
        Self {
            club_id: pulse.club_id,
            preset: pulse.preset.into(),
            preset_label: pulse.preset.label().to_string(),
            alignment_score: pulse.alignment_score,
            tactical_alignment: pulse.tactical_alignment,
            intent_score: pulse.intent_score,
            outcome_score: pulse.outcome_score,
            ethos_alignment: pulse.ethos_alignment,
            axes: pulse.axes.into(),
            tags: pulse
                .tags
                .iter()
                .map(|tag| IdentityPulseTagView {
                    code: tag.code().to_string(),
                    label: tag.label().to_string(),
                    positive: tag.is_positive(),
                })
                .collect(),
            verdict: verdict.into(),
            verdict_label: verdict.label().to_string(),
            verdict_detail,
            is_legacy: legacy,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubIdentityView {
    pub club_id: u32,
    pub club_name: String,
    pub is_user_club: bool,
    pub preset: IdentityPresetView,
    pub preset_label: String,
    pub in_possession: String,
    pub out_of_possession: String,
    pub axes: TacticalAxesView,
    pub squad_ethos: SquadEthosView,
    pub squad_ethos_label: String,
    pub squad_ethos_description: String,
    pub actual: ActualStyleProfileView,
    pub perk: IdentityPerkView,
    pub history: Vec<ClubIdentityHistoryView>,
    pub presets: Vec<IdentityPresetOptionView>,
    pub ethos_options: Vec<SquadEthosOptionView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UpdateClubIdentityRequest {
    pub club_id: u32,
    pub preset: IdentityPresetView,
    pub axes: TacticalAxesView,
    pub squad_ethos: SquadEthosView,
}

fn preset_options() -> Vec<IdentityPresetOptionView> {
    let mut presets: Vec<IdentityPresetOptionView> = IdentityPreset::ALL
        .into_iter()
        .map(|preset| IdentityPresetOptionView {
            id: preset.into(),
            label: preset.label().to_string(),
            in_possession: preset.in_possession().to_string(),
            out_of_possession: preset.out_of_possession().to_string(),
            axes: preset.axes().into(),
        })
        .collect();
    let custom = IdentityPreset::Custom;
    presets.push(IdentityPresetOptionView {
        id: custom.into(),
        label: custom.label().to_string(),
        in_possession: custom.in_possession().to_string(),
        out_of_possession: custom.out_of_possession().to_string(),
        axes: custom.axes().into(),
    });
    presets
}

fn ethos_options() -> Vec<SquadEthosOptionView> {
    SquadEthos::ALL
        .into_iter()
        .map(|ethos| SquadEthosOptionView {
            id: ethos.into(),
            label: ethos.label().to_string(),
            description: ethos.description().to_string(),
        })
        .collect()
}

pub fn club_identity_view(game: &Game, club_id: u32) -> Result<ClubIdentityView, String> {
    let club = game
        .world
        .club(club_id)
        .ok_or_else(|| format!("club {club_id} does not exist"))?;
    let identity = game.club_identity(club_id);
    let profile = game.club_style_profile(club_id);
    let history = if club_id == game.user_club_id {
        game.club_identity_history()
            .iter()
            .map(ClubIdentityHistoryView::from)
            .collect()
    } else {
        Vec::new()
    };
    Ok(ClubIdentityView {
        club_id,
        club_name: club.name.clone(),
        is_user_club: club_id == game.user_club_id,
        preset: identity.preset.into(),
        preset_label: identity.preset.label().to_string(),
        in_possession: identity.preset.in_possession().to_string(),
        out_of_possession: identity.preset.out_of_possession().to_string(),
        axes: identity.axes.into(),
        squad_ethos: identity.squad_ethos.into(),
        squad_ethos_label: identity.squad_ethos.label().to_string(),
        squad_ethos_description: identity.squad_ethos.description().to_string(),
        actual: profile.clone().into(),
        perk: IdentityPerkView::new(&profile),
        history,
        presets: preset_options(),
        ethos_options: ethos_options(),
    })
}

pub fn update_club_identity(
    game: &mut Game,
    request: UpdateClubIdentityRequest,
) -> Result<ClubIdentityView, String> {
    if request.club_id != game.user_club_id {
        return Err("only the managed club's identity can be edited".to_string());
    }
    let axes = request.axes.to_core();
    if !axes.is_valid() {
        return Err("identity axes must be between 0 and 100".to_string());
    }
    let preset = request.preset.parse();
    game.set_user_identity(preset, Some(axes), request.squad_ethos.parse())
        .map_err(|error| error.to_string())?;
    club_identity_view(game, request.club_id)
}

pub fn identity_history_view(game: &Game) -> Vec<ClubIdentityHistoryView> {
    game.club_identity_history()
        .iter()
        .map(ClubIdentityHistoryView::from)
        .collect()
}

pub fn club_identity_summary(game: &Game, club_id: u32) -> ClubIdentitySummaryView {
    ClubIdentitySummaryView::from(&game.club_identity(club_id))
}

pub fn identity_fit_view(game: &Game, player: &Player) -> IdentityFitView {
    IdentityFitView::from(game.identity_fit_for_player(player))
}

pub fn identity_fit_view_with_baseline(
    game: &Game,
    player: &Player,
    baseline: &sim_core::IdentityFitBaseline,
) -> IdentityFitView {
    IdentityFitView::from(game.identity_fit_with_baseline(player, baseline))
}

pub fn pulse_view(pulse: &MatchIdentityPulse) -> MatchIdentityPulseView {
    MatchIdentityPulseView::from(pulse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{NewGameConfig, TacticalAxes};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn identity_view_exposes_options_and_actual_profile() {
        let game = game();
        let view = club_identity_view(&game, game.user_club_id).expect("identity view");
        assert_eq!(view.presets.len(), 7);
        assert_eq!(view.ethos_options.len(), 3);
        assert!(!view.in_possession.is_empty());
        assert!(!view.out_of_possession.is_empty());
        assert_eq!(view.actual.matches, 0);
        assert!(!view.perk.active);
    }

    #[test]
    fn legacy_zero_pulse_is_normalized_to_legacy_in_the_view() {
        let pulse = MatchIdentityPulse {
            club_id: 1,
            preset: IdentityPreset::RelentlessAttack,
            tactics: sim_core::Tactics::default(),
            alignment_score: 0,
            tactical_alignment: 0,
            intent_score: 0,
            outcome_score: 0,
            ethos_alignment: 0,
            axes: TacticalAxes::balanced(),
            tags: Vec::new(),
            verdict: IdentityVerdict::ExecutedToPlan,
            verdict_detail: String::new(),
        };
        assert!(pulse.is_legacy());
        let view = pulse_view(&pulse);
        assert!(view.is_legacy);
        assert_eq!(view.verdict, IdentityVerdictView::Legacy);
        assert_eq!(view.verdict_label, "Legacy / N/A");
        assert!(!view.verdict_detail.is_empty());
    }

    #[test]
    fn updating_identity_supports_custom_axes_and_ethos() {
        let mut game = game();
        let club_id = game.user_club_id;
        let view = update_club_identity(
            &mut game,
            UpdateClubIdentityRequest {
                club_id,
                preset: IdentityPresetView::Custom,
                axes: TacticalAxesView {
                    possession: 21,
                    pressing: 34,
                    tempo: 55,
                    attacking_risk: 66,
                },
                squad_ethos: SquadEthosView::YouthFirst,
            },
        )
        .expect("update identity");
        assert_eq!(view.preset, IdentityPresetView::Custom);
        assert_eq!(view.axes.possession, 21);
        assert_eq!(view.squad_ethos, SquadEthosView::YouthFirst);
        assert_eq!(
            game.club_identity(club_id).axes,
            TacticalAxes::new(21, 34, 55, 66)
        );
    }

    #[test]
    fn modelled_preset_refreshes_axes_and_rejects_invalid_custom_values() {
        let mut game = game();
        let club_id = game.user_club_id;
        let view = update_club_identity(
            &mut game,
            UpdateClubIdentityRequest {
                club_id,
                preset: IdentityPresetView::VerticalGegenpress,
                axes: TacticalAxesView {
                    possession: 1,
                    pressing: 1,
                    tempo: 1,
                    attacking_risk: 1,
                },
                squad_ethos: SquadEthosView::BalancedCore,
            },
        )
        .expect("preset update");
        assert_eq!(
            view.axes,
            TacticalAxesView::from(sim_core::IdentityPreset::VerticalGegenpress.axes())
        );
        let error = update_club_identity(
            &mut game,
            UpdateClubIdentityRequest {
                club_id,
                preset: IdentityPresetView::Custom,
                axes: TacticalAxesView {
                    possession: 101,
                    pressing: 50,
                    tempo: 50,
                    attacking_risk: 50,
                },
                squad_ethos: SquadEthosView::BalancedCore,
            },
        )
        .expect_err("out-of-range axis must be rejected");
        assert!(error.contains("0 and 100"));
    }
}
