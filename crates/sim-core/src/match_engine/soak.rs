//! Parallel season soak.
//!
//! One call simulates every fixture in one league. Matches are independent until
//! results are folded back into the table, so `rayon` can fan them out across all
//! cores and the aggregate stays bit-for-bit deterministic per fixture seed.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use rayon::prelude::*;

use crate::{ClubId, FixtureId, LeagueId, PlayerId, World};

use super::event::MatchEvent;
use super::team::MatchTeam;
use super::{simulate_match, Formation, MatchConfig, MatchError, Tactics};

/// One player's goal tally across the soaked season.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScorerTally {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_name: String,
    pub goals: u32,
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
}

fn percentage(count: usize, total: usize) -> f64 {
    if total == 0 {
        0.0
    } else {
        100.0 * count as f64 / total as f64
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
    for club_id in clubs {
        // Rotate formations so a single soak exercises every shape. Mentality,
        // passing, and pressing stay balanced so the calibration stays stable.
        let formation = Formation::ALL[(club_id as usize) % Formation::ALL.len()];
        let tactics = Tactics::with_formation(formation);
        let team = MatchTeam::from_world(world, club_id, tactics)?;
        teams.insert(club_id, team);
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
        top_scorers: Vec::new(),
        elapsed,
    };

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

        for event in &match_report.events {
            if let MatchEvent::Goal { scorer, .. } = event {
                *scorer_counts.entry(*scorer).or_insert(0) += 1;
            }
        }
    }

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
        // tuning change that makes football boring fails loudly here.
        assert!(
            (2.6..=2.9).contains(&report.average_goals_per_match()),
            "goals per game drifted to {:.2}",
            report.average_goals_per_match()
        );
        assert!(
            report.home_wins > report.away_wins,
            "home advantage vanished: {} vs {}",
            report.home_wins,
            report.away_wins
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
