//! Lightweight hover-card preview payloads.
//!
//! These read only what the compact card needs, so hovering a player or club
//! name never pulls the full profile or club screen payload over IPC.

use serde::{Deserialize, Serialize};
use sim_core::{player_value, Game, Position};
use specta::Type;

use crate::career_dto;
use crate::visual_dto::{BadgeMotifView, BadgePatternView, BadgeShapeView, ClubVisualView};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerPreviewView {
    pub id: u32,
    pub name: String,
    pub club_id: Option<u32>,
    pub club_name: String,
    pub club_short: String,
    pub position: String,
    pub position_label: String,
    pub secondary_positions: Vec<String>,
    pub age: u8,
    /// Assistant-manager star rating (1.0–5.0, half-star steps).
    pub star_rating: f32,
    /// Condition, 0-100.
    pub condition: u8,
    /// 1-20, with 10 neutral.
    pub form: u8,
    pub market_value: i64,
    pub contract_expires: String,
    pub contract_expires_iso: String,
    pub injured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubPreviewView {
    pub id: u32,
    pub name: String,
    pub short_name: String,
    pub league_id: u32,
    pub league_name: String,
    pub league_tier: u8,
    pub position: Option<u16>,
    /// Most recent league results, newest first.
    pub form: Vec<String>,
    pub reputation: u8,
    pub identity_preset_label: String,
    pub identity_ethos_label: String,
    pub identity_in_possession: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
}

fn position_list(positions: &[Position]) -> Vec<String> {
    positions
        .iter()
        .map(|position| position.code().to_string())
        .collect()
}

pub fn player_preview(game: &Game, player_id: u32) -> Result<PlayerPreviewView, String> {
    let player = game
        .world
        .player(player_id)
        .ok_or_else(|| format!("player {player_id} does not exist"))?;
    let club = player.club_id.and_then(|club_id| game.world.club(club_id));
    Ok(PlayerPreviewView {
        id: player.id,
        name: player.name.clone(),
        club_id: player.club_id,
        club_name: club.map_or_else(|| "Free agent".to_string(), |club| club.name.clone()),
        club_short: club.map_or_else(|| "FA".to_string(), |club| club.short_name.clone()),
        position: player.position.code().to_string(),
        position_label: player.position.label().to_string(),
        secondary_positions: position_list(&player.secondary_positions),
        age: player.age,
        star_rating: career_dto::star_rating_for_player(game, player),
        condition: player.fitness,
        form: player.form,
        market_value: player_value(player),
        contract_expires: player.contract_expires.to_string(),
        contract_expires_iso: player.contract_expires.to_iso(),
        injured: game.is_injured(player.id),
    })
}

pub fn club_preview(game: &Game, club_id: u32) -> Result<ClubPreviewView, String> {
    let club = game
        .world
        .club(club_id)
        .ok_or_else(|| format!("club {club_id} does not exist"))?;
    let league = game
        .world
        .league(club.league_id)
        .ok_or_else(|| format!("league {} is not loaded", club.league_id))?;
    let visual = ClubVisualView::from(club);
    let identity = game.club_identity(club_id);
    Ok(ClubPreviewView {
        id: club.id,
        name: club.name.clone(),
        short_name: club.short_name.clone(),
        league_id: league.id,
        league_name: league.name.clone(),
        league_tier: league.tier,
        position: game
            .league_table(league.id)
            .and_then(|table| table.position_of(club.id)),
        form: career_dto::form_for(game, club_id, league.id, game.date),
        reputation: club.reputation,
        identity_preset_label: identity.preset.label().to_string(),
        identity_ethos_label: identity.squad_ethos.label().to_string(),
        identity_in_possession: identity.preset.in_possession().to_string(),
        primary_color: visual.primary_color,
        secondary_color: visual.secondary_color,
        badge_shape: visual.badge_shape,
        badge_pattern: visual.badge_pattern,
        badge_motif: visual.badge_motif,
        badge_established: visual.badge_established,
        badge_text: visual.badge_text,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::NewGameConfig;

    #[test]
    fn preview_lookups_return_lightweight_card_data() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let player_id = game.world.players[0].id;
        let player = player_preview(&game, player_id).expect("player preview");
        assert_eq!(player.id, player_id);
        assert!(!player.name.is_empty());
        assert!(player.star_rating >= 1.0 && player.star_rating <= 5.0);
        assert!(!player.contract_expires_iso.is_empty());

        let club_id = game.user_club_id;
        let club = club_preview(&game, club_id).expect("club preview");
        assert_eq!(club.id, club_id);
        assert!(!club.league_name.is_empty());
        assert!(!club.identity_preset_label.is_empty());
    }
}
