//! Typed IPC views for the Club → Analytics tab.

use serde::{Deserialize, Serialize};
use sim_core::{
    build_club_analytics, tactic_label, ClubAnalytics, Game, IdentityAxis, IdentityFitTier,
    IdentityPreset, IdentityVerdict, Position, SquadEthos,
};
use specta::Type;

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
    pub match_log: Vec<IdentityMatchLogView>,
    pub gap_summary: Option<IdentityGapSummaryView>,
    pub units: Vec<UnitReadinessView>,
    pub priorities: Vec<RecruitmentPriorityView>,
    pub players: Vec<PlayerIdentityAuditView>,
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
    }
}
