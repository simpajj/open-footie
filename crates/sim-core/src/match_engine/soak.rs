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
    simulate_match, Formation, Marking, MatchConfig, MatchError, Mentality, PassingStyle, Pressing,
    Tactics, TeamSide,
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

/// One archetype's record in the equal-rated tactical round robin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchetypeTally {
    pub label: &'static str,
    pub points: u32,
    pub matches: u32,
}

impl ArchetypeTally {
    pub fn ppg(&self) -> f64 {
        if self.matches == 0 {
            0.0
        } else {
            f64::from(self.points) / f64::from(self.matches)
        }
    }
}

/// Controlled tactics audits used by the CLI and soak tests.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TacticalMatrixReport {
    pub matches: usize,
    pub defensive_direct_wins: usize,
    pub draws: usize,
    pub overload_high_press_wins: usize,
    /// Equal-rated round robin across the compact tactic archetypes.
    pub archetypes: Vec<ArchetypeTally>,
    /// Marginal PPG for Short / Mixed / Direct on equal-rated squads.
    pub passing_ppg: [f64; 3],
    /// Marginal PPG for Low / Normal / High pressing on equal-rated squads.
    pub pressing_ppg: [f64; 3],
    /// Marginal PPG for each formation on equal-rated squads.
    pub formation_ppg: [f64; 4],
    /// Marginal PPG for Zonal / Mixed / Man-Marking on equal-rated squads.
    pub marking_ppg: [f64; 3],
    /// Highest PPG of any single Marking x Pressing x Passing combo.
    pub max_marking_combo_ppg: f64,
    /// Average end-of-match stamina for High Press with Zonal / Mixed /
    /// Man-Marking on an equal, average-stamina squad.
    pub high_press_stamina_end: [f64; 3],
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

    pub fn max_archetype_ppg(&self) -> f64 {
        self.archetypes
            .iter()
            .map(ArchetypeTally::ppg)
            .fold(0.0, f64::max)
    }

    pub fn min_archetype_ppg(&self) -> f64 {
        self.archetypes
            .iter()
            .map(ArchetypeTally::ppg)
            .fold(f64::MAX, f64::min)
    }

    pub fn passing_spread(&self) -> f64 {
        spread(&self.passing_ppg)
    }

    pub fn pressing_spread(&self) -> f64 {
        spread(&self.pressing_ppg)
    }

    pub fn formation_spread(&self) -> f64 {
        spread(&self.formation_ppg)
    }

    pub fn marking_spread(&self) -> f64 {
        spread(&self.marking_ppg)
    }

    /// High Press + Man-Marking must run the tank down faster than Mixed, which
    /// must in turn cost more than Zonal. The gap is required to be visible,
    /// not just a rounding error.
    pub fn stamina_order_holds(&self) -> bool {
        let [zonal, mixed, man] = self.high_press_stamina_end;
        zonal - mixed >= 1.0 && mixed - man >= 1.0
    }

    /// Counterplay works when deep direct sides are competitive with aggressive
    /// high pressing, no archetype runs away with the round robin, and the
    /// individual instruction axes do not carry a flat engine bonus.
    pub fn is_competitive(&self) -> bool {
        let direct = self.defensive_direct_percent();
        let overload = self.overload_high_press_percent();
        direct >= 25.0
            && overload >= 25.0
            && direct >= overload - 3.0
            && direct <= overload + 12.0
            && self.max_archetype_ppg() <= 1.52
            && self.max_marking_combo_ppg <= 1.52
            && self.passing_spread() <= 0.06
            && self.pressing_spread() <= 0.06
            && self.formation_spread() <= 0.06
            && self.marking_spread() <= 0.05
            && self.stamina_order_holds()
    }
}

fn spread(values: &[f64]) -> f64 {
    let max = values.iter().copied().fold(f64::MIN, f64::max);
    let min = values.iter().copied().fold(f64::MAX, f64::min);
    if values.is_empty() {
        0.0
    } else {
        max - min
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
        tactical_matrix: TacticalMatrixReport::default(),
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
        marking: Marking::Mixed,
    };
    let overload = Tactics {
        formation: Formation::FourFourTwo,
        mentality: Mentality::Overload,
        passing: PassingStyle::Mixed,
        pressing: Pressing::High,
        marking: Marking::Mixed,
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
        ..TacticalMatrixReport::default()
    };
    for outcome in outcomes {
        match outcome {
            MatrixResult::Direct => report.defensive_direct_wins += 1,
            MatrixResult::Draw => report.draws += 1,
            MatrixResult::Overload => report.overload_high_press_wins += 1,
        }
    }

    report.archetypes = archetype_round_robin(season_seed)?;
    let (passing_ppg, pressing_ppg, formation_ppg) = factorial_marginals(season_seed)?;
    report.passing_ppg = passing_ppg;
    report.pressing_ppg = pressing_ppg;
    report.formation_ppg = formation_ppg;
    let (marking_ppg, max_marking_combo_ppg) = marking_combo_matrix(season_seed)?;
    report.marking_ppg = marking_ppg;
    report.max_marking_combo_ppg = max_marking_combo_ppg;
    report.high_press_stamina_end = high_press_stamina_check(season_seed)?;
    Ok(report)
}

fn archetype_round_robin(season_seed: u64) -> Result<Vec<ArchetypeTally>, MatchError> {
    // Compact equal-rated archetype deck. It spans the requested styles plus
    // the balanced baseline, so one dominant instruction combination shows up
    // immediately as an outsized PPG.
    let archetypes: [(&'static str, Tactics); 6] = [
        (
            "Direct+High (Attacking)",
            Tactics::new(
                Formation::FourFourTwo,
                Mentality::Attacking,
                PassingStyle::Direct,
                Pressing::High,
            ),
        ),
        (
            "Direct+High (Overload)",
            Tactics::new(
                Formation::FourFourTwo,
                Mentality::Overload,
                PassingStyle::Direct,
                Pressing::High,
            ),
        ),
        (
            "Short+High (Full-Pitch)",
            Tactics::new(
                Formation::FourFourTwo,
                Mentality::Attacking,
                PassingStyle::Short,
                Pressing::High,
            ),
        ),
        (
            "Short+Normal (Control)",
            Tactics::new(
                Formation::FourFourTwo,
                Mentality::Balanced,
                PassingStyle::Short,
                Pressing::Normal,
            ),
        ),
        (
            "Direct+Low (Absorb)",
            Tactics::new(
                Formation::FourFourTwo,
                Mentality::Defensive,
                PassingStyle::Direct,
                Pressing::Low,
            ),
        ),
        (
            "Mixed+Normal (Balanced)",
            Tactics::new(
                Formation::FourFourTwo,
                Mentality::Balanced,
                PassingStyle::Mixed,
                Pressing::Normal,
            ),
        ),
    ];
    const PAIR_MATCHES: usize = 80;
    let mut matches = Vec::new();
    let mut match_index = 0usize;
    for i in 0..archetypes.len() {
        for j in 0..archetypes.len() {
            if i == j {
                continue;
            }
            for _ in 0..PAIR_MATCHES {
                matches.push((i, j, match_index));
                match_index += 1;
            }
        }
    }
    let results: Vec<(usize, usize, u8, u8)> = matches
        .into_par_iter()
        .map(|(i, j, match_index)| {
            let home = MatchTeam::uniform(1, "Home", 14, archetypes[i].1);
            let away = MatchTeam::uniform(2, "Away", 14, archetypes[j].1);
            let report = simulate_match(MatchConfig::new(
                fixture_seed(season_seed ^ 0xA7C0_0000, match_index as FixtureId + 1),
                home,
                away,
            ))?;
            let (home_points, away_points) = match report.winner() {
                Some(TeamSide::Home) => (3u8, 0u8),
                Some(TeamSide::Away) => (0u8, 3u8),
                None => (1u8, 1u8),
            };
            Ok((i, j, home_points, away_points))
        })
        .collect::<Result<Vec<_>, MatchError>>()?;
    let mut points = vec![0u32; archetypes.len()];
    let mut played = vec![0u32; archetypes.len()];
    for (i, j, pi, pj) in results {
        points[i] += u32::from(pi);
        points[j] += u32::from(pj);
        played[i] += 1;
        played[j] += 1;
    }
    Ok(archetypes
        .iter()
        .enumerate()
        .map(|(index, (label, _))| ArchetypeTally {
            label,
            points: points[index],
            matches: played[index],
        })
        .collect())
}

type FactorialMarginals = ([f64; 3], [f64; 3], [f64; 4]);

fn factorial_marginals(season_seed: u64) -> Result<FactorialMarginals, MatchError> {
    // Full 144-combination factorial round robin on equal-rated squads, one
    // home and one away fixture per pairing. This catches flat bonuses on any
    // individual instruction axis rather than only one mental baseline.
    const PASSING: [PassingStyle; 3] = [
        PassingStyle::Short,
        PassingStyle::Mixed,
        PassingStyle::Direct,
    ];
    const PRESSING: [Pressing; 3] = [Pressing::Low, Pressing::Normal, Pressing::High];
    let mut combos = Vec::with_capacity(144);
    for formation in Formation::ALL {
        for mentality in Mentality::ALL {
            for passing in PASSING {
                for pressing in PRESSING {
                    combos.push(Tactics::new(formation, mentality, passing, pressing));
                }
            }
        }
    }
    const REPETITIONS: usize = 10;
    let mut fixtures = Vec::with_capacity(combos.len() * (combos.len() - 1) * REPETITIONS);
    let mut match_index = 0usize;
    for _ in 0..REPETITIONS {
        for i in 0..combos.len() {
            for j in (i + 1)..combos.len() {
                for k in 0..2usize {
                    fixtures.push((i, j, k, match_index));
                    match_index += 1;
                }
            }
        }
    }
    let results: Vec<(usize, usize, u8, u8)> = fixtures
        .into_par_iter()
        .map(|(i, j, k, match_index)| {
            let i_at_home = k == 0;
            let (home_tactics, away_tactics, home_index, away_index) = if i_at_home {
                (combos[i], combos[j], i, j)
            } else {
                (combos[j], combos[i], j, i)
            };
            let report = simulate_match(MatchConfig::new(
                fixture_seed(season_seed ^ 0xFAC7_0000, match_index as FixtureId + 1),
                MatchTeam::uniform(1, "Home", 14, home_tactics),
                MatchTeam::uniform(2, "Away", 14, away_tactics),
            ))?;
            let (home_points, away_points) = match report.winner() {
                Some(TeamSide::Home) => (3u8, 0u8),
                Some(TeamSide::Away) => (0u8, 3u8),
                None => (1u8, 1u8),
            };
            Ok((home_index, away_index, home_points, away_points))
        })
        .collect::<Result<Vec<_>, MatchError>>()?;
    let mut points = vec![0u32; combos.len()];
    let mut played = vec![0u32; combos.len()];
    for (home, away, home_points, away_points) in results {
        points[home] += u32::from(home_points);
        points[away] += u32::from(away_points);
        played[home] += 1;
        played[away] += 1;
    }
    let mut passing_points = [0u32; 3];
    let mut passing_matches = [0u32; 3];
    let mut pressing_points = [0u32; 3];
    let mut pressing_matches = [0u32; 3];
    let mut formation_points = [0u32; 4];
    let mut formation_matches = [0u32; 4];
    for (index, tactics) in combos.iter().enumerate() {
        let passing_index = PASSING
            .iter()
            .position(|candidate| *candidate == tactics.passing)
            .unwrap_or(0);
        let pressing_index = PRESSING
            .iter()
            .position(|candidate| *candidate == tactics.pressing)
            .unwrap_or(0);
        let formation_index = Formation::ALL
            .iter()
            .position(|candidate| *candidate == tactics.formation)
            .unwrap_or(0);
        passing_points[passing_index] += points[index];
        passing_matches[passing_index] += played[index];
        pressing_points[pressing_index] += points[index];
        pressing_matches[pressing_index] += played[index];
        formation_points[formation_index] += points[index];
        formation_matches[formation_index] += played[index];
    }
    let average = |points: &[u32], matches: &[u32]| -> Vec<f64> {
        points
            .iter()
            .zip(matches.iter())
            .map(|(points, matches)| {
                if *matches == 0 {
                    0.0
                } else {
                    f64::from(*points) / f64::from(*matches)
                }
            })
            .collect()
    };
    let passing = average(&passing_points, &passing_matches);
    let pressing = average(&pressing_points, &pressing_matches);
    let formation = average(&formation_points, &formation_matches);
    Ok((
        [passing[0], passing[1], passing[2]],
        [pressing[0], pressing[1], pressing[2]],
        [formation[0], formation[1], formation[2], formation[3]],
    ))
}

/// Full equal-rated round robin across every Marking x Pressing x Passing
/// combination. Returns marginal PPG per marking style plus the highest PPG of
/// any single combo, so a dominant pairing cannot hide behind a flat marginal.
fn marking_combo_matrix(season_seed: u64) -> Result<([f64; 3], f64), MatchError> {
    const PASSING: [PassingStyle; 3] = [
        PassingStyle::Short,
        PassingStyle::Mixed,
        PassingStyle::Direct,
    ];
    const PRESSING: [Pressing; 3] = [Pressing::Low, Pressing::Normal, Pressing::High];
    const MARKING: [Marking; 3] = [Marking::Zonal, Marking::Mixed, Marking::ManMarking];
    let mut combos = Vec::with_capacity(27);
    for marking in MARKING {
        for pressing in PRESSING {
            for passing in PASSING {
                combos.push((
                    marking,
                    Tactics::with_marking(
                        Formation::FourFourTwo,
                        Mentality::Balanced,
                        passing,
                        pressing,
                        marking,
                    ),
                ));
            }
        }
    }
    const REPETITIONS: usize = 10;
    let mut fixtures = Vec::with_capacity(combos.len() * (combos.len() - 1) * REPETITIONS);
    let mut match_index = 0usize;
    for _ in 0..REPETITIONS {
        for i in 0..combos.len() {
            for j in (i + 1)..combos.len() {
                for k in 0..2usize {
                    fixtures.push((i, j, k, match_index));
                    match_index += 1;
                }
            }
        }
    }
    let results: Vec<(usize, usize, u8, u8)> = fixtures
        .into_par_iter()
        .map(|(i, j, k, match_index)| {
            let i_at_home = k == 0;
            let (home_index, away_index, home_tactics, away_tactics) = if i_at_home {
                (i, j, combos[i].1, combos[j].1)
            } else {
                (j, i, combos[j].1, combos[i].1)
            };
            let report = simulate_match(MatchConfig::new(
                fixture_seed(season_seed ^ 0xACCE_0000, match_index as FixtureId + 1),
                MatchTeam::uniform(1, "Home", 14, home_tactics),
                MatchTeam::uniform(2, "Away", 14, away_tactics),
            ))?;
            let (home_points, away_points) = match report.winner() {
                Some(TeamSide::Home) => (3u8, 0u8),
                Some(TeamSide::Away) => (0u8, 3u8),
                None => (1u8, 1u8),
            };
            Ok((home_index, away_index, home_points, away_points))
        })
        .collect::<Result<Vec<_>, MatchError>>()?;
    let mut points = vec![0u32; combos.len()];
    let mut played = vec![0u32; combos.len()];
    for (home, away, home_points, away_points) in results {
        points[home] += u32::from(home_points);
        points[away] += u32::from(away_points);
        played[home] += 1;
        played[away] += 1;
    }
    let mut marking_points = [0u32; 3];
    let mut marking_matches = [0u32; 3];
    let mut max_combo_ppg = 0.0f64;
    for (index, (marking, _)) in combos.iter().enumerate() {
        let marking_index = MARKING
            .iter()
            .position(|candidate| candidate == marking)
            .unwrap_or(0);
        marking_points[marking_index] += points[index];
        marking_matches[marking_index] += played[index];
        if played[index] > 0 {
            max_combo_ppg = max_combo_ppg.max(f64::from(points[index]) / f64::from(played[index]));
        }
    }
    let marking = std::array::from_fn(|index| {
        if marking_matches[index] == 0 {
            0.0
        } else {
            f64::from(marking_points[index]) / f64::from(marking_matches[index])
        }
    });
    Ok((marking, max_combo_ppg))
}

fn high_press_stamina_check(season_seed: u64) -> Result<[f64; 3], MatchError> {
    const SAMPLES: usize = 16;
    let opponent_tactics = Tactics::with_formation(Formation::FourFourTwo);
    let mut result = [0.0f64; 3];
    for (marking_index, marking) in [Marking::Zonal, Marking::Mixed, Marking::ManMarking]
        .into_iter()
        .enumerate()
    {
        let home_tactics = Tactics::with_marking(
            Formation::FourFourTwo,
            Mentality::Balanced,
            PassingStyle::Mixed,
            Pressing::High,
            marking,
        );
        let mut stamina_total = 0.0f64;
        for sample in 0..SAMPLES {
            let report = simulate_match(MatchConfig::new(
                fixture_seed(
                    season_seed ^ 0x57A0_0000,
                    (marking_index * SAMPLES + sample) as FixtureId + 1,
                ),
                MatchTeam::uniform(1, "High Press", 10, home_tactics),
                MatchTeam::uniform(2, "Balanced", 10, opponent_tactics),
            ))?;
            stamina_total += f64::from(report.stats.home.average_stamina_end);
        }
        result[marking_index] = stamina_total / SAMPLES as f64;
    }
    Ok(result)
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
    #[ignore = "slow season soak; runs in the nightly workflow"]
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
            (18..=29).contains(&report.top_scorer().expect("top scorer").goals),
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
        let matrix = &report.tactical_matrix;
        assert!(
            matrix.archetypes.len() >= 5,
            "expected a compact archetype round robin, found {} archetypes",
            matrix.archetypes.len()
        );
        assert!(
            matrix.max_archetype_ppg() <= 1.52,
            "one archetype dominates the equal-rated round robin: {:.3} PPG ({})",
            matrix.max_archetype_ppg(),
            matrix
                .archetypes
                .iter()
                .max_by(|a, b| a
                    .ppg()
                    .partial_cmp(&b.ppg())
                    .unwrap_or(std::cmp::Ordering::Equal))
                .map_or("none", |tally| tally.label)
        );
        assert!(
            matrix.defensive_direct_percent() >= 25.0
                && matrix.overload_high_press_percent() >= 25.0
                && matrix.defensive_direct_percent() >= matrix.overload_high_press_percent() - 3.0,
            "Defensive+Direct vs Overload+High Press is one-sided: {:.1}% / {:.1}%",
            matrix.defensive_direct_percent(),
            matrix.overload_high_press_percent()
        );
        assert!(
            matrix.passing_spread() <= 0.06,
            "passing marginal spread is too wide: {:.3} PPG {:?}",
            matrix.passing_spread(),
            matrix.passing_ppg
        );
        assert!(
            matrix.pressing_spread() <= 0.06,
            "pressing marginal spread is too wide: {:.3} PPG {:?}",
            matrix.pressing_spread(),
            matrix.pressing_ppg
        );
        assert!(
            matrix.formation_spread() <= 0.06,
            "formation marginal spread is too wide: {:.3} PPG {:?}",
            matrix.formation_spread(),
            matrix.formation_ppg
        );
        assert!(
            matrix.marking_spread() <= 0.05,
            "marking marginal spread is too wide: {:.3} PPG {:?}",
            matrix.marking_spread(),
            matrix.marking_ppg
        );
        assert!(
            matrix.max_marking_combo_ppg <= 1.52,
            "one marking/pressing/passing combo dominates: {:.3} PPG",
            matrix.max_marking_combo_ppg
        );
        assert!(
            matrix.stamina_order_holds(),
            "high-press stamina should fall Zonal > Mixed > Man-Marking, got {:?}",
            matrix.high_press_stamina_end
        );
        assert!(
            matrix.is_competitive(),
            "tactical matrix failed balancing gates: head-to-head {:.1}% / {:.1}%, max archetype {:.3}, spreads p {:.3} / pr {:.3} / f {:.3}",
            matrix.defensive_direct_percent(),
            matrix.overload_high_press_percent(),
            matrix.max_archetype_ppg(),
            matrix.passing_spread(),
            matrix.pressing_spread(),
            matrix.formation_spread()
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
