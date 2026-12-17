//! Typed IPC views for the Club Museum, iconic numbers, former players, and
//! storyline job offers.

use serde::{Deserialize, Serialize};
use sim_core::{
    BestXi, ClubEra, ClubEraSeason, FormerClubPlayer, FormerClubPlayerStatus, Game, JobOffer,
    JobOfferWindow, StorylineHook,
};
use specta::Type;

use crate::visual_dto::ClubVisualView;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IconicNumberView {
    pub number: u8,
    pub legend_name: String,
    pub legend_player_id: u32,
    pub retired_season: u32,
    pub holder_player_id: Option<u32>,
    pub holder_name: Option<String>,
    pub holder_age: Option<u8>,
    pub holder_position: Option<String>,
    pub holder_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct IconicSuccessorView {
    pub player_id: u32,
    pub name: String,
    pub age: u8,
    pub position: String,
    pub position_group: String,
    pub squad_tier: String,
    pub current_ability: u8,
    pub squad_number: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FormerPlayerView {
    pub player_id: u32,
    pub player_name: String,
    pub position: String,
    pub position_label: String,
    pub departed_season: u16,
    pub apps: u32,
    pub goals: u32,
    pub assists: u32,
    pub clean_sheets: u32,
    pub avg_rating: f64,
    pub transfer_fee: i64,
    pub retired: bool,
    pub status_kind: String,
    pub status_label: String,
    pub link_player_id: Option<u32>,
    pub link_club_id: Option<u32>,
    pub link_staff_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubEraSeasonView {
    pub season_start_year: u16,
    pub season_label: String,
    pub league_name: String,
    pub league_tier: u8,
    pub league_position: u16,
    pub points: u16,
    pub board_verdict: String,
    pub identity_preset_label: String,
    pub domestic_cup_run: String,
    pub continental_cup_run: String,
    pub top_scorer_name: Option<String>,
    pub top_scorer_detail: Option<String>,
    pub player_of_season_name: Option<String>,
    pub player_of_season_detail: Option<String>,
    pub trophies: u8,
}

impl From<ClubEraSeason> for ClubEraSeasonView {
    fn from(season: ClubEraSeason) -> Self {
        Self {
            season_start_year: season.season_start_year,
            season_label: season.season_label,
            league_name: season.league_name,
            league_tier: season.league_tier,
            league_position: season.league_position,
            points: season.points,
            board_verdict: season.board_verdict,
            identity_preset_label: season.identity_preset_label,
            domestic_cup_run: season.domestic_cup_run,
            continental_cup_run: season.continental_cup_run,
            top_scorer_name: season.top_scorer_name,
            top_scorer_detail: season.top_scorer_detail,
            player_of_season_name: season.player_of_season_name,
            player_of_season_detail: season.player_of_season_detail,
            trophies: season.trophies,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubEraView {
    pub label: String,
    pub title: String,
    pub start_year: u16,
    pub end_year: u16,
    pub headline: String,
    pub trophy_count: u32,
    pub promotion_count: u32,
    pub relegation_count: u32,
    pub top_performer: Option<String>,
    pub seasons: Vec<ClubEraSeasonView>,
}

impl From<ClubEra> for ClubEraView {
    fn from(era: ClubEra) -> Self {
        Self {
            label: era.label,
            title: era.title,
            start_year: era.start_year,
            end_year: era.end_year,
            headline: era.headline,
            trophy_count: era.trophy_count,
            promotion_count: era.promotion_count,
            relegation_count: era.relegation_count,
            top_performer: era.top_performer,
            seasons: era.seasons.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BestXiPlayerView {
    pub player_id: u32,
    pub player_name: String,
    pub position: String,
    pub slot_index: u8,
    pub slot_position: String,
    pub slot_line: String,
    pub slot_lane: u8,
    pub apps: u32,
    pub goals: u32,
    pub assists: u32,
    pub clean_sheets: u32,
    pub avg_rating: f64,
    pub trophies: u32,
    pub score: f64,
    pub player_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BestXiView {
    pub formation: String,
    pub players: Vec<BestXiPlayerView>,
}

fn best_xi_view(best: BestXi) -> BestXiView {
    BestXiView {
        formation: best.formation.code().to_string(),
        players: best
            .players
            .into_iter()
            .map(|player| BestXiPlayerView {
                player_id: player.player_id,
                player_name: player.player_name,
                position: player.position.code().to_string(),
                slot_index: player.slot_index,
                slot_position: player.slot_position.code().to_string(),
                slot_line: player.slot_line,
                slot_lane: player.slot_lane,
                apps: player.apps,
                goals: player.goals,
                assists: player.assists,
                clean_sheets: player.clean_sheets,
                avg_rating: player.avg_rating,
                trophies: player.trophies,
                score: player.score,
                player_exists: player.player_exists,
            })
            .collect(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubMuseumView {
    pub club_id: u32,
    pub club_name: String,
    pub is_user_club: bool,
    pub eras: Vec<ClubEraView>,
    pub best_xi: BestXiView,
    pub iconic_numbers: Vec<IconicNumberView>,
    pub former_players: Vec<FormerPlayerView>,
    pub eligible_successors: Vec<IconicSuccessorView>,
}

fn former_player_view(game: &Game, record: &FormerClubPlayer) -> FormerPlayerView {
    let status = game.former_player_status(record.player_id);
    let (status_kind, status_label, link_player_id, link_club_id, link_staff_id) = match status {
        FormerClubPlayerStatus::Active { club_id } => {
            let label = club_id.map_or_else(
                || "Active (free agent)".to_string(),
                |club_id| format!("Active at {}", club_label(game, club_id)),
            );
            (
                "active".to_string(),
                label,
                game.world.player(record.player_id).map(|player| player.id),
                club_id,
                None,
            )
        }
        FormerClubPlayerStatus::Managing { club_id, .. } => {
            let label = club_id.map_or_else(
                || "Managing (unemployed)".to_string(),
                |club_id| format!("Managing {}", club_label(game, club_id)),
            );
            ("managing".to_string(), label, None, club_id, None)
        }
        FormerClubPlayerStatus::Coaching { club_id, staff_id } => {
            let label = club_id.map_or_else(
                || "Coaching (available)".to_string(),
                |club_id| format!("Coaching at {}", club_label(game, club_id)),
            );
            ("coaching".to_string(), label, None, club_id, Some(staff_id))
        }
        FormerClubPlayerStatus::Retired => (
            "retired".to_string(),
            "Retired".to_string(),
            None,
            None,
            None,
        ),
    };
    FormerPlayerView {
        player_id: record.player_id,
        player_name: record.player_name.clone(),
        position: record.position.code().to_string(),
        position_label: record.position.label().to_string(),
        departed_season: record.departed_season,
        apps: record.apps,
        goals: record.goals,
        assists: record.assists,
        clean_sheets: record.clean_sheets,
        avg_rating: record.avg_rating,
        transfer_fee: record.transfer_fee,
        retired: record.retired,
        status_kind,
        status_label,
        link_player_id,
        link_club_id,
        link_staff_id,
    }
}

fn club_label(game: &Game, club_id: u32) -> String {
    game.world
        .club(club_id)
        .map_or_else(|| format!("Club {club_id}"), |club| club.name.clone())
}

fn position_group_code(position: sim_core::Position) -> &'static str {
    match position.group() {
        sim_core::PositionGroup::Goalkeeper => "GK",
        sim_core::PositionGroup::Defence => "DEF",
        sim_core::PositionGroup::Midfield => "MID",
        sim_core::PositionGroup::Attack => "ATT",
    }
}

pub fn club_museum_view(game: &Game, club_id: u32) -> Result<ClubMuseumView, String> {
    let club = game
        .world
        .club(club_id)
        .ok_or_else(|| format!("club {club_id} does not exist"))?;
    let iconic_numbers = club
        .iconic_numbers
        .iter()
        .map(|record| {
            let holder = record
                .holder_player_id
                .and_then(|holder_id| game.world.player(holder_id));
            IconicNumberView {
                number: record.number,
                legend_name: record.legend_name.clone(),
                legend_player_id: record.legend_player_id,
                retired_season: record.retired_season,
                holder_player_id: record.holder_player_id,
                holder_name: holder.map(|player| player.name.clone()),
                holder_age: holder.map(|player| player.age),
                holder_position: holder.map(|player| player.position.code().to_string()),
                holder_label: holder
                    .map(|_| format!("#{} · Inherited from {}", record.number, record.legend_name)),
            }
        })
        .collect();
    let former_players = game
        .former_club_players_for(club_id)
        .into_iter()
        .map(|record| former_player_view(game, record))
        .collect();
    let eligible_successors = if club_id == game.user_club_id {
        let mut successors: Vec<IconicSuccessorView> = game
            .world
            .players_of_club(club_id)
            .filter(|player| player.age <= 23)
            .map(|player| IconicSuccessorView {
                player_id: player.id,
                name: player.name.clone(),
                age: player.age,
                position: player.position.code().to_string(),
                position_group: position_group_code(player.position).to_string(),
                squad_tier: player.squad_tier.code().to_string(),
                current_ability: player.attributes.position_ability(player.position),
                squad_number: player.squad_number,
            })
            .collect();
        successors.sort_by(|first, second| {
            first
                .age
                .cmp(&second.age)
                .then_with(|| second.current_ability.cmp(&first.current_ability))
                .then_with(|| first.name.cmp(&second.name))
                .then_with(|| first.player_id.cmp(&second.player_id))
        });
        successors
    } else {
        Vec::new()
    };
    Ok(ClubMuseumView {
        club_id: club.id,
        club_name: club.name.clone(),
        is_user_club: club_id == game.user_club_id,
        eras: game
            .club_eras(club_id)
            .into_iter()
            .map(ClubEraView::from)
            .collect(),
        best_xi: best_xi_view(game.all_time_best_xi(club_id)),
        iconic_numbers,
        former_players,
        eligible_successors,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum StorylineHookView {
    DethroneYourDynasty,
    FallenGiantRebuild,
    PostTakeoverContender,
    Tier2PromotionProject,
    ContinentalContender,
}

impl From<StorylineHook> for StorylineHookView {
    fn from(hook: StorylineHook) -> Self {
        match hook {
            StorylineHook::DethroneYourDynasty => Self::DethroneYourDynasty,
            StorylineHook::FallenGiantRebuild => Self::FallenGiantRebuild,
            StorylineHook::PostTakeoverContender => Self::PostTakeoverContender,
            StorylineHook::Tier2PromotionProject => Self::Tier2PromotionProject,
            StorylineHook::ContinentalContender => Self::ContinentalContender,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JobOfferView {
    pub id: u64,
    pub club_id: u32,
    pub club_name: String,
    pub club_short_name: String,
    pub league_name: String,
    pub league_position: Option<u16>,
    pub club_visual: ClubVisualView,
    pub window: String,
    pub window_label: String,
    pub storyline_hook: StorylineHookView,
    pub storyline_hook_label: String,
    pub narrative: String,
    pub offered_on_iso: String,
    pub expires_on_iso: String,
    pub former_club_id: Option<u32>,
    pub former_club_name: Option<String>,
}

pub fn job_offer_view(game: &Game, offer: &JobOffer) -> JobOfferView {
    let club = game.world.club(offer.club_id);
    let visual = club.map(ClubVisualView::from).unwrap_or_else(|| {
        let primary = sim_core::Color::rgb(51, 65, 85);
        let secondary = sim_core::Color::rgb(15, 23, 42);
        let colors = sim_core::ClubColors { primary, secondary };
        ClubVisualView::from_parts(
            primary,
            secondary,
            sim_core::derive_club_visual_identity(offer.club_id, colors),
        )
    });
    let window = match offer.window {
        JobOfferWindow::January => "january",
        JobOfferWindow::Summer => "summer",
    };
    JobOfferView {
        id: offer.id,
        club_id: offer.club_id,
        club_name: club.map_or_else(
            || format!("Club {}", offer.club_id),
            |club| club.name.clone(),
        ),
        club_short_name: club.map_or_else(|| "CLB".to_string(), |club| club.short_name.clone()),
        league_name: club
            .and_then(|club| game.world.league(club.league_id))
            .map_or_else(|| "League".to_string(), |league| league.name.clone()),
        league_position: club.and_then(|club| {
            game.league_table(club.league_id)
                .and_then(|table| table.position_of(club.id))
        }),
        club_visual: visual,
        window: window.to_string(),
        window_label: offer.window.label().to_string(),
        storyline_hook: offer.storyline_hook.into(),
        storyline_hook_label: offer.storyline_hook.label().to_string(),
        narrative: offer.narrative.clone(),
        offered_on_iso: offer.offered_on.to_iso(),
        expires_on_iso: offer.expires_on.to_iso(),
        former_club_id: offer.former_club_id,
        former_club_name: offer
            .former_club_id
            .map(|club_id| club_label(game, club_id)),
    }
}

pub fn job_offers(game: &Game) -> Vec<JobOfferView> {
    game.active_job_offers()
        .into_iter()
        .map(|offer| job_offer_view(game, offer))
        .collect()
}
