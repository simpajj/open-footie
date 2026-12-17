//! Typed IPC views for the living world: named AI managers, head-to-head
//! records, and Season Wrapped recaps.

use serde::{Deserialize, Serialize};
use sim_core::{
    AiManager, Game, HeadToHeadRecord, SeasonWrappedSummary, WrappedMatchHighlight,
    WrappedPlayerHighlight, WrappedSigningHighlight,
};
use specta::Type;

use crate::identity_dto::{IdentityPresetView, SquadEthosView};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HeadToHeadView {
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    /// `W`, `D`, or `L`, oldest first, at most three entries.
    pub last_results: Vec<String>,
    pub label: String,
}

impl From<&HeadToHeadRecord> for HeadToHeadView {
    fn from(record: &HeadToHeadRecord) -> Self {
        Self {
            wins: record.wins,
            draws: record.draws,
            losses: record.losses,
            goals_for: record.goals_for,
            goals_against: record.goals_against,
            last_results: record
                .last_results
                .iter()
                .map(|result| result.code().to_string())
                .collect(),
            label: record.summary_label(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ManagerBriefView {
    pub id: u32,
    pub name: String,
    pub nationality: String,
    pub age: u8,
    pub reputation: u8,
    pub preferred_identity: IdentityPresetView,
    pub preferred_identity_label: String,
    pub preferred_formation: String,
    pub hired_date_iso: String,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub trophies: u32,
    pub head_to_head: Option<HeadToHeadView>,
    pub former_player_of_user: bool,
    pub career_apps_for_user: u16,
    pub former_player_id: Option<u32>,
    pub mentor_club_id: Option<u32>,
    pub protege_tag: Option<String>,
}

pub fn manager_brief_view(game: &Game, manager: &AiManager) -> ManagerBriefView {
    let head_to_head = game.manager_h2h.get(&manager.id).map(HeadToHeadView::from);
    ManagerBriefView {
        id: manager.id,
        name: manager.name.clone(),
        nationality: manager.nationality.clone(),
        age: manager.age,
        reputation: manager.reputation,
        preferred_identity: manager.preferred_identity.into(),
        preferred_identity_label: manager.preferred_identity.label().to_string(),
        preferred_formation: manager.preferred_formation.code().to_string(),
        hired_date_iso: manager.hired_date.to_iso(),
        wins: manager.wins,
        draws: manager.draws,
        losses: manager.losses,
        trophies: manager.trophies,
        head_to_head,
        former_player_of_user: manager.former_player_of_user,
        career_apps_for_user: manager.career_apps_for_user,
        former_player_id: manager.former_player_id,
        mentor_club_id: manager.mentor_club_id,
        protege_tag: if manager.former_player_of_user {
            Some(if manager.career_apps_for_user > 0 {
                format!(
                    "Former player under you · {} apps",
                    manager.career_apps_for_user
                )
            } else {
                "Former player under you".to_string()
            })
        } else {
            None
        },
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WrappedMatchHighlightView {
    pub scoreline: String,
    pub opponent_club_id: u32,
    pub opponent_name: String,
    pub competition: String,
    pub date_iso: String,
    pub goals_for: u8,
    pub goals_against: u8,
}

impl From<&WrappedMatchHighlight> for WrappedMatchHighlightView {
    fn from(highlight: &WrappedMatchHighlight) -> Self {
        Self {
            scoreline: highlight.scoreline.clone(),
            opponent_club_id: highlight.opponent_club_id,
            opponent_name: highlight.opponent_name.clone(),
            competition: highlight.competition.clone(),
            date_iso: highlight.date.to_iso(),
            goals_for: highlight.goals_for,
            goals_against: highlight.goals_against,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WrappedPlayerHighlightView {
    pub player_id: u32,
    pub player_name: String,
    pub detail: String,
}

impl From<&WrappedPlayerHighlight> for WrappedPlayerHighlightView {
    fn from(highlight: &WrappedPlayerHighlight) -> Self {
        Self {
            player_id: highlight.player_id,
            player_name: highlight.player_name.clone(),
            detail: highlight.detail.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WrappedSigningHighlightView {
    pub player_id: u32,
    pub player_name: String,
    pub from_club_id: Option<u32>,
    pub from_club_name: String,
    pub fee: i64,
    pub detail: String,
}

impl From<&WrappedSigningHighlight> for WrappedSigningHighlightView {
    fn from(highlight: &WrappedSigningHighlight) -> Self {
        Self {
            player_id: highlight.player_id,
            player_name: highlight.player_name.clone(),
            from_club_id: highlight.from_club_id,
            from_club_name: highlight.from_club_name.clone(),
            fee: highlight.fee,
            detail: highlight.detail.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SeasonWrappedView {
    pub season_label: String,
    pub season_start_year: u16,
    pub league_name: String,
    pub league_position: u16,
    pub board_expectation: u16,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub points: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub domestic_cup_run: String,
    pub continental_cup_run: String,
    pub identity_preset: IdentityPresetView,
    pub identity_preset_label: String,
    pub squad_ethos: SquadEthosView,
    pub squad_ethos_label: String,
    pub identity_alignment: u8,
    pub identity_verdict: String,
    pub biggest_win: Option<WrappedMatchHighlightView>,
    pub top_scorer: Option<WrappedPlayerHighlightView>,
    pub player_of_season: Option<WrappedPlayerHighlightView>,
    pub signing_of_season: Option<WrappedSigningHighlightView>,
    pub breakthrough_youth: Option<WrappedPlayerHighlightView>,
    pub records_broken: Vec<String>,
    pub board_verdict: String,
    pub reputation_delta: i8,
    pub manager_reputation: u8,
    pub board_confidence: i8,
    pub chapter_readout: Option<String>,
}

impl From<&SeasonWrappedSummary> for SeasonWrappedView {
    fn from(summary: &SeasonWrappedSummary) -> Self {
        Self {
            season_label: summary.season_label.clone(),
            season_start_year: summary.season_start_year,
            league_name: summary.league_name.clone(),
            league_position: summary.league_position,
            board_expectation: summary.board_expectation,
            played: summary.played,
            won: summary.won,
            drawn: summary.drawn,
            lost: summary.lost,
            points: summary.points,
            goals_for: summary.goals_for,
            goals_against: summary.goals_against,
            domestic_cup_run: summary.domestic_cup_run.clone(),
            continental_cup_run: summary.continental_cup_run.clone(),
            identity_preset: summary.identity_preset.into(),
            identity_preset_label: summary.identity_preset_label.clone(),
            squad_ethos: summary.squad_ethos.into(),
            squad_ethos_label: summary.squad_ethos_label.clone(),
            identity_alignment: summary.identity_alignment,
            identity_verdict: summary.identity_verdict.clone(),
            biggest_win: summary.biggest_win.as_ref().map(Into::into),
            top_scorer: summary.top_scorer.as_ref().map(Into::into),
            player_of_season: summary.player_of_season.as_ref().map(Into::into),
            signing_of_season: summary.signing_of_season.as_ref().map(Into::into),
            breakthrough_youth: summary.breakthrough_youth.as_ref().map(Into::into),
            records_broken: summary.records_broken.clone(),
            board_verdict: summary.board_verdict.clone(),
            reputation_delta: summary.reputation_delta,
            manager_reputation: summary.manager_reputation,
            board_confidence: summary.board_confidence,
            chapter_readout: summary.chapter_readout.clone(),
        }
    }
}

pub fn season_wrapped_history(game: &Game) -> Vec<SeasonWrappedView> {
    game.season_wrapped_summaries
        .iter()
        .map(SeasonWrappedView::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::NewGameConfig;

    #[test]
    fn manager_brief_carries_identity_and_empty_h2h() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let manager = game
            .ai_managers()
            .iter()
            .find(|manager| manager.club_id.is_some())
            .expect("seeded manager");
        let view = manager_brief_view(&game, manager);
        assert_eq!(view.name, manager.name);
        assert!(!view.preferred_identity_label.is_empty());
        assert!(view.head_to_head.is_none());
        assert_eq!(view.trophies, 0);
    }

    #[test]
    fn season_wrapped_history_starts_empty() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        assert!(season_wrapped_history(&game).is_empty());
    }
}
