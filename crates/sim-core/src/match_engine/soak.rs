//! Parallel season soak.
//!
//! One call simulates every fixture in one league. Matches are independent until
//! results are folded back into the table, so `rayon` can fan them out across all
//! cores and the aggregate stays bit-for-bit deterministic per fixture seed.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::attributes::{Position, PositionGroup};
use crate::{ClubId, FixtureId, LeagueId, PlayerId, World};

use super::event::MatchEvent;
use super::team::MatchTeam;
use super::{
    simulate_match, Formation, MatchConfig, MatchError, Mentality, PassingStyle, Pressing, Tactics,
    TeamSide,
};

/// One player's goal tally across the soaked season.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScorerTally {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_name: String,
    pub goals: u32,
}

/// Goal split by broad positional group.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PositionalGoalShare {
    pub forwards: u32,
    pub midfielders: u32,
    pub defenders: u32,
    pub unknown: u32,
}

impl PositionalGoalShare {
    pub fn total(&self) -> u32 {
        self.forwards + self.midfielders + self.defenders + self.unknown
    }

    pub fn forward_percent(&self) -> f64 {
        percentage_u32(self.forwards, self.total())
    }

    pub fn midfield_percent(&self) -> f64 {
        percentage_u32(self.midfielders, self.total())
    }

    pub fn defender_percent(&self) -> f64 {
        percentage_u32(self.defenders, self.total())
    }
}

/// Shot-taker split by detailed role.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShotRoleShare {
    pub strikers: u32,
    pub wide_creators: u32,
    pub central_mids: u32,
    pub defenders: u32,
}

impl ShotRoleShare {
    pub fn total(&self) -> u32 {
        self.strikers + self.wide_creators + self.central_mids + self.defenders
    }

    pub fn striker_percent(&self) -> f64 {
        percentage_u32(self.strikers, self.total())
    }

    pub fn wide_creator_percent(&self) -> f64 {
        percentage_u32(self.wide_creators, self.total())
    }

    pub fn central_mid_percent(&self) -> f64 {
        percentage_u32(self.central_mids, self.total())
    }

    pub fn defender_percent(&self) -> f64 {
        percentage_u32(self.defenders, self.total())
    }
}

/// Controlled tactics duel used by the CLI to show that counterplay works.
#[derive(Debug, Clone, PartialEq)]
pub struct TacticalMatrixReport {
    pub matches: usize,
    pub defensive_direct_wins: usize,
    pub draws: usize,
    pub overload_high_press_wins: usize,
}

impl TacticalMatrixReport {
    pub fn defensive_direct_percent(&self) -> f64 {
        percentage(self.defensive_direct_wins, self.matches)
    }

    pub fn draw_percent(&self) -> f64 {
        percentage(self.draws, self.matches)
    }

    pub fn overload_high_press_percent(&self) -> f64 {
        percentage(self.overload_high_press_wins, self.matches)
    }

    /// Both styles should be live options. A 10-point win-share gap is the
    /// line between "has counterplay" and "one style is simply better".
    pub fn is_competitive(&self) -> bool {
        let direct = self.defensive_direct_percent();
        let overload = self.overload_high_press_percent();
        (direct - overload).abs() <= 10.0 && direct >= 25.0 && overload >= 25.0
    }
}

/// Aggregate result of simulating a whole league in parallel.
#[derive(Debug, Clone, PartialEq)]
pub struct SeasonSoakReport {
    pub league_id: LeagueId,
    pub league_name: String,
    pub matchdays: usize,
    pub matches: usize,
    pub goals: u32,
    pub home_wins: usize,
    pub draws: usize,
    pub away_wins: usize,
    pub yellow_cards: u32,
    pub red_cards: u32,
    /// Matches with six goals or more: the 4-2s, 3-3s, and 4-3s.
    pub high_scoring_matches: usize,
    /// First-place points and last-place points from the simulated table.
    pub top_points: u16,
    pub bottom_points: u16,
    pub positional_goals: PositionalGoalShare,
    pub shot_roles: ShotRoleShare,
    pub tactical_matrix: TacticalMatrixReport,
    pub top_scorers: Vec<ScorerTally>,
    pub elapsed: Duration,
}

impl SeasonSoakReport {
    pub fn average_goals_per_match(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            f64::from(self.goals) / self.matches as f64
        }
    }

    pub fn home_win_percent(&self) -> f64 {
        percentage(self.home_wins, self.matches)
    }

    pub fn draw_percent(&self) -> f64 {
        percentage(self.draws, self.matches)
    }

    pub fn away_win_percent(&self) -> f64 {
        percentage(self.away_wins, self.matches)
    }

    pub fn red_cards_per_match(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            f64::from(self.red_cards) / self.matches as f64
        }
    }

    pub fn top_scorer(&self) -> Option<&ScorerTally> {
        self.top_scorers.first()
    }

    pub fn table_spread(&self) -> u16 {
        self.top_points.saturating_sub(self.bottom_points)
    }
}

fn percentage(count: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        100.0 * count as f64 / total as f64
    }
}

fn percentage_u32(count: u32, total: u32) -> f64 {
    if total == 0 {
        0.0
    } else {
        100.0 * f64::from(count) / f64::from(total)
    }
}

/// Simulate every fixture in `league_id`, in parallel, and aggregate the results.
pub fn season_soak(
    world: &World,
    league_id: LeagueId,
    seed: u64,
) -> Result<SeasonSoakReport, MatchError> {
    let league = world
        .league(league_id)
        .ok_or(MatchError::UnknownLeague { league_id })?;

    let fixtures: Vec<_> = world
        .fixtures
        .iter()
        .filter(|fixture| fixture.league_id == league_id)
        .cloned()
        .collect();
    if fixtures.is_empty() {
        return Err(MatchError::NoFixtures { league_id });
    }

    // Build each club's team sheet once. A match only mutates its private clone.
    let clubs: Vec<ClubId> = world
        .clubs_in_league(league_id)
        .map(|club| club.id)
        .collect();
    let mut teams: HashMap<ClubId, MatchTeam> = HashMap::with_capacity(clubs.len());
    let mut points: HashMap<ClubId, u16> = clubs.iter().map(|club_id| (*club_id, 0)).collect();
    for club_id in &clubs {
        // Rotate formations so a single soak exercises every shape. Mentality,
        // passing, and pressing stay balanced so the calibration stays stable.
        let formation = Formation::ALL[(*club_id as usize) % Formation::ALL.len()];
        let tactics = Tactics::with_formation(formation);
        let team = MatchTeam::from_world(world, *club_id, tactics)?;
        teams.insert(*club_id, team);
    }

    let started = Instant::now();
    let reports: Vec<_> = fixtures
        .par_iter()
        .map(|fixture| {
            let home = teams
                .get(&fixture.home_club_id)
                .ok_or(MatchError::UnknownClub {
                    club_id: fixture.home_club_id,
                })?
                .clone();
            let away = teams
                .get(&fixture.away_club_id)
                .ok_or(MatchError::UnknownClub {
                    club_id: fixture.away_club_id,
                })?
                .clone();
            simulate_match(MatchConfig::new(fixture_seed(seed, fixture.id), home, away))
        })
        .collect::<Result<Vec<_>, MatchError>>()?;
    let elapsed = started.elapsed();

    let mut report = SeasonSoakReport {
        league_id,
        league_name: league.name.clone(),
        matchdays: fixtures
            .iter()
            .map(|fixture| fixture.matchday)
            .max()
            .map_or(0, usize::from),
        matches: reports.len(),
        goals: 0,
        home_wins: 0,
        draws: 0,
        away_wins: 0,
        yellow_cards: 0,
        red_cards: 0,
        high_scoring_matches: 0,
        top_points: 0,
        bottom_points: 0,
        positional_goals: PositionalGoalShare::default(),
        shot_roles: ShotRoleShare::default(),
        tactical_matrix: TacticalMatrixReport {
            matches: 0,
            defensive_direct_wins: 0,
            draws: 0,
            overload_high_press_wins: 0,
        },
        top_scorers: Vec::new(),
        elapsed,
    };

    let positions: HashMap<PlayerId, Position> = world
        .players
        .iter()
        .map(|player| (player.id, player.position))
        .collect();
    let mut scorer_counts: HashMap<PlayerId, u32> = HashMap::new();
    for match_report in &reports {
        report.goals += u32::from(match_report.total_goals());
        match match_report.winner() {
            Some(super::TeamSide::Home) => report.home_wins += 1,
            Some(super::TeamSide::Away) => report.away_wins += 1,
            None => report.draws += 1,
        }
        report.yellow_cards +=
            u32::from(match_report.stats.home.yellow_cards + match_report.stats.away.yellow_cards);
        report.red_cards +=
            u32::from(match_report.stats.home.red_cards + match_report.stats.away.red_cards);
        if match_report.total_goals() >= 6 {
            report.high_scoring_matches += 1;
        }

        let home_points = match match_report.winner() {
            Some(TeamSide::Home) => 3,
            Some(TeamSide::Away) => 0,
            None => 1,
        };
        let away_points = match match_report.winner() {
            Some(TeamSide::Home) => 0,
            Some(TeamSide::Away) => 3,
            None => 1,
        };
        *points.entry(match_report.home_club_id).or_insert(0) += home_points;
        *points.entry(match_report.away_club_id).or_insert(0) += away_points;

        for event in &match_report.events {
            if let MatchEvent::Goal { scorer, .. } = event {
                *scorer_counts.entry(*scorer).or_insert(0) += 1;
                match positions.get(scorer).map(|position| position.group()) {
                    Some(PositionGroup::Attack) => report.positional_goals.forwards += 1,
                    Some(PositionGroup::Midfield) => report.positional_goals.midfielders += 1,
                    Some(PositionGroup::Defence) => report.positional_goals.defenders += 1,
                    Some(PositionGroup::Goalkeeper) | None => {
                        report.positional_goals.unknown += 1;
                    }
                }
            }

            let shooter = match event {
                MatchEvent::ShotOnTarget { shooter, .. }
                | MatchEvent::ShotOffTarget { shooter, .. }
                | MatchEvent::Woodwork { shooter, .. } => Some(*shooter),
                _ => None,
            };
            let Some(shooter) = shooter else {
                continue;
            };
            match positions
                .get(&shooter)
                .and_then(|position| role_for_position(*position))
            {
                Some(ShotRoleBucket::Striker) => report.shot_roles.strikers += 1,
                Some(ShotRoleBucket::WideCreator) => report.shot_roles.wide_creators += 1,
                Some(ShotRoleBucket::CentralMid) => report.shot_roles.central_mids += 1,
                Some(ShotRoleBucket::Defender) => report.shot_roles.defenders += 1,
                None => {}
            }
        }
    }

    report.top_points = points.values().copied().max().unwrap_or(0);
    report.bottom_points = points.values().copied().min().unwrap_or(0);
    report.tactical_matrix = tactical_matrix_check(seed)?;

    let names: HashMap<PlayerId, (&str, &str)> = world
        .players
        .iter()
        .map(|player| {
            let club_name = player
                .club_id
                .and_then(|club_id| world.club(club_id))
                .map_or("Free agent", |club| club.name.as_str());
            (player.id, (player.name.as_str(), club_name))
        })
        .collect();

    let mut scorers: Vec<ScorerTally> = scorer_counts
        .into_iter()
        .map(|(player_id, goals)| {
            let (player_name, club_name) = names
                .get(&player_id)
                .map(|(name, club)| (*name, *club))
                .unwrap_or(("Unknown player", "Unknown club"));
            ScorerTally {
                player_id,
                player_name: player_name.to_string(),
                club_name: club_name.to_string(),
                goals,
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
    scorers.truncate(10);
    report.top_scorers = scorers;

    Ok(report)
}

#[derive(Debug, Clone, Copy)]
enum ShotRoleBucket {
    Striker,
    WideCreator,
    CentralMid,
    Defender,
}

fn role_for_position(position: Position) -> Option<ShotRoleBucket> {
    match position {
        Position::Striker => Some(ShotRoleBucket::Striker),
        Position::LeftWing | Position::RightWing | Position::AttackingMidfielder => {
            Some(ShotRoleBucket::WideCreator)
        }
        Position::CentreMidfielder | Position::DefensiveMidfielder => {
            Some(ShotRoleBucket::CentralMid)
        }
        Position::CentreBack | Position::LeftBack | Position::RightBack => {
            Some(ShotRoleBucket::Defender)
        }
        Position::Goalkeeper => None,
    }
}

fn tactical_matrix_check(season_seed: u64) -> Result<TacticalMatrixReport, MatchError> {
    const MATCHES: usize = 600;
    let direct = Tactics {
        formation: Formation::FourFourTwo,
        mentality: Mentality::Defensive,
        passing: PassingStyle::Direct,
        pressing: Pressing::Normal,
    };
    let overload = Tactics {
        formation: Formation::FourFourTwo,
        mentality: Mentality::Overload,
        passing: PassingStyle::Mixed,
        pressing: Pressing::High,
    };

    let outcomes: Vec<MatrixResult> = (0..MATCHES)
        .into_par_iter()
        .map(|index| {
            let direct_at_home = index.is_multiple_of(2);
            let direct_team = MatchTeam::uniform(1, "Defensive Direct", 14, direct);
            let overload_team = MatchTeam::uniform(2, "Overload High Press", 14, overload);
            let (home, away) = if direct_at_home {
                (direct_team, overload_team)
            } else {
                (overload_team, direct_team)
            };
            let match_report = simulate_match(MatchConfig::new(
                fixture_seed(season_seed ^ 0xC0FF_EE00, index as FixtureId + 1),
                home,
                away,
            ))?;

            Ok(match match_report.winner() {
                Some(TeamSide::Home) if direct_at_home => MatrixResult::Direct,
                Some(TeamSide::Away) if !direct_at_home => MatrixResult::Direct,
                Some(_) => MatrixResult::Overload,
                None => MatrixResult::Draw,
            })
        })
        .collect::<Result<Vec<_>, MatchError>>()?;

    let mut report = TacticalMatrixReport {
        matches: MATCHES,
        defensive_direct_wins: 0,
        draws: 0,
        overload_high_press_wins: 0,
    };
    for outcome in outcomes {
        match outcome {
            MatrixResult::Direct => report.defensive_direct_wins += 1,
            MatrixResult::Draw => report.draws += 1,
            MatrixResult::Overload => report.overload_high_press_wins += 1,
        }
    }
    Ok(report)
}

#[derive(Debug, Clone, Copy)]
enum MatrixResult {
    Direct,
    Draw,
    Overload,
}

fn fixture_seed(season_seed: u64, fixture_id: FixtureId) -> u64 {
    let mut value = season_seed ^ u64::from(fixture_id).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    value ^ (value >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate_world, WorldGenConfig};

    #[test]
    fn a_league_soaks_to_a_full_380_match_season() {
        let world = generate_world(&WorldGenConfig {
            seed: 42,
            ..WorldGenConfig::default()
        });
        let report = season_soak(&world, 1, 42).expect("season soak");

        assert_eq!(report.matchdays, 38);
        assert_eq!(report.matches, 380);
        assert_eq!(report.home_wins + report.draws + report.away_wins, 380);
        assert!(!report.top_scorers.is_empty());
        assert!(report.top_scorer().expect("top scorer").goals > 0);

        // Calibration guard rails. These are deterministic for seed 42, so a
        // tuning change that makes football boring or one-dimensional fails
        // loudly here.
        assert!(
            (2.6..=2.9).contains(&report.average_goals_per_match()),
            "goals per game drifted to {:.2}",
            report.average_goals_per_match()
        );
        // Fixture order is now seeded per world/season. The engine's home edge
        // is unchanged, but the exact deterministic sample shifts with the
        // schedule, so these bounds leave room for a fair fixture list.
        assert!(
            (42.0..=49.0).contains(&report.home_win_percent()),
            "home win share drifted to {:.1}%",
            report.home_win_percent()
        );
        assert!(
            (23.0..=28.0).contains(&report.draw_percent()),
            "draw share drifted to {:.1}%",
            report.draw_percent()
        );
        assert!(
            (26.0..=32.0).contains(&report.away_win_percent()),
            "away win share drifted to {:.1}%",
            report.away_win_percent()
        );
        assert!(
            (18..=28).contains(&report.top_scorer().expect("top scorer").goals),
            "top scorer drifted to {} goals",
            report.top_scorer().expect("top scorer").goals
        );
        assert!(
            report.table_spread() > 20,
            "league table collapsed to a {}-point spread",
            report.table_spread()
        );
        assert!(
            (40.0..=50.0).contains(&report.shot_roles.striker_percent()),
            "striker shot share drifted to {:.1}%",
            report.shot_roles.striker_percent()
        );
        assert!(
            (25.0..=31.0).contains(&report.shot_roles.wide_creator_percent()),
            "wide/AM shot share drifted to {:.1}%",
            report.shot_roles.wide_creator_percent()
        );
        assert!(
            (15.0..=21.0).contains(&report.shot_roles.central_mid_percent()),
            "central-mid shot share drifted to {:.1}%",
            report.shot_roles.central_mid_percent()
        );
        assert!(
            (5.0..=11.0).contains(&report.shot_roles.defender_percent()),
            "defender shot share drifted to {:.1}%",
            report.shot_roles.defender_percent()
        );
        assert!(
            (55.0..=70.0).contains(&report.positional_goals.forward_percent()),
            "forward goal share drifted to {:.1}%",
            report.positional_goals.forward_percent()
        );
        assert!(
            (25.0..=35.0).contains(&report.positional_goals.midfield_percent()),
            "midfield goal share drifted to {:.1}%",
            report.positional_goals.midfield_percent()
        );
        assert!(
            (4.0..=12.0).contains(&report.positional_goals.defender_percent()),
            "defender goal share drifted to {:.1}%",
            report.positional_goals.defender_percent()
        );
        assert!(
            report.tactical_matrix.is_competitive(),
            "Defensive+Direct vs Overload+High Press is one-sided: {:.1}% / {:.1}%",
            report.tactical_matrix.defensive_direct_percent(),
            report.tactical_matrix.overload_high_press_percent()
        );
        assert!(
            report.red_cards_per_match() < 0.2,
            "too many red cards: {:.3} per game",
            report.red_cards_per_match()
        );
        assert!(
            report.high_scoring_matches >= 3,
            "expected some 4-2 / 4-3 thrillers, found {}",
            report.high_scoring_matches
        );
    }
}
