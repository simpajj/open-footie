//! Season tables, player statistics, and match ratings.
//!
//! These are deliberately plain data types: the career loop folds match reports
//! into them, SQLite saves them, and the IPC layer mirrors them for React. None
//! of the code here knows about Tauri, SQLite, or prose.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::attributes::{Position, PositionGroup};
use crate::match_engine::{MatchEvent, MatchReport, MatchTeam};
use crate::{ClubId, LeagueId, PlayerId, TeamSide, World};

/// One club's line in a league table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueTableRow {
    pub position: u16,
    pub club_id: ClubId,
    pub club_name: String,
    pub short_name: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub goal_difference: i16,
    pub points: u16,
}

impl LeagueTableRow {
    fn new(club: &crate::Club) -> Self {
        Self {
            position: 0,
            club_id: club.id,
            club_name: club.name.clone(),
            short_name: club.short_name.clone(),
            played: 0,
            won: 0,
            drawn: 0,
            lost: 0,
            goals_for: 0,
            goals_against: 0,
            goal_difference: 0,
            points: 0,
        }
    }

    fn refresh_goal_difference(&mut self) {
        self.goal_difference = self.goals_for as i16 - self.goals_against as i16;
    }

    pub fn goal_difference_label(&self) -> String {
        if self.goal_difference > 0 {
            format!("+{}", self.goal_difference)
        } else {
            self.goal_difference.to_string()
        }
    }
}

/// A sorted league table for one division and one season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueTable {
    pub league_id: LeagueId,
    pub league_name: String,
    pub season_label: String,
    pub rows: Vec<LeagueTableRow>,
}

impl LeagueTable {
    /// Build an empty table for the clubs currently in `league_id`.
    pub fn new(
        world: &World,
        league_id: LeagueId,
        season_label: impl Into<String>,
    ) -> Option<Self> {
        let league = world.league(league_id)?;
        let rows: Vec<LeagueTableRow> = world
            .clubs_in_league(league_id)
            .map(LeagueTableRow::new)
            .collect();
        let mut table = Self {
            league_id,
            league_name: league.name.clone(),
            season_label: season_label.into(),
            rows,
        };
        table.sort();
        Some(table)
    }

    /// Rebuild a table from every completed fixture in one season, useful when a
    /// save is imported or a table needs to be verified against fixtures.
    pub fn from_fixtures(
        world: &World,
        league_id: LeagueId,
        season_start_year: u16,
    ) -> Option<Self> {
        let season_label = crate::Season::new(season_start_year).label();
        let mut table = Self::new(world, league_id, season_label)?;
        for fixture in world.fixtures.iter().filter(|fixture| {
            fixture.league_id == league_id && fixture.season_start_year == season_start_year
        }) {
            if let Some(result) = fixture.result {
                table.apply_result(
                    fixture.home_club_id,
                    fixture.away_club_id,
                    result.home_goals,
                    result.away_goals,
                );
            }
        }
        table.sort();
        Some(table)
    }

    /// Add one result and re-sort the table.
    pub fn apply_result(
        &mut self,
        home_club_id: ClubId,
        away_club_id: ClubId,
        home_goals: u8,
        away_goals: u8,
    ) {
        let Some(home_index) = self.row_index(home_club_id) else {
            return;
        };
        let Some(away_index) = self.row_index(away_club_id) else {
            return;
        };
        if home_index == away_index {
            return;
        }

        {
            let home = &mut self.rows[home_index];
            home.played = home.played.saturating_add(1);
            home.goals_for = home.goals_for.saturating_add(u16::from(home_goals));
            home.goals_against = home.goals_against.saturating_add(u16::from(away_goals));
            home.refresh_goal_difference();
        }
        {
            let away = &mut self.rows[away_index];
            away.played = away.played.saturating_add(1);
            away.goals_for = away.goals_for.saturating_add(u16::from(away_goals));
            away.goals_against = away.goals_against.saturating_add(u16::from(home_goals));
            away.refresh_goal_difference();
        }

        match home_goals.cmp(&away_goals) {
            std::cmp::Ordering::Greater => {
                let home = &mut self.rows[home_index];
                home.won = home.won.saturating_add(1);
                home.points = home.points.saturating_add(3);
                self.rows[away_index].lost = self.rows[away_index].lost.saturating_add(1);
            }
            std::cmp::Ordering::Less => {
                let away = &mut self.rows[away_index];
                away.won = away.won.saturating_add(1);
                away.points = away.points.saturating_add(3);
                self.rows[home_index].lost = self.rows[home_index].lost.saturating_add(1);
            }
            std::cmp::Ordering::Equal => {
                self.rows[home_index].drawn = self.rows[home_index].drawn.saturating_add(1);
                self.rows[home_index].points = self.rows[home_index].points.saturating_add(1);
                self.rows[away_index].drawn = self.rows[away_index].drawn.saturating_add(1);
                self.rows[away_index].points = self.rows[away_index].points.saturating_add(1);
            }
        }

        self.sort();
    }

    fn row_index(&self, club_id: ClubId) -> Option<usize> {
        self.rows.iter().position(|row| row.club_id == club_id)
    }

    pub fn row(&self, club_id: ClubId) -> Option<&LeagueTableRow> {
        self.rows.iter().find(|row| row.club_id == club_id)
    }

    pub fn position_of(&self, club_id: ClubId) -> Option<u16> {
        self.row(club_id).map(|row| row.position)
    }

    pub fn leader(&self) -> Option<&LeagueTableRow> {
        self.rows.first()
    }

    /// Sort by points, goal difference, goals scored, then name. Position is
    /// assigned after sorting so a JSON table always reads top to bottom.
    pub fn sort(&mut self) {
        self.rows.sort_by(|first, second| {
            Reverse(first.points)
                .cmp(&Reverse(second.points))
                .then_with(|| Reverse(first.goal_difference).cmp(&Reverse(second.goal_difference)))
                .then_with(|| Reverse(first.goals_for).cmp(&Reverse(second.goals_for)))
                .then_with(|| first.club_name.cmp(&second.club_name))
                .then_with(|| first.club_id.cmp(&second.club_id))
        });
        for (index, row) in self.rows.iter_mut().enumerate() {
            row.position = index as u16 + 1;
        }
    }

    /// Assert the table obeys the arithmetic its own columns imply.
    pub fn validate(&self) -> Result<(), String> {
        let mut clubs = std::collections::HashSet::new();
        for (index, row) in self.rows.iter().enumerate() {
            if !clubs.insert(row.club_id) {
                return Err(format!(
                    "league {} table repeats club {}",
                    self.league_id, row.club_id
                ));
            }
            if row.position != index as u16 + 1 {
                return Err(format!(
                    "league {} has out-of-order position {} at row {}",
                    self.league_id, row.position, index
                ));
            }
            if row.played != row.won + row.drawn + row.lost {
                return Err(format!(
                    "club {} played {} but W/D/L sums to {}",
                    row.club_id,
                    row.played,
                    row.won + row.drawn + row.lost
                ));
            }
            if row.points != row.won.saturating_mul(3) + row.drawn {
                return Err(format!(
                    "club {} has {} points from {} wins and {} draws",
                    row.club_id, row.points, row.won, row.drawn
                ));
            }
            if row.goal_difference != row.goals_for as i16 - row.goals_against as i16 {
                return Err(format!(
                    "club {} goal difference does not match goals",
                    row.club_id
                ));
            }
        }
        Ok(())
    }
}

/// One player's season line. Ratings are accumulated as a total so the average
/// never suffers from repeated rounding and never becomes NaN.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSeasonStats {
    pub player_id: PlayerId,
    pub club_id: Option<ClubId>,
    pub apps: u16,
    pub starts: u16,
    pub goals: u16,
    pub assists: u16,
    pub minutes: u16,
    pub rating_total: f64,
    pub rating_count: u16,
    /// Appearances where the player's side conceded nothing. Shown in the
    /// season awards and used to break keeper/defender ties.
    #[serde(default)]
    pub clean_sheets: u16,
}

impl PlayerSeasonStats {
    pub fn new(player_id: PlayerId, club_id: Option<ClubId>) -> Self {
        Self {
            player_id,
            club_id,
            apps: 0,
            starts: 0,
            goals: 0,
            assists: 0,
            minutes: 0,
            rating_total: 0.0,
            rating_count: 0,
            clean_sheets: 0,
        }
    }

    /// Average match rating on the 1.0–10.0 scale, or `0.0` before a debut.
    pub fn average_rating(&self) -> f64 {
        if self.rating_count == 0 || !self.rating_total.is_finite() {
            0.0
        } else {
            (self.rating_total / f64::from(self.rating_count)).clamp(1.0, 10.0)
        }
    }

    pub fn has_played(&self) -> bool {
        self.apps > 0 && self.minutes > 0
    }
}

/// A player's contribution in one match, before it is folded into season stats.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PlayerMatchRating {
    pub player_id: PlayerId,
    pub club_id: ClubId,
    pub started: bool,
    pub minutes: u16,
    pub goals: u16,
    pub assists: u16,
    /// Goals the player's own side conceded in that match.
    pub conceded: u8,
    pub rating: f64,
}

#[derive(Debug, Clone, Copy)]
struct RatingLine {
    player_id: PlayerId,
    club_id: ClubId,
    started: bool,
    minutes: u16,
    goals: u16,
    assists: u16,
    conceded: u8,
    rating: f64,
}

/// Rate every player who appeared in a finished match.
///
/// The formula is intentionally legible: a neutral 6.0, a small result swing,
/// then rewards for goals, assists, key actions, and clean sheets. It is built
/// from the event stream, so a 4-3 thriller and a dour 0-0 still tell a story.
pub fn rate_match(
    report: &MatchReport,
    home_team: &MatchTeam,
    away_team: &MatchTeam,
) -> Vec<PlayerMatchRating> {
    let mut lines: BTreeMap<PlayerId, RatingLine> = BTreeMap::new();

    for (team, club_id) in [
        (home_team, report.home_club_id),
        (away_team, report.away_club_id),
    ] {
        for player_id in &team.starters {
            lines.entry(*player_id).or_insert(RatingLine {
                player_id: *player_id,
                club_id,
                started: true,
                minutes: 90,
                goals: 0,
                assists: 0,
                conceded: 0,
                rating: 6.0,
            });
        }
    }

    let result_swing = |club_id: ClubId| -> f64 {
        let is_home = club_id == report.home_club_id;
        let (scored, conceded) = if is_home {
            (report.home_goals, report.away_goals)
        } else {
            (report.away_goals, report.home_goals)
        };
        if scored > conceded {
            0.35
        } else if scored < conceded {
            -0.35
        } else {
            0.0
        }
    };

    for event in &report.events {
        let Some(side) = event.side() else {
            continue;
        };
        let club_id = match side {
            TeamSide::Home => report.home_club_id,
            TeamSide::Away => report.away_club_id,
        };
        match event {
            MatchEvent::Goal { scorer, assist, .. } => {
                if let Some(line) = lines.get_mut(scorer) {
                    line.goals = line.goals.saturating_add(1);
                    line.rating += 1.15;
                }
                if let Some(assist) = assist {
                    if let Some(line) = lines.get_mut(assist) {
                        line.assists = line.assists.saturating_add(1);
                        line.rating += 0.65;
                    }
                }
            }
            MatchEvent::ShotOnTarget { shooter, .. } => {
                add_rating(&mut lines, *shooter, 0.08);
            }
            MatchEvent::ShotOffTarget { shooter, .. } => {
                add_rating(&mut lines, *shooter, -0.03);
            }
            MatchEvent::Woodwork { shooter, .. } => {
                add_rating(&mut lines, *shooter, 0.05);
            }
            MatchEvent::Save { keeper, .. } => {
                add_rating(&mut lines, *keeper, 0.12);
            }
            MatchEvent::Pass {
                from,
                interceptor,
                completed,
                ..
            } => {
                if *completed {
                    if event.tags().contains(&crate::StatTag::KeyPass) {
                        add_rating(&mut lines, *from, 0.08);
                    }
                } else if let Some(interceptor) = interceptor {
                    add_rating(&mut lines, *interceptor, 0.03);
                }
            }
            MatchEvent::Dribble {
                player,
                tackler,
                completed,
                ..
            } => {
                if *completed {
                    add_rating(&mut lines, *player, 0.04);
                } else if let Some(tackler) = tackler {
                    add_rating(&mut lines, *tackler, 0.05);
                }
            }
            MatchEvent::YellowCard { player, .. } => {
                add_rating(&mut lines, *player, -0.2);
            }
            MatchEvent::RedCard { player, .. } => {
                add_rating(&mut lines, *player, -1.0);
            }
            MatchEvent::Substitution {
                player_off,
                player_on,
                ctx,
                ..
            } => {
                if let Some(line) = lines.get_mut(player_off) {
                    line.minutes = u16::from(ctx.minute).min(90);
                }
                lines.entry(*player_on).or_insert(RatingLine {
                    player_id: *player_on,
                    club_id,
                    started: false,
                    minutes: 90u16.saturating_sub(u16::from(ctx.minute)),
                    goals: 0,
                    assists: 0,
                    conceded: 0,
                    rating: 6.0,
                });
            }
            MatchEvent::Injury { .. }
            | MatchEvent::KickOff { .. }
            | MatchEvent::HighlightStart { .. }
            | MatchEvent::FullTime { .. } => {}
        }
    }

    // Apply the result swing exactly once, plus clean-sheet/goals-conceded
    // adjustments for keepers and defenders.
    for line in lines.values_mut() {
        line.rating += result_swing(line.club_id);
        let is_home = line.club_id == report.home_club_id;
        let conceded = if is_home {
            report.away_goals
        } else {
            report.home_goals
        };
        line.conceded = conceded.min(255) as u8;
        let team = if is_home { home_team } else { away_team };
        let position = team.player(line.player_id).map(|player| player.position);
        if matches!(
            position.map(Position::group),
            Some(PositionGroup::Goalkeeper | PositionGroup::Defence)
        ) {
            if conceded == 0 {
                line.rating += 0.35;
            } else {
                line.rating -= f64::from(conceded) * 0.08;
            }
        }
        if !line.rating.is_finite() {
            line.rating = 6.0;
        }
        line.rating = (line.rating.clamp(1.0, 10.0) * 100.0).round() / 100.0;
    }

    lines
        .into_values()
        .filter(|line| line.minutes > 0)
        .map(|line| PlayerMatchRating {
            player_id: line.player_id,
            club_id: line.club_id,
            started: line.started,
            minutes: line.minutes,
            goals: line.goals,
            assists: line.assists,
            conceded: line.conceded,
            rating: line.rating,
        })
        .collect()
}

fn add_rating(lines: &mut BTreeMap<PlayerId, RatingLine>, player_id: PlayerId, delta: f64) {
    if let Some(line) = lines.get_mut(&player_id) {
        line.rating += delta;
    }
}

/// Fold one match's ratings into the season table.
pub fn record_match_stats(
    stats: &mut BTreeMap<PlayerId, PlayerSeasonStats>,
    ratings: &[PlayerMatchRating],
) {
    for rating in ratings {
        if rating.minutes == 0 {
            continue;
        }
        let entry = stats
            .entry(rating.player_id)
            .or_insert_with(|| PlayerSeasonStats::new(rating.player_id, Some(rating.club_id)));
        entry.club_id = Some(rating.club_id);
        entry.apps = entry.apps.saturating_add(1);
        if rating.started {
            entry.starts = entry.starts.saturating_add(1);
        }
        entry.goals = entry.goals.saturating_add(rating.goals);
        entry.assists = entry.assists.saturating_add(rating.assists);
        entry.minutes = entry.minutes.saturating_add(rating.minutes);
        entry.rating_total += rating.rating;
        entry.rating_count = entry.rating_count.saturating_add(1);
        if rating.conceded == 0 {
            entry.clean_sheets = entry.clean_sheets.saturating_add(1);
        }
    }
}

/// A top-scorer line with names resolved for the CLI and future UI screens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopScorer {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_name: String,
    pub goals: u16,
}

/// The leading scorers, sorted by goals then name. Only players who scored are
/// returned, which keeps a quiet season honest.
pub fn top_scorers(
    stats: &BTreeMap<PlayerId, PlayerSeasonStats>,
    world: &World,
    limit: usize,
) -> Vec<TopScorer> {
    let mut scorers: Vec<TopScorer> = stats
        .values()
        .filter(|line| line.goals > 0)
        .map(|line| {
            let player = world.player(line.player_id);
            let club_name = line
                .club_id
                .and_then(|club_id| world.club(club_id))
                .map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
            TopScorer {
                player_id: line.player_id,
                player_name: player.map_or_else(
                    || "Unknown player".to_string(),
                    |player| player.name.clone(),
                ),
                club_name,
                goals: line.goals,
            }
        })
        .collect();
    scorers.sort_by(|first, second| {
        second
            .goals
            .cmp(&first.goals)
            .then_with(|| first.player_name.cmp(&second.player_name))
            .then_with(|| first.player_id.cmp(&second.player_id))
    });
    scorers.truncate(limit);
    scorers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate_world, simulate_match, MatchConfig, Tactics, WorldGenConfig};

    #[test]
    fn a_league_table_starts_empty_and_sorts_after_results() {
        let world = generate_world(&WorldGenConfig::default());
        let league = &world.leagues[0];
        let mut table =
            LeagueTable::new(&world, league.id, "2025/26").expect("league table exists");

        assert_eq!(table.rows.len(), 20);
        for row in &table.rows {
            assert_eq!(row.played, 0);
            assert_eq!(row.points, 0);
        }
        table.sort();
        table.validate().expect("an empty table is valid");

        let home = table.rows[0].club_id;
        let away = table.rows[1].club_id;
        table.apply_result(home, away, 3, 1);
        table.validate().expect("table arithmetic holds");
        assert_eq!(table.row(home).expect("home row").points, 3);
        assert_eq!(table.row(home).expect("home row").goal_difference, 2);
        assert_eq!(table.row(away).expect("away row").lost, 1);
    }

    #[test]
    fn table_rebuilds_from_completed_fixtures() {
        let mut world = generate_world(&WorldGenConfig::default());
        let fixture = world
            .fixtures
            .iter_mut()
            .find(|fixture| fixture.league_id == 1)
            .expect("league fixture");
        fixture.result = Some(crate::MatchResult {
            home_goals: 2,
            away_goals: 0,
        });
        let table = LeagueTable::from_fixtures(&world, 1, world.season_start_year)
            .expect("table from fixtures");
        let total_played: u16 = table.rows.iter().map(|row| row.played).sum();
        assert_eq!(total_played, 2);
        table.validate().expect("fixture-derived table is valid");
    }

    #[test]
    fn match_ratings_are_bounded_and_never_nan() {
        let world = generate_world(&WorldGenConfig::default());
        let home = MatchTeam::from_world(&world, 1, Tactics::default()).expect("home team");
        let away = MatchTeam::from_world(&world, 2, Tactics::default()).expect("away team");
        let report = simulate_match(MatchConfig::new(42, home.clone(), away.clone()))
            .expect("match simulates");

        let ratings = rate_match(&report, &home, &away);
        assert_eq!(ratings.len(), 22);
        for rating in ratings {
            assert!(rating.rating.is_finite());
            assert!(
                (1.0..=10.0).contains(&rating.rating),
                "rating {} is outside 1.0..=10.0",
                rating.rating
            );
            assert!(rating.minutes > 0);
        }
    }

    #[test]
    fn top_scorers_are_sorted_by_goals_not_name() {
        let world = generate_world(&WorldGenConfig::default());
        let mut stats = BTreeMap::new();
        for (player_id, goals) in [(1, 3), (2, 12), (3, 7)] {
            let mut line = PlayerSeasonStats::new(player_id, Some(1));
            line.apps = 10;
            line.minutes = 900;
            line.goals = goals;
            line.rating_count = 10;
            line.rating_total = 65.0;
            stats.insert(player_id, line);
        }
        let leaders = top_scorers(&stats, &world, 3);
        assert_eq!(
            leaders.iter().map(|line| line.goals).collect::<Vec<_>>(),
            vec![12, 7, 3]
        );
    }

    #[test]
    fn season_stats_accumulate_a_clean_average() {
        let ratings = vec![
            PlayerMatchRating {
                player_id: 1,
                club_id: 1,
                started: true,
                minutes: 90,
                goals: 1,
                assists: 0,
                conceded: 1,
                rating: 7.4,
            },
            PlayerMatchRating {
                player_id: 1,
                club_id: 1,
                started: true,
                minutes: 70,
                goals: 0,
                assists: 1,
                conceded: 0,
                rating: 6.6,
            },
        ];
        let mut stats = BTreeMap::new();
        record_match_stats(&mut stats, &ratings);
        let line = stats.get(&1).expect("stats entry");
        assert_eq!(line.apps, 2);
        assert_eq!(line.goals, 1);
        assert_eq!(line.assists, 1);
        assert_eq!(line.minutes, 160);
        assert!((line.average_rating() - 7.0).abs() < f64::EPSILON);
    }
}
