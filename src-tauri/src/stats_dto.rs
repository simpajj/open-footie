//! Typed IPC views for the League screen's Player Stats and Club Stats tabs.

use serde::{Deserialize, Serialize};
use sim_core::{league_club_stats, league_player_stats, Game};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeaguePlayerStatRowView {
    pub player_id: u32,
    pub player_name: String,
    pub club_id: u32,
    pub club_name: String,
    pub position: String,
    pub position_group: String,
    pub apps: u16,
    pub starts: u16,
    pub minutes: u16,
    pub goals: u16,
    pub assists: u16,
    pub goal_contributions: u16,
    pub average_rating: f64,
    pub clean_sheets: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueClubStatRowView {
    pub club_id: u32,
    pub club_name: String,
    pub short_name: String,
    pub played: u16,
    pub average_possession: f64,
    pub shots_per_game: f64,
    pub goals_for: u16,
    pub goals_against: u16,
    pub clean_sheets: u16,
    pub average_attendance: f64,
    pub capacity_fill_percent: f64,
    pub yellow_cards: u16,
    pub red_cards: u16,
    pub identity_alignment: f64,
}

pub fn league_player_stats_view(
    game: &Game,
    league_id: u32,
) -> Result<Vec<LeaguePlayerStatRowView>, String> {
    game.world
        .league(league_id)
        .ok_or_else(|| format!("league {league_id} is not loaded"))?;
    Ok(league_player_stats(game, league_id)
        .into_iter()
        .map(|line| LeaguePlayerStatRowView {
            player_id: line.player_id,
            player_name: line.player_name,
            club_id: line.club_id,
            club_name: line.club_name,
            position: line.position,
            position_group: line.position_group,
            apps: line.apps,
            starts: line.starts,
            minutes: line.minutes,
            goals: line.goals,
            assists: line.assists,
            goal_contributions: line.goal_contributions,
            average_rating: line.average_rating,
            clean_sheets: line.clean_sheets,
            yellow_cards: line.yellow_cards,
            red_cards: line.red_cards,
        })
        .collect())
}

pub fn league_club_stats_view(
    game: &Game,
    league_id: u32,
) -> Result<Vec<LeagueClubStatRowView>, String> {
    game.world
        .league(league_id)
        .ok_or_else(|| format!("league {league_id} is not loaded"))?;
    Ok(league_club_stats(game, league_id)
        .into_iter()
        .map(|line| LeagueClubStatRowView {
            club_id: line.club_id,
            club_name: line.club_name,
            short_name: line.short_name,
            played: line.played,
            average_possession: line.average_possession,
            shots_per_game: line.shots_per_game,
            goals_for: line.goals_for,
            goals_against: line.goals_against,
            clean_sheets: line.clean_sheets,
            average_attendance: line.average_attendance,
            capacity_fill_percent: line.capacity_fill_percent,
            yellow_cards: line.yellow_cards,
            red_cards: line.red_cards,
            identity_alignment: line.identity_alignment,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{NewGameConfig, StopReason};

    #[test]
    fn league_stats_views_only_include_the_requested_division() {
        let mut game = Game::new(NewGameConfig::default()).expect("game");
        for _ in 0..20 {
            let report = game.advance_day().expect("advance");
            if report.stop == Some(StopReason::UserMatch) {
                break;
            }
        }
        let league_id = game.user_league_id();
        let players = league_player_stats_view(&game, league_id).expect("player stats");
        assert!(!players.is_empty());
        assert!(players.iter().all(|row| row.apps > 0));
        assert!(players.iter().all(|row| row.club_id > 0));
        let clubs = league_club_stats_view(&game, league_id).expect("club stats");
        assert_eq!(clubs.len(), 20);
        assert!(clubs.iter().all(|row| row.played > 0));
        assert!(clubs
            .iter()
            .all(|row| (0.0..=100.0).contains(&row.average_possession)));
        assert!(clubs
            .iter()
            .all(|row| (0.0..=100.0).contains(&row.capacity_fill_percent)));
    }
}
