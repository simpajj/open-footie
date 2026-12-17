//! Typed IPC views for three-year board chapters, club charters, nation
//! coefficients, and Economic Weather.

use serde::{Deserialize, Serialize};
use sim_core::{
    board_chapter_preview, BoardChapterKind, BoardChapterRecord, Club, Game, WorldEventKind,
};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubCharterView {
    pub code: String,
    pub label: String,
    pub tooltip: String,
}

pub fn club_charter_view(club: &Club) -> Option<ClubCharterView> {
    club.charter.map(|charter| ClubCharterView {
        code: charter.code().to_string(),
        label: charter.label().to_string(),
        tooltip: charter.description().to_string(),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BoardChapterView {
    pub kind: String,
    pub title: String,
    pub start_season: u16,
    pub end_season: u16,
    pub target_summary: String,
    pub progress_pct: u8,
    pub milestones: Vec<String>,
    pub reward_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BoardChapterRecordView {
    pub kind: String,
    pub title: String,
    pub start_season: u16,
    pub end_season: u16,
    pub completed: bool,
    pub progress_pct: u8,
    pub target_summary: String,
    pub reward_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BoardChapterOfferView {
    pub kind: String,
    pub title: String,
    pub target_summary: String,
    pub reward_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BoardChapterStateView {
    pub active_chapter: Option<BoardChapterView>,
    pub completed_chapters: Vec<BoardChapterRecordView>,
    pub pending_offers: Vec<BoardChapterOfferView>,
    pub board_confidence: i8,
    pub board_confidence_label: String,
    pub readout: Option<String>,
}

fn chapter_record_view(record: &BoardChapterRecord) -> BoardChapterRecordView {
    BoardChapterRecordView {
        kind: record.kind.code().to_string(),
        title: record.title.clone(),
        start_season: record.start_season,
        end_season: record.end_season,
        completed: record.completed,
        progress_pct: record.progress_pct,
        target_summary: record.target_summary.clone(),
        reward_summary: record.reward_summary.clone(),
    }
}

pub fn board_chapter_state(game: &Game) -> BoardChapterStateView {
    let active_chapter = game.active_board_chapter().map(|chapter| BoardChapterView {
        kind: chapter.kind.code().to_string(),
        title: chapter.title.clone(),
        start_season: chapter.start_season,
        end_season: chapter.end_season,
        target_summary: chapter.target_summary.clone(),
        progress_pct: chapter.progress_pct,
        milestones: chapter.milestones.clone(),
        reward_summary: chapter.reward_summary.clone(),
    });
    let completed_chapters = game
        .completed_chapters
        .iter()
        .map(chapter_record_view)
        .collect();
    let pending_offers = game
        .board_chapter_offers()
        .iter()
        .map(|kind| {
            let preview = board_chapter_preview(game, *kind);
            BoardChapterOfferView {
                kind: kind.code().to_string(),
                title: preview.title,
                target_summary: preview.target_summary,
                reward_summary: preview.reward_summary,
            }
        })
        .collect();
    BoardChapterStateView {
        active_chapter,
        completed_chapters,
        pending_offers,
        board_confidence: game.board_confidence.score,
        board_confidence_label: game.board_confidence.label().to_string(),
        readout: game.chapter_readout(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NationCoefficientRowView {
    pub nation_id: u32,
    pub nation_name: String,
    pub rank: u8,
    pub previous_rank: u8,
    /// `up`, `down`, or `same`.
    pub trend: String,
    pub five_year_points: f64,
    pub last_season_points: f64,
    pub reputation: u8,
    pub baseline_reputation: u8,
    pub regen_quality: u8,
    pub baseline_regen_quality: u8,
    pub broadcast_multiplier: f64,
    pub reputation_delta: i8,
    pub regen_delta: i8,
    pub broadcast_delta_percent: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EconomicWeatherView {
    pub kind: String,
    pub label: String,
    pub description: String,
    pub nation_id: Option<u32>,
    pub nation_name: Option<String>,
    pub start_season: u16,
    pub end_season: u16,
    pub seasons_remaining: u8,
}

pub fn nation_coefficient_rows(game: &Game) -> Vec<NationCoefficientRowView> {
    game.nation_coefficient_rows()
        .into_iter()
        .map(|row| NationCoefficientRowView {
            nation_id: row.nation_id,
            nation_name: row.nation_name,
            rank: row.rank,
            previous_rank: row.previous_rank,
            trend: match row.trend {
                1 => "up",
                -1 => "down",
                _ => "same",
            }
            .to_string(),
            five_year_points: row.five_year_points,
            last_season_points: row.last_season_points,
            reputation: row.reputation,
            baseline_reputation: row.baseline_reputation,
            regen_quality: row.regen_quality,
            baseline_regen_quality: row.baseline_regen_quality,
            broadcast_multiplier: row.broadcast_multiplier,
            reputation_delta: row.reputation as i8 - row.baseline_reputation as i8,
            regen_delta: row.regen_quality as i8 - row.baseline_regen_quality as i8,
            broadcast_delta_percent: (row.broadcast_multiplier - 1.0) * 100.0,
        })
        .collect()
}

pub fn active_economic_weather(game: &Game) -> Option<EconomicWeatherView> {
    let season = game.season_start_year;
    let record = game.active_economic_weather_for(season)?;
    let end_season = record.season + 1;
    let seasons_remaining = (end_season.saturating_sub(season) + 1).min(2) as u8;
    let nation_name = record
        .nation_id
        .and_then(|id| game.world.nation(id))
        .map(|nation| nation.name.clone());
    let description = match record.kind {
        WorldEventKind::BroadcastBoom => format!(
            "{} broadcast revenue is up 12% for both tiers while the boom lasts.",
            nation_name.as_deref().unwrap_or("National")
        ),
        WorldEventKind::TransferCreditCrunch => match &nation_name {
            Some(name) => format!(
                "{name} club transfer budgets are cut 15%; loans, Bosmans, and academies gain an edge."
            ),
            None => {
                "Global transfer budgets are cut 15%; loans, Bosmans, and academies gain an edge."
                    .to_string()
            }
        },
        _ => return None,
    };
    Some(EconomicWeatherView {
        kind: record.kind.code().to_string(),
        label: record.kind.label().to_string(),
        description,
        nation_id: record.nation_id,
        nation_name,
        start_season: record.season,
        end_season,
        seasons_remaining,
    })
}

/// Helper for code paths that want to parse a chapter kind from the UI.
pub fn parse_chapter_kind(kind: &str) -> Result<BoardChapterKind, String> {
    BoardChapterKind::from_code(kind).ok_or_else(|| format!("unknown board chapter {kind}"))
}
