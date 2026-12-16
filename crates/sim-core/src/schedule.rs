//! Round-robin fixture generation and verification.
//!
//! The Berger circle method produces a complete single round robin in `n - 1`
//! matchdays for an even number of teams. A second leg mirrors the fixtures with
//! home and away swapped, giving each team exactly one home and one away game
//! against every opponent.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::rng::SplitMix64;
use crate::{ClubId, Fixture, LeagueId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduledMatch {
    pub home: ClubId,
    pub away: ClubId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduledRound {
    pub matchday: u16,
    pub matches: Vec<ScheduledMatch>,
}

/// Derive a stable fixture-order seed for one league and season.
///
/// Keeping the shuffle seed separate from the live career RNG means fixture
/// generation is reproducible from a save without consuming randomness that
/// later events (injuries, transfers, youth intake) depend on.
pub fn schedule_seed(world_seed: u64, season_start_year: u16, league_id: LeagueId) -> u64 {
    world_seed
        ^ u64::from(season_start_year).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ u64::from(league_id).wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ 0xA5A5_5A5A_C3C3_3C3C
}

fn shuffle_teams(teams: &mut [ClubId], seed: u64) {
    let mut rng = SplitMix64::new(seed);
    for index in (1..teams.len()).rev() {
        let swap = rng.range_usize(0, index);
        teams.swap(index, swap);
    }
}

/// Build a seeded Berger schedule with a deterministic team-order shuffle.
///
/// The shuffle changes which clubs occupy the rotating ring positions each
/// season, so every season does not repeat the same opening fixture order. The
/// resulting schedule still has exactly one home and one away meeting for each
/// pair.
pub fn berger_schedule_seeded(
    teams: &[ClubId],
    seed: u64,
) -> Result<Vec<ScheduledRound>, ScheduleError> {
    let mut shuffled = teams.to_vec();
    shuffle_teams(&mut shuffled, seed);
    berger_schedule(&shuffled)
}

/// Build a complete double round robin using Berger tables.
///
/// The returned rounds are ordered by matchday and include both legs. Matchday
/// numbering starts at 1, so a 20-team league returns matchdays 1–38.
///
/// `ring[0]` is the fixed pivot. On even first-leg rounds the first-listed team
/// hosts every pairing; on odd rounds the second-listed team hosts. That
/// alternates the pivot home/away every round and gives every club clean
/// home/away alternation without long streaks. The second leg repeats the same
/// pairings in the same order with venues reversed. Four-team double round
/// robins use an explicit minimal-repeat venue pattern because perfect home/away
/// alternation for all four clubs is impossible in a complete double round robin.
pub fn berger_schedule(teams: &[ClubId]) -> Result<Vec<ScheduledRound>, ScheduleError> {
    if teams.len() < 2 {
        return Err(ScheduleError::TooFewTeams { teams: teams.len() });
    }
    if !teams.len().is_multiple_of(2) {
        return Err(ScheduleError::OddTeamCount { teams: teams.len() });
    }

    let team_count = teams.len();
    if team_count == 4 {
        // A four-team double round robin cannot alternate home and away for all
        // four clubs (that would split the teams into two fixed venue sets that
        // never meet). This pattern is optimal: two clubs alternate every round
        // and the other two have a single back-to-back venue spell.
        let [a, b, c, d] = [teams[0], teams[1], teams[2], teams[3]];
        let pattern = [
            [(d, a), (c, b)],
            [(a, c), (b, d)],
            [(c, a), (d, b)],
            [(a, d), (b, c)],
            [(b, a), (d, c)],
            [(a, b), (c, d)],
        ];
        return Ok(pattern
            .into_iter()
            .enumerate()
            .map(|(index, pairs)| ScheduledRound {
                matchday: (index + 1) as u16,
                matches: pairs
                    .into_iter()
                    .map(|(home, away)| ScheduledMatch { home, away })
                    .collect(),
            })
            .collect());
    }
    let rounds_per_leg = team_count - 1;
    let mut ring = teams.to_vec();
    let mut schedule = Vec::with_capacity(rounds_per_leg * 2);

    // Leg one: fix ring[0] and rotate the rest, pairing the two halves.
    for round in 0..rounds_per_leg {
        let mut matches = Vec::with_capacity(team_count / 2);
        for pairing in 0..team_count / 2 {
            let first = ring[pairing];
            let second = ring[team_count - 1 - pairing];
            let first_at_home = round.is_multiple_of(2);
            let (home, away) = if first_at_home {
                (first, second)
            } else {
                (second, first)
            };
            matches.push(ScheduledMatch { home, away });
        }

        schedule.push(ScheduledRound {
            matchday: (round + 1) as u16,
            matches,
        });

        let last = ring.pop().expect("ring is never empty");
        ring.insert(1, last);
    }

    // Leg two: reverse the venues.
    for first_leg in 0..rounds_per_leg {
        let matches = mirror_matches(&schedule[first_leg]);
        schedule.push(ScheduledRound {
            matchday: (rounds_per_leg + first_leg + 1) as u16,
            matches,
        });
    }

    Ok(schedule)
}

fn mirror_matches(round: &ScheduledRound) -> Vec<ScheduledMatch> {
    round
        .matches
        .iter()
        .map(|fixture| ScheduledMatch {
            home: fixture.away,
            away: fixture.home,
        })
        .collect()
}

/// Verify that the fixtures for one league form a complete double round robin.
///
/// Checks performed:
/// - every team plays every other team exactly twice;
/// - each pair meets once at each venue;
/// - every team appears exactly once per matchday;
/// - matchdays are contiguous and contain `teams / 2` matches.
pub fn verify_league_schedule(
    fixtures: &[Fixture],
    league_id: LeagueId,
) -> Result<(), ScheduleError> {
    let league_fixtures: Vec<&Fixture> = fixtures
        .iter()
        .filter(|fixture| fixture.league_id == league_id)
        .collect();
    if league_fixtures.is_empty() {
        return Err(ScheduleError::Empty);
    }

    let mut teams = BTreeSet::new();
    let mut matchdays: BTreeMap<u16, Vec<(ClubId, ClubId)>> = BTreeMap::new();
    let mut venues = HashSet::new();
    let mut pair_meetings: HashMap<(ClubId, ClubId), (usize, usize)> = HashMap::new();

    for fixture in &league_fixtures {
        if fixture.home_club_id == fixture.away_club_id {
            return Err(ScheduleError::SelfFixture {
                club_id: fixture.home_club_id,
            });
        }

        teams.insert(fixture.home_club_id);
        teams.insert(fixture.away_club_id);
        matchdays
            .entry(fixture.matchday)
            .or_default()
            .push((fixture.home_club_id, fixture.away_club_id));

        if !venues.insert((fixture.home_club_id, fixture.away_club_id)) {
            return Err(ScheduleError::DuplicateHomeFixture {
                home: fixture.home_club_id,
                away: fixture.away_club_id,
            });
        }

        let pair = ordered_pair(fixture.home_club_id, fixture.away_club_id);
        let meetings = pair_meetings.entry(pair).or_insert((0, 0));
        if fixture.home_club_id == pair.0 {
            meetings.0 += 1;
        } else {
            meetings.1 += 1;
        }
    }

    let team_count = teams.len();
    if !team_count.is_multiple_of(2) {
        return Err(ScheduleError::OddTeamCount { teams: team_count });
    }
    let expected_matchdays = 2 * (team_count - 1);
    if matchdays.len() != expected_matchdays {
        return Err(ScheduleError::MatchdayCount {
            found: matchdays.len(),
            expected: expected_matchdays,
        });
    }

    let expected_matches = team_count / 2;
    for (index, (matchday, matches)) in matchdays.iter().enumerate() {
        let expected_number = (index + 1) as u16;
        if *matchday != expected_number {
            return Err(ScheduleError::MatchdayNumber {
                found: *matchday,
                expected: expected_number,
            });
        }
        if matches.len() != expected_matches {
            return Err(ScheduleError::MatchdaySize {
                matchday: *matchday,
                found: matches.len(),
                expected: expected_matches,
            });
        }

        let mut playing = HashSet::new();
        for (home, away) in matches {
            for club_id in [*home, *away] {
                if !playing.insert(club_id) {
                    return Err(ScheduleError::DuplicateTeamOnMatchday {
                        matchday: *matchday,
                        club_id,
                    });
                }
            }
        }
    }

    let teams: Vec<ClubId> = teams.into_iter().collect();
    for (index, first) in teams.iter().enumerate() {
        for second in teams.iter().skip(index + 1) {
            let (home, away) = pair_meetings
                .get(&ordered_pair(*first, *second))
                .copied()
                .unwrap_or((0, 0));
            if home != 1 || away != 1 {
                return Err(ScheduleError::IncompletePairing {
                    first: *first,
                    second: *second,
                    home,
                    away,
                });
            }
        }
    }

    Ok(())
}

fn ordered_pair(first: ClubId, second: ClubId) -> (ClubId, ClubId) {
    if first < second {
        (first, second)
    } else {
        (second, first)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleError {
    Empty,
    TooFewTeams {
        teams: usize,
    },
    OddTeamCount {
        teams: usize,
    },
    SelfFixture {
        club_id: ClubId,
    },
    DuplicateHomeFixture {
        home: ClubId,
        away: ClubId,
    },
    DuplicateTeamOnMatchday {
        matchday: u16,
        club_id: ClubId,
    },
    MatchdayCount {
        found: usize,
        expected: usize,
    },
    MatchdayNumber {
        found: u16,
        expected: u16,
    },
    MatchdaySize {
        matchday: u16,
        found: usize,
        expected: usize,
    },
    IncompletePairing {
        first: ClubId,
        second: ClubId,
        home: usize,
        away: usize,
    },
}

impl fmt::Display for ScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "league has no fixtures"),
            Self::TooFewTeams { teams } => {
                write!(f, "a schedule needs at least 2 teams, found {teams}")
            }
            Self::OddTeamCount { teams } => {
                write!(f, "a double round robin needs an even team count, found {teams}")
            }
            Self::SelfFixture { club_id } => {
                write!(f, "club {club_id} is scheduled to play itself")
            }
            Self::DuplicateHomeFixture { home, away } => {
                write!(f, "fixture {home} vs {away} appears more than once at that venue")
            }
            Self::DuplicateTeamOnMatchday { matchday, club_id } => {
                write!(f, "club {club_id} plays twice on matchday {matchday}")
            }
            Self::MatchdayCount { found, expected } => {
                write!(f, "found {found} matchdays, expected {expected}")
            }
            Self::MatchdayNumber { found, expected } => {
                write!(
                    f,
                    "matchday numbers are not contiguous: found {found}, expected {expected}"
                )
            }
            Self::MatchdaySize {
                matchday,
                found,
                expected,
            } => write!(
                f,
                "matchday {matchday} has {found} matches, expected {expected}"
            ),
            Self::IncompletePairing {
                first,
                second,
                home,
                away,
            } => write!(
                f,
                "clubs {first} and {second} meet {home} time(s) at {first} and {away} time(s) at {second}; expected once each way"
            ),
        }
    }
}

impl std::error::Error for ScheduleError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GameDate;

    fn team_ids(count: u32) -> Vec<ClubId> {
        (1..=count).collect()
    }

    fn result_sequences(rounds: &[ScheduledRound], teams: &[ClubId]) -> HashMap<ClubId, Vec<char>> {
        let mut sequences: HashMap<ClubId, Vec<char>> =
            teams.iter().map(|club_id| (*club_id, Vec::new())).collect();
        for round in rounds {
            for scheduled in &round.matches {
                sequences
                    .get_mut(&scheduled.home)
                    .expect("home club is in the league")
                    .push('H');
                sequences
                    .get_mut(&scheduled.away)
                    .expect("away club is in the league")
                    .push('A');
            }
        }
        sequences
    }

    fn longest_run(results: &[char], target: char) -> usize {
        let mut longest = 0;
        let mut current = 0;
        for result in results {
            current = if *result == target { current + 1 } else { 0 };
            longest = longest.max(current);
        }
        longest
    }

    fn materialize(rounds: &[ScheduledRound], league_id: LeagueId) -> Vec<Fixture> {
        let start = GameDate::new(2025, 8, 9).expect("valid season start");
        let mut fixtures = Vec::new();
        for round in rounds {
            let date = start.add_days(u32::from(round.matchday - 1) * 7);
            for scheduled in &round.matches {
                fixtures.push(Fixture {
                    id: (fixtures.len() + 1) as u32,
                    league_id,
                    season_start_year: 2025,
                    matchday: round.matchday,
                    date,
                    home_club_id: scheduled.home,
                    away_club_id: scheduled.away,
                    result: None,
                    competition: crate::FixtureCompetition::League,
                    cup_id: None,
                    stage: None,
                });
            }
        }
        fixtures
    }

    #[test]
    fn berger_builds_a_complete_double_round_robin() {
        let teams = team_ids(20);
        let rounds = berger_schedule(&teams).expect("even team count");

        assert_eq!(rounds.len(), 38);
        for (index, round) in rounds.iter().enumerate() {
            assert_eq!(round.matchday, (index + 1) as u16);
            assert_eq!(round.matches.len(), 10);

            let mut playing = HashSet::new();
            for scheduled in &round.matches {
                assert!(
                    playing.insert(scheduled.home),
                    "team plays twice on one matchday"
                );
                assert!(
                    playing.insert(scheduled.away),
                    "team plays twice on one matchday"
                );
            }
            assert_eq!(playing.len(), 20);
        }

        let fixtures = materialize(&rounds, 1);
        verify_league_schedule(&fixtures, 1).expect("schedule must be complete");

        assert_eq!(fixtures.len(), 380);
        for club in teams {
            let home_games = fixtures.iter().filter(|f| f.home_club_id == club).count();
            let away_games = fixtures.iter().filter(|f| f.away_club_id == club).count();
            assert_eq!(home_games, 19, "club {club} home games");
            assert_eq!(away_games, 19, "club {club} away games");
        }
    }

    #[test]
    fn full_season_home_away_streaks_stay_within_two() {
        for team_count in (4..=20).step_by(2) {
            let teams = team_ids(team_count);
            let rounds = berger_schedule(&teams).expect("even team count");
            let fixtures = materialize(&rounds, 1);
            verify_league_schedule(&fixtures, 1).expect("complete double round robin");
            let sequences = result_sequences(&rounds, &teams);

            for club_id in &teams {
                let sequence = sequences.get(club_id).expect("club sequence");
                assert_eq!(
                    sequence.len(),
                    2 * (team_count as usize - 1),
                    "club {club_id} plays every matchday in a {team_count}-team league"
                );
                assert!(
                    longest_run(sequence, 'H') <= 2,
                    "club {club_id} has a home streak longer than two: {sequence:?}"
                );
                assert!(
                    longest_run(sequence, 'A') <= 2,
                    "club {club_id} has an away streak longer than two: {sequence:?}"
                );
                assert!(
                    sequence[..3].contains(&'H') && sequence[..3].contains(&'A'),
                    "club {club_id} must have both venues in the first three matchdays: {sequence:?}"
                );
            }

            // The fixed pivot must alternate every round. This is the canonical
            // Berger rule that anchors the whole home/away pattern, including
            // across the Matchday 19 -> 20 leg boundary.
            let pivot = sequences.get(&teams[0]).expect("pivot sequence");
            assert!(
                pivot.windows(2).all(|pair| pair[0] != pair[1]),
                "pivot must alternate home and away every round: {pivot:?}"
            );

            // No three-match streak may cross the leg boundary (Matchday 19 -> 20
            // for a 20-team league).
            for club_id in &teams {
                let sequence = sequences.get(club_id).expect("club sequence");
                let boundary = &sequence[team_count as usize - 3..=team_count as usize];
                assert!(
                    boundary
                        .windows(3)
                        .any(|window| window[0] != window[1] || window[1] != window[2]),
                    "club {club_id} has a streak across the legs: {boundary:?}"
                );
            }
        }
    }

    #[test]
    fn seeded_shuffle_is_reproducible_and_changes_by_season() {
        let teams = team_ids(20);
        let mut first = teams.clone();
        let mut repeat = teams.clone();
        let seed = schedule_seed(42, 2025, 1);
        shuffle_teams(&mut first, seed);
        shuffle_teams(&mut repeat, seed);
        assert_eq!(
            first, repeat,
            "the same season seed must reproduce the order"
        );

        let mut other_season = teams.clone();
        shuffle_teams(&mut other_season, schedule_seed(42, 2026, 1));
        assert_ne!(other_season, first, "a new season must reshuffle the order");

        let schedule = berger_schedule_seeded(&teams, seed).expect("seeded schedule");
        let repeated = berger_schedule_seeded(&teams, seed).expect("seeded schedule");
        assert_eq!(schedule, repeated, "seeded schedules must be reproducible");

        let fixtures = materialize(&schedule, 1);
        verify_league_schedule(&fixtures, 1).expect("seeded schedule stays complete");
        let sequences = result_sequences(&schedule, &teams);
        for club_id in teams {
            let home_games = fixtures
                .iter()
                .filter(|fixture| fixture.home_club_id == club_id)
                .count();
            let away_games = fixtures
                .iter()
                .filter(|fixture| fixture.away_club_id == club_id)
                .count();
            assert_eq!(home_games, 19, "club {club_id} home games");
            assert_eq!(away_games, 19, "club {club_id} away games");

            let sequence = sequences.get(&club_id).expect("club sequence");
            assert!(longest_run(sequence, 'H') <= 2);
            assert!(longest_run(sequence, 'A') <= 2);
            assert!(sequence[..3].contains(&'H') && sequence[..3].contains(&'A'));
        }
    }

    #[test]
    fn every_pair_meets_once_home_and_once_away() {
        let teams = team_ids(20);
        let rounds = berger_schedule(&teams).expect("even team count");
        for (index, first) in teams.iter().enumerate() {
            for second in teams.iter().skip(index + 1) {
                let first_home = rounds
                    .iter()
                    .flat_map(|round| &round.matches)
                    .filter(|m| m.home == *first && m.away == *second)
                    .count();
                let second_home = rounds
                    .iter()
                    .flat_map(|round| &round.matches)
                    .filter(|m| m.home == *second && m.away == *first)
                    .count();
                assert_eq!(first_home, 1, "{first} hosts {second}");
                assert_eq!(second_home, 1, "{second} hosts {first}");
            }
        }
    }

    #[test]
    fn odd_team_counts_are_rejected() {
        assert_eq!(
            berger_schedule(&team_ids(19)),
            Err(ScheduleError::OddTeamCount { teams: 19 })
        );
        assert_eq!(
            berger_schedule(&team_ids(1)),
            Err(ScheduleError::TooFewTeams { teams: 1 })
        );
    }

    #[test]
    fn verifier_rejects_a_missing_return_fixture() {
        let rounds = berger_schedule(&team_ids(4)).expect("even team count");
        let mut fixtures = materialize(&rounds, 1);
        fixtures.remove(0);

        let error = verify_league_schedule(&fixtures, 1).expect_err("removal must be detected");
        assert!(matches!(
            error,
            ScheduleError::MatchdayCount { .. }
                | ScheduleError::IncompletePairing { .. }
                | ScheduleError::MatchdaySize { .. }
        ));
    }

    #[test]
    fn verifier_rejects_a_duplicated_fixture() {
        let rounds = berger_schedule(&team_ids(4)).expect("even team count");
        let mut fixtures = materialize(&rounds, 1);
        let source = fixtures[0].clone();
        fixtures.push(Fixture { id: 999, ..source });

        let error = verify_league_schedule(&fixtures, 1).expect_err("duplicate must be detected");
        assert_eq!(
            error,
            ScheduleError::DuplicateHomeFixture {
                home: source.home_club_id,
                away: source.away_club_id
            }
        );
    }
}
