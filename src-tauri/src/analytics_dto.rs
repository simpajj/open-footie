//! Typed IPC views for the Club → Analytics tab.

use serde::{Deserialize, Serialize};
use sim_core::{
    build_club_analytics, tactic_label, ClubAnalytics, Game, IdentityAxis, IdentityFitTier,
    IdentityPreset, IdentityVerdict, Position, SquadEthos,
};
use specta::Type;

use crate::federation_dto::{self, FederationDirectiveView};
use crate::identity_dto::{
    IdentityFitTierView, IdentityPresetView, IdentityVerdictView, SquadEthosView,
};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityMatchLogView {
    pub fixture_id: u32,
    pub matchday: u16,
    pub date: String,
    pub date_iso: String,
    pub opponent_club_id: u32,
    pub opponent_name: String,
    pub home: bool,
    pub goals_for: u8,
    pub goals_against: u8,
    pub tactic_used: String,
    pub tactic_short: String,
    pub intent_score: u8,
    pub outcome_score: u8,
    pub alignment_score: u8,
    pub verdict: IdentityVerdictView,
    pub verdict_label: String,
    pub verdict_detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IdentityGapSummaryView {
    pub matches: u32,
    pub average_intent: u8,
    pub average_outcome: u8,
    pub intent_outcome_gap: i16,
    pub recurring_axis: Option<String>,
    pub recurring_axis_label: Option<String>,
    pub recurring_axis_target: u8,
    pub recurring_axis_actual: u8,
    pub headline: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UnitAttributeExpectationView {
    pub code: String,
    pub label: String,
    pub average: f32,
    pub expected: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct UnitReadinessView {
    pub group: String,
    pub label: String,
    pub player_count: u16,
    pub starter_count: u16,
    pub fit_rating: u8,
    pub strong_fit: u16,
    pub good_fit: u16,
    pub misaligned: u16,
    pub key_attributes: Vec<UnitAttributeExpectationView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecruitmentPriorityView {
    pub group: String,
    pub unit_label: String,
    pub headline: String,
    pub detail: String,
    pub fit_rating: u8,
    pub misaligned_count: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerIdentityAuditView {
    pub player_id: u32,
    pub name: String,
    pub position: String,
    pub position_group: String,
    pub age: u8,
    pub squad_number: Option<u8>,
    pub starter: bool,
    pub tier: IdentityFitTierView,
    pub tier_label: String,
    pub fit_score: u8,
    pub tactical_alignment: u8,
    pub ethos_alignment: u8,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DepthChartCandidateView {
    pub player_id: u32,
    pub name: String,
    pub age: u8,
    pub position: String,
    pub identity_tier: IdentityFitTierView,
    pub identity_tier_label: String,
    pub fit_score: u8,
    pub contract_expiry: String,
    pub contract_expiry_year: u16,
    pub is_academy: bool,
    pub is_natural: bool,
    pub is_secondary: bool,
    pub out_of_position: bool,
    pub shared_cover: bool,
    pub retraining_position: Option<String>,
    pub retraining_progress: u8,
    pub starter_elsewhere: Option<String>,
    pub apps: u16,
    pub average_rating: f64,
    pub form: u8,
    pub potential: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DepthChartSlotView {
    pub position: String,
    pub slot_count: u8,
    pub slot_number: u8,
    pub options_count: u16,
    pub thin: bool,
    pub first: Option<DepthChartCandidateView>,
    pub second: Option<DepthChartCandidateView>,
    pub third: Option<DepthChartCandidateView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ContractHorizonPlayerView {
    pub player_id: u32,
    pub name: String,
    pub position: String,
    pub age: u8,
    pub starter: bool,
    pub wage: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ContractHorizonGroupView {
    pub year: u16,
    pub total: u16,
    pub starters: u16,
    pub players: Vec<ContractHorizonPlayerView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SquadAgeProfileView {
    pub le_21: u16,
    pub age_22_29: u16,
    pub age_30_plus: u16,
    pub total: u16,
    pub average_age: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WageEfficiencyPlayerView {
    pub player_id: u32,
    pub name: String,
    pub position: String,
    pub age: u8,
    pub wage: u32,
    pub apps: u16,
    pub average_rating: f64,
    pub identity_tier: IdentityFitTierView,
    pub identity_tier_label: String,
    pub identity_fit_score: u8,
    pub value_score: f64,
    pub flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WageEfficiencyView {
    pub top_value: Vec<WageEfficiencyPlayerView>,
    pub concerns: Vec<WageEfficiencyPlayerView>,
    pub squad_average_rating: f32,
    pub median_wage: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubAnalyticsView {
    pub club_id: u32,
    pub club_name: String,
    pub preset: IdentityPresetView,
    pub preset_label: String,
    pub squad_ethos: SquadEthosView,
    pub squad_ethos_label: String,
    pub starting_xi_average_age: f32,
    pub u23_starter_percent: f32,
    pub ethos_alignment: u8,
    pub overall_fit_rating: u8,
    pub starting_xi_fit_rating: u8,
    pub match_log: Vec<IdentityMatchLogView>,
    pub gap_summary: Option<IdentityGapSummaryView>,
    pub units: Vec<UnitReadinessView>,
    pub priorities: Vec<RecruitmentPriorityView>,
    pub players: Vec<PlayerIdentityAuditView>,
    pub depth_formation: String,
    pub depth_chart: Vec<DepthChartSlotView>,
    pub contract_horizon: Vec<ContractHorizonGroupView>,
    pub age_profile: SquadAgeProfileView,
    pub wage_efficiency: WageEfficiencyView,
    #[serde(default)]
    pub active_directive: Option<FederationDirectiveView>,
}

fn verdict_label(verdict: IdentityVerdict) -> String {
    verdict.label().to_string()
}

fn axis_code(axis: IdentityAxis) -> String {
    match axis {
        IdentityAxis::Possession => "possession".to_string(),
        IdentityAxis::Pressing => "pressing".to_string(),
        IdentityAxis::Tempo => "tempo".to_string(),
        IdentityAxis::AttackingRisk => "attacking_risk".to_string(),
    }
}

fn tier_view(tier: IdentityFitTier) -> IdentityFitTierView {
    tier.into()
}

fn preset_view(preset: IdentityPreset) -> IdentityPresetView {
    preset.into()
}

fn ethos_view(ethos: SquadEthos) -> SquadEthosView {
    ethos.into()
}

fn position_code(position: Position) -> String {
    position.code().to_string()
}

fn depth_candidate_view(candidate: sim_core::DepthChartCandidate) -> DepthChartCandidateView {
    DepthChartCandidateView {
        player_id: candidate.player_id,
        name: candidate.name,
        age: candidate.age,
        position: position_code(candidate.position),
        identity_tier: tier_view(candidate.identity_tier),
        identity_tier_label: candidate.identity_tier.label().to_string(),
        fit_score: candidate.fit_score,
        contract_expiry: candidate.contract_expiry.to_string(),
        contract_expiry_year: candidate.contract_expiry.year(),
        is_academy: candidate.is_academy,
        is_natural: candidate.is_natural,
        is_secondary: candidate.is_secondary,
        out_of_position: candidate.out_of_position,
        shared_cover: candidate.shared_cover,
        retraining_position: candidate.retraining_position.map(position_code),
        retraining_progress: candidate.retraining_progress,
        starter_elsewhere: candidate.starter_elsewhere.map(position_code),
        apps: candidate.apps,
        average_rating: candidate.average_rating,
        form: candidate.form,
        potential: candidate.potential,
    }
}

fn wage_player_view(player: sim_core::WageEfficiencyPlayer) -> WageEfficiencyPlayerView {
    WageEfficiencyPlayerView {
        player_id: player.player_id,
        name: player.name,
        position: position_code(player.position),
        age: player.age,
        wage: player.wage,
        apps: player.apps,
        average_rating: player.average_rating,
        identity_tier: tier_view(player.identity_tier),
        identity_tier_label: player.identity_tier.label().to_string(),
        identity_fit_score: player.identity_fit_score,
        value_score: player.value_score,
        flags: player.flags,
    }
}

impl From<ClubAnalytics> for ClubAnalyticsView {
    fn from(analytics: ClubAnalytics) -> Self {
        Self {
            club_id: analytics.club_id,
            club_name: String::new(),
            preset: preset_view(analytics.preset),
            preset_label: analytics.preset.label().to_string(),
            squad_ethos: ethos_view(analytics.squad_ethos),
            squad_ethos_label: analytics.squad_ethos.label().to_string(),
            starting_xi_average_age: analytics.starting_xi_average_age,
            u23_starter_percent: analytics.u23_starter_percent,
            ethos_alignment: analytics.ethos_alignment,
            overall_fit_rating: analytics.overall_fit_rating,
            starting_xi_fit_rating: analytics.starting_xi_fit_rating,
            match_log: analytics
                .match_log
                .into_iter()
                .map(|entry| IdentityMatchLogView {
                    fixture_id: entry.fixture_id,
                    matchday: entry.matchday,
                    date: entry.date.to_string(),
                    date_iso: entry.date.to_iso(),
                    opponent_club_id: entry.opponent_club_id,
                    opponent_name: entry.opponent_name,
                    home: entry.home,
                    goals_for: entry.goals_for,
                    goals_against: entry.goals_against,
                    tactic_used: tactic_label(entry.tactics),
                    tactic_short: sim_core::tactic_short_label(entry.tactics),
                    intent_score: entry.intent_score,
                    outcome_score: entry.outcome_score,
                    alignment_score: entry.alignment_score,
                    verdict: entry.verdict.into(),
                    verdict_label: verdict_label(entry.verdict),
                    verdict_detail: entry.verdict_detail,
                })
                .collect(),
            gap_summary: analytics.gap_summary.map(|summary| IdentityGapSummaryView {
                matches: summary.matches,
                average_intent: summary.average_intent,
                average_outcome: summary.average_outcome,
                intent_outcome_gap: summary.intent_outcome_gap,
                recurring_axis: summary.recurring_axis.map(axis_code),
                recurring_axis_label: summary.recurring_axis.map(|axis| axis.label().to_string()),
                recurring_axis_target: summary.recurring_axis_target,
                recurring_axis_actual: summary.recurring_axis_actual,
                headline: summary.headline,
                detail: summary.detail,
            }),
            units: analytics
                .units
                .into_iter()
                .map(|unit| UnitReadinessView {
                    group: unit.group,
                    label: unit.label,
                    player_count: unit.player_count,
                    starter_count: unit.starter_count,
                    fit_rating: unit.fit_rating,
                    strong_fit: unit.strong_fit,
                    good_fit: unit.good_fit,
                    misaligned: unit.misaligned,
                    key_attributes: unit
                        .key_attributes
                        .into_iter()
                        .map(|attribute| UnitAttributeExpectationView {
                            code: attribute.code,
                            label: attribute.label,
                            average: attribute.average,
                            expected: attribute.expected,
                        })
                        .collect(),
                })
                .collect(),
            priorities: analytics
                .priorities
                .into_iter()
                .map(|priority| RecruitmentPriorityView {
                    group: priority.group,
                    unit_label: priority.unit_label,
                    headline: priority.headline,
                    detail: priority.detail,
                    fit_rating: priority.fit_rating,
                    misaligned_count: priority.misaligned_count,
                })
                .collect(),
            players: analytics
                .players
                .into_iter()
                .map(|player| PlayerIdentityAuditView {
                    player_id: player.player_id,
                    name: player.name,
                    position: position_code(player.position),
                    position_group: player.position_group,
                    age: player.age,
                    squad_number: player.squad_number,
                    starter: player.starter,
                    tier: tier_view(player.tier),
                    tier_label: player.tier.label().to_string(),
                    fit_score: player.fit_score,
                    tactical_alignment: player.tactical_alignment,
                    ethos_alignment: player.ethos_alignment,
                    reasons: player.reasons,
                })
                .collect(),
            depth_formation: analytics.depth_formation,
            depth_chart: analytics
                .depth_chart
                .into_iter()
                .map(|slot| DepthChartSlotView {
                    position: position_code(slot.position),
                    slot_count: slot.slot_count,
                    slot_number: slot.slot_number,
                    options_count: slot.options_count,
                    thin: slot.thin,
                    first: slot.first.map(depth_candidate_view),
                    second: slot.second.map(depth_candidate_view),
                    third: slot.third.map(depth_candidate_view),
                })
                .collect(),
            contract_horizon: analytics
                .contract_horizon
                .into_iter()
                .map(|group| ContractHorizonGroupView {
                    year: group.year,
                    total: group.total,
                    starters: group.starters,
                    players: group
                        .players
                        .into_iter()
                        .map(|player| ContractHorizonPlayerView {
                            player_id: player.player_id,
                            name: player.name,
                            position: position_code(player.position),
                            age: player.age,
                            starter: player.starter,
                            wage: player.wage,
                        })
                        .collect(),
                })
                .collect(),
            age_profile: SquadAgeProfileView {
                le_21: analytics.age_profile.le_21,
                age_22_29: analytics.age_profile.age_22_29,
                age_30_plus: analytics.age_profile.age_30_plus,
                total: analytics.age_profile.total,
                average_age: analytics.age_profile.average_age,
            },
            wage_efficiency: WageEfficiencyView {
                top_value: analytics
                    .wage_efficiency
                    .top_value
                    .into_iter()
                    .map(wage_player_view)
                    .collect(),
                concerns: analytics
                    .wage_efficiency
                    .concerns
                    .into_iter()
                    .map(wage_player_view)
                    .collect(),
                squad_average_rating: analytics.wage_efficiency.squad_average_rating,
                median_wage: analytics.wage_efficiency.median_wage,
            },
            active_directive: None,
        }
    }
}

pub fn club_analytics_view(game: &Game, club_id: u32) -> Result<ClubAnalyticsView, String> {
    let club_name = game
        .world
        .club(club_id)
        .map_or_else(|| "Club".to_string(), |club| club.name.clone());
    let analytics = build_club_analytics(game, club_id)?;
    let mut view = ClubAnalyticsView::from(analytics);
    view.club_name = club_name;
    view.active_directive = federation_dto::active_directive_view(game);
    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{NewGameConfig, StopReason};

    #[test]
    fn analytics_view_exposes_intent_outcome_and_squad_audit() {
        let mut game = Game::new(NewGameConfig::default()).expect("game");
        for _ in 0..20 {
            let report = game.advance_day().expect("advance");
            if report.stop == Some(StopReason::UserMatch) {
                break;
            }
        }
        let view = club_analytics_view(&game, game.user_club_id).expect("analytics view");
        assert_eq!(view.club_id, game.user_club_id);
        assert_eq!(view.match_log.len(), 1);
        let entry = &view.match_log[0];
        assert!(entry.intent_score <= 100);
        assert!(entry.outcome_score <= 100);
        assert!(!entry.tactic_used.is_empty());
        assert!(!entry.verdict_label.is_empty());
        assert_eq!(view.units.len(), 4);
        assert!(!view.priorities.is_empty());
        assert!(!view.players.is_empty());
        assert!(!view.depth_chart.is_empty());
        assert!(view.depth_chart.iter().all(|slot| slot.first.is_some()));
        assert!(!view.contract_horizon.is_empty());
        assert_eq!(view.age_profile.total, view.players.len() as u16);
    }
}
