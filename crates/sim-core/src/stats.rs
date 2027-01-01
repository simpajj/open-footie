//! Season tables, player statistics, and match ratings.
//!
//! These are deliberately plain data types: the career loop folds match reports
//! into them, SQLite saves them, and the IPC layer mirrors them for React. None
//! of the code here knows about Tauri, SQLite, or prose.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::attributes::{Position, PositionGroup};
use crate::match_engine::{MatchEvent, MatchReport, MatchTeam, TeamMatchStats};
use crate::{ClubId, FixtureId, LeagueId, PlayerId, TeamSide, World};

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
    #[serde(default)]
    pub yellow_cards: u16,
    #[serde(default)]
    pub red_cards: u16,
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
            yellow_cards: 0,
            red_cards: 0,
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
    #[serde(default)]
    pub yellow_cards: u16,
    #[serde(default)]
    pub red_cards: u16,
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
    yellow_cards: u16,
    red_cards: u16,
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
                yellow_cards: 0,
                red_cards: 0,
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
                if let Some(line) = lines.get_mut(player) {
                    line.yellow_cards = line.yellow_cards.saturating_add(1);
                }
                add_rating(&mut lines, *player, -0.2);
            }
            MatchEvent::RedCard { player, .. } => {
                if let Some(line) = lines.get_mut(player) {
                    line.red_cards = line.red_cards.saturating_add(1);
                }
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
                    yellow_cards: 0,
                    red_cards: 0,
                });
            }
            MatchEvent::Injury { .. }
            | MatchEvent::KickOff { .. }
            | MatchEvent::HighlightStart { .. }
            | MatchEvent::FullTime { .. }
            | MatchEvent::PressureShift { .. } => {}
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
        line.conceded = conceded;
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
            yellow_cards: line.yellow_cards,
            red_cards: line.red_cards,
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
        entry.yellow_cards = entry.yellow_cards.saturating_add(rating.yellow_cards);
        entry.red_cards = entry.red_cards.saturating_add(rating.red_cards);
    }
}

/// One archived season (or mid-season club stint) in a player's career history.
///
/// `season` is the display label (`2025/26`) and `season_start_year` keeps the
/// rows sortable without parsing prose. `transfer_fee` is `Some` only when the
/// player arrived at the club through a transfer that season.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerCareerSeason {
    pub season: String,
    pub season_start_year: u16,
    pub club_id: Option<ClubId>,
    pub club_name: String,
    pub league_id: Option<LeagueId>,
    pub league_name: String,
    pub apps: u16,
    pub starts: u16,
    pub minutes: u16,
    pub goals: u16,
    pub assists: u16,
    pub clean_sheets: u16,
    pub avg_rating: f64,
    pub transfer_fee: Option<i64>,
}

impl PlayerCareerSeason {
    pub fn new(
        season: String,
        season_start_year: u16,
        club_id: Option<ClubId>,
        club_name: String,
        league_id: Option<LeagueId>,
        league_name: String,
        transfer_fee: Option<i64>,
    ) -> Self {
        Self {
            season,
            season_start_year,
            club_id,
            club_name,
            league_id,
            league_name,
            apps: 0,
            starts: 0,
            minutes: 0,
            goals: 0,
            assists: 0,
            clean_sheets: 0,
            avg_rating: 0.0,
            transfer_fee,
        }
    }
}

/// One player line in the monthly awards shortlist.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthlyPlayerAward {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_id: Option<ClubId>,
    pub club_name: String,
    pub detail: String,
    pub goals: u16,
}

/// The manager award for one division and calendar month.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthlyManagerAward {
    pub club_id: ClubId,
    pub club_name: String,
    pub detail: String,
}

/// Monthly awards for the user's division: top-three player shortlist plus the
/// manager winner and runner-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthlyAwards {
    pub season_start_year: u16,
    pub year: u16,
    pub month: u8,
    pub month_label: String,
    pub league_id: LeagueId,
    pub league_name: String,
    pub player_of_month: Option<MonthlyPlayerAward>,
    #[serde(default)]
    pub player_shortlist: Vec<MonthlyPlayerAward>,
    pub manager_of_month: Option<MonthlyManagerAward>,
    pub manager_runner_up: Option<MonthlyManagerAward>,
}

/// Compact career honour or appearance milestone shown on the player profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerCareerHonor {
    pub season: String,
    pub season_start_year: u16,
    /// `league_title`, `golden_boot`, `player_of_season`, `player_of_month`,
    /// or `appearance_milestone`.
    pub kind: String,
    pub label: String,
    pub club_name: String,
}

/// Season-level club totals accumulated from every simulated match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClubSeasonStats {
    pub club_id: ClubId,
    pub matches: u16,
    pub possession_sum: f64,
    pub shots: u32,
    pub goals_for: u16,
    pub goals_against: u16,
    pub clean_sheets: u16,
    pub attendance_total: u64,
    pub capacity_total: u64,
    /// Home league matches with recorded attendance. Missing on older saves.
    #[serde(default)]
    pub home_matches: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
    pub identity_alignment_sum: u32,
    pub identity_matches: u16,
}

impl ClubSeasonStats {
    pub fn new(club_id: ClubId) -> Self {
        Self {
            club_id,
            matches: 0,
            possession_sum: 0.0,
            shots: 0,
            goals_for: 0,
            goals_against: 0,
            clean_sheets: 0,
            attendance_total: 0,
            capacity_total: 0,
            home_matches: 0,
            yellow_cards: 0,
            red_cards: 0,
            identity_alignment_sum: 0,
            identity_matches: 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn record_match(
        &mut self,
        stats: &TeamMatchStats,
        possession_percent: f64,
        goals_for: u8,
        goals_against: u8,
        is_home: bool,
        attendance: Option<(u64, u64)>,
        identity_alignment: u8,
    ) {
        self.matches = self.matches.saturating_add(1);
        self.possession_sum += possession_percent.clamp(0.0, 100.0);
        self.shots = self.shots.saturating_add(u32::from(stats.shots));
        self.goals_for = self.goals_for.saturating_add(u16::from(goals_for));
        self.goals_against = self.goals_against.saturating_add(u16::from(goals_against));
        if goals_against == 0 {
            self.clean_sheets = self.clean_sheets.saturating_add(1);
        }
        if is_home {
            if let Some((attendance, capacity)) = attendance {
                self.attendance_total = self.attendance_total.saturating_add(attendance);
                self.capacity_total = self.capacity_total.saturating_add(capacity);
                self.home_matches = self.home_matches.saturating_add(1);
            }
        }
        self.yellow_cards = self.yellow_cards.saturating_add(stats.yellow_cards);
        self.red_cards = self.red_cards.saturating_add(stats.red_cards);
        self.identity_alignment_sum = self
            .identity_alignment_sum
            .saturating_add(u32::from(identity_alignment));
        self.identity_matches = self.identity_matches.saturating_add(1);
    }

    pub fn average_possession(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            self.possession_sum / f64::from(self.matches)
        }
    }

    pub fn shots_per_game(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            f64::from(self.shots) / f64::from(self.matches)
        }
    }

    pub fn average_attendance(&self) -> f64 {
        if self.capacity_total == 0 {
            return 0.0;
        }
        let home_matches = if self.home_matches > 0 {
            u32::from(self.home_matches)
        } else {
            // Legacy payloads predate home_matches; half of matches approximates
            // home fixtures in a balanced schedule.
            u32::from(self.matches).div_ceil(2).max(1)
        };
        self.attendance_total as f64 / f64::from(home_matches)
    }

    pub fn capacity_fill_percent(&self) -> f64 {
        if self.capacity_total == 0 {
            0.0
        } else {
            100.0 * self.attendance_total as f64 / self.capacity_total as f64
        }
    }

    pub fn identity_alignment(&self) -> f64 {
        if self.identity_matches == 0 {
            0.0
        } else {
            f64::from(self.identity_alignment_sum) / f64::from(self.identity_matches)
        }
    }
}

/// Deterministic display attendance for one fixture. It never feeds gate income
/// or the match RNG, so adding it cannot move simulation results.
pub fn match_attendance(
    capacity: u32,
    home_reputation: u8,
    away_reputation: u8,
    fixture_id: FixtureId,
) -> u32 {
    if capacity == 0 {
        return 0;
    }
    let base = 45.0 + f64::from(home_reputation) * 1.8 + f64::from(away_reputation) * 0.5;
    let hash = (u64::from(fixture_id)).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
    let jitter = (hash % 9) as i64 - 4;
    let fill = (base.round() as i64 + jitter).clamp(38, 99) as u32;
    (u64::from(capacity) * u64::from(fill) / 100).min(u64::from(capacity)) as u32
}

/// One full league line for the Player Stats sub-tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeaguePlayerStatLine {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_id: ClubId,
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

/// Every player with an appearance in one league, sorted by goals then assists.
pub fn league_player_stats(game: &crate::Game, league_id: LeagueId) -> Vec<LeaguePlayerStatLine> {
    let mut rows: Vec<LeaguePlayerStatLine> = game
        .player_stats
        .values()
        .filter(|line| line.apps > 0)
        .filter_map(|line| {
            let player = game.world.player(line.player_id)?;
            let club_id = player.club_id?;
            let club = game.world.club(club_id)?;
            if club.league_id != league_id {
                return None;
            }
            Some(LeaguePlayerStatLine {
                player_id: player.id,
                player_name: player.name.clone(),
                club_id: club.id,
                club_name: club.name.clone(),
                position: player.position.code().to_string(),
                position_group: position_group_code(player.position.group()).to_string(),
                apps: line.apps,
                starts: line.starts,
                minutes: line.minutes,
                goals: line.goals,
                assists: line.assists,
                goal_contributions: line.goals.saturating_add(line.assists),
                average_rating: line.average_rating(),
                clean_sheets: line.clean_sheets,
                yellow_cards: line.yellow_cards,
                red_cards: line.red_cards,
            })
        })
        .collect();
    rows.sort_by(|first, second| {
        second
            .goals
            .cmp(&first.goals)
            .then_with(|| second.assists.cmp(&first.assists))
            .then_with(|| {
                second
                    .average_rating
                    .partial_cmp(&first.average_rating)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| first.player_name.cmp(&second.player_name))
            .then_with(|| first.player_id.cmp(&second.player_id))
    });
    rows
}

/// One league line for the Club Stats sub-tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeagueClubStatLine {
    pub club_id: ClubId,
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

/// Every club in one league with accumulated match stats, ordered by table rank.
pub fn league_club_stats(game: &crate::Game, league_id: LeagueId) -> Vec<LeagueClubStatLine> {
    let mut rows: Vec<LeagueClubStatLine> = game
        .world
        .clubs_in_league(league_id)
        .map(|club| {
            let stats = game.club_season_stats.get(&club.id);
            let normalised = stats
                .cloned()
                .unwrap_or_else(|| ClubSeasonStats::new(club.id));
            LeagueClubStatLine {
                club_id: club.id,
                club_name: club.name.clone(),
                short_name: club.short_name.clone(),
                played: normalised.matches,
                average_possession: normalised.average_possession(),
                shots_per_game: normalised.shots_per_game(),
                goals_for: normalised.goals_for,
                goals_against: normalised.goals_against,
                clean_sheets: normalised.clean_sheets,
                average_attendance: normalised.average_attendance(),
                capacity_fill_percent: normalised.capacity_fill_percent(),
                yellow_cards: normalised.yellow_cards,
                red_cards: normalised.red_cards,
                // Use the same rolling style profile as Club -> Identity so the
                // league table and identity screen never disagree.
                identity_alignment: f64::from(game.club_style_profile(club.id).alignment_score),
            }
        })
        .collect();
    rows.sort_by(|first, second| {
        let first_table = game
            .league_table(league_id)
            .and_then(|table| table.position_of(first.club_id))
            .unwrap_or(u16::MAX);
        let second_table = game
            .league_table(league_id)
            .and_then(|table| table.position_of(second.club_id))
            .unwrap_or(u16::MAX);
        first_table
            .cmp(&second_table)
            .then_with(|| first.club_name.cmp(&second.club_name))
    });
    rows
}

fn position_group_code(group: PositionGroup) -> &'static str {
    match group {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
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
                yellow_cards: 0,
                red_cards: 0,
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
                yellow_cards: 1,
                red_cards: 0,
            },
        ];
        let mut stats = BTreeMap::new();
        record_match_stats(&mut stats, &ratings);
        let line = stats.get(&1).expect("stats entry");
        assert_eq!(line.apps, 2);
        assert_eq!(line.goals, 1);
        assert_eq!(line.assists, 1);
        assert_eq!(line.minutes, 160);
        assert_eq!(line.yellow_cards, 1);
        assert_eq!(line.red_cards, 0);
        assert!((line.average_rating() - 7.0).abs() < f64::EPSILON);
    }

    #[test]
    #[ignore = "slow matchday simulation; runs in the nightly workflow"]
    fn league_identity_column_matches_the_club_style_profile() {
        let mut game = crate::Game::new(crate::NewGameConfig::default()).expect("game");
        for _ in 0..20 {
            let report = game.advance_day().expect("advance");
            if report.stop == Some(crate::StopReason::UserMatch) {
                break;
            }
        }
        let rows = league_club_stats(&game, game.user_league_id());
        let user_row = rows
            .iter()
            .find(|row| row.club_id == game.user_club_id)
            .expect("user club row");
        let profile = game.club_style_profile(game.user_club_id);
        assert_eq!(
            user_row.identity_alignment,
            f64::from(profile.alignment_score)
        );
    }

    #[test]
    fn attendance_is_deterministic_and_bounded_by_capacity() {
        let capacity = 20_000;
        let first = match_attendance(capacity, 12, 10, 42);
        let second = match_attendance(capacity, 12, 10, 42);
        assert_eq!(first, second);
        assert!(first > 0 && first <= capacity);
        assert!(match_attendance(capacity, 20, 20, 99) > match_attendance(capacity, 2, 2, 99));
    }
}
