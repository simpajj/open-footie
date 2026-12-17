//! End-of-season "Season Wrapped" recap for the managed club.
//!
//! The summary is compact, serialisable, and generated right before the season
//! rollover clears the current season's tables and player stats. Past summaries
//! stay on the career as a browsable scrapbook.

use serde::{Deserialize, Serialize};

use crate::identity::{IdentityPreset, SquadEthos};
use crate::stats::LeagueTableRow;
use crate::{ClubId, Fixture, FixtureCompetition, Game, GameDate, PlayerId, SeasonSummary};

/// A standout result, keeping the opponent id for a clickable club link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappedMatchHighlight {
    pub scoreline: String,
    pub opponent_club_id: ClubId,
    pub opponent_name: String,
    pub competition: String,
    pub date: GameDate,
    pub goals_for: u8,
    pub goals_against: u8,
}

/// A standout player with a concise supporting line.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappedPlayerHighlight {
    pub player_id: PlayerId,
    pub player_name: String,
    pub detail: String,
}

/// The best arrival from the season's transfer business.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappedSigningHighlight {
    pub player_id: PlayerId,
    pub player_name: String,
    pub from_club_id: Option<ClubId>,
    pub from_club_name: String,
    pub fee: i64,
    pub detail: String,
}

/// Compact end-of-season recap stored for every completed season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonWrappedSummary {
    pub season_label: String,
    pub season_start_year: u16,
    /// Club whose season this recap belongs to. Missing on legacy saves until
    /// the deterministic load backfill assigns the then-managed club.
    #[serde(default)]
    pub club_id: Option<ClubId>,
    // Headline finish
    pub league_name: String,
    /// Division tier at the time, used by the Club Museum era grouping.
    #[serde(default)]
    pub league_tier: u8,
    pub league_position: u16,
    pub board_expectation: u16,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub points: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub domestic_cup_run: String,
    pub continental_cup_run: String,
    // Club identity verdict
    pub identity_preset: IdentityPreset,
    pub identity_preset_label: String,
    pub squad_ethos: SquadEthos,
    pub squad_ethos_label: String,
    pub identity_alignment: u8,
    pub identity_verdict: String,
    // Standout moments
    #[serde(default)]
    pub biggest_win: Option<WrappedMatchHighlight>,
    #[serde(default)]
    pub top_scorer: Option<WrappedPlayerHighlight>,
    #[serde(default)]
    pub player_of_season: Option<WrappedPlayerHighlight>,
    #[serde(default)]
    pub signing_of_season: Option<WrappedSigningHighlight>,
    #[serde(default)]
    pub breakthrough_youth: Option<WrappedPlayerHighlight>,
    #[serde(default)]
    pub records_broken: Vec<String>,
    // Board confidence and reputation
    pub board_verdict: String,
    pub reputation_delta: i8,
    pub manager_reputation: u8,
    /// Persistent board confidence score after the season review.
    #[serde(default = "default_board_confidence_score")]
    pub board_confidence: i8,
    /// Compact active/completed board chapter readout for this season.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_readout: Option<String>,
}

fn default_board_confidence_score() -> i8 {
    50
}

fn competition_label(game: &Game, fixture: &Fixture) -> String {
    match fixture.competition {
        FixtureCompetition::League => game
            .world
            .league(fixture.league_id)
            .map_or_else(|| "League".to_string(), |league| league.name.clone()),
        FixtureCompetition::DomesticCup => fixture
            .cup_id
            .and_then(|cup_id| game.cups.domestic.iter().find(|cup| cup.id == cup_id))
            .map_or_else(|| "Domestic Cup".to_string(), |cup| cup.name.clone()),
        FixtureCompetition::ContinentalCup => game
            .cups
            .continental
            .as_ref()
            .map_or_else(|| "Continental Cup".to_string(), |cup| cup.name.clone()),
    }
}

fn domestic_cup_run(game: &Game, club_id: ClubId) -> String {
    let Some(club) = game.world.club(club_id) else {
        return "Did not enter".to_string();
    };
    let Some(cup) = game.cups.domestic.iter().find(|cup| {
        cup.season_start_year == game.season_start_year && cup.nation_id == club.nation_id
    }) else {
        return "Did not enter".to_string();
    };
    if cup.winner == Some(club_id) {
        return "Winners".to_string();
    }
    if cup.runner_up == Some(club_id) {
        return "Runners-up".to_string();
    }
    let mut last_stage = None;
    for round in &cup.rounds {
        let appeared = round.fixture_ids.iter().any(|fixture_id| {
            game.world.fixtures.iter().any(|fixture| {
                fixture.id == *fixture_id
                    && (fixture.home_club_id == club_id || fixture.away_club_id == club_id)
            })
        });
        if appeared {
            last_stage = Some(round.stage);
        }
    }
    last_stage.map_or_else(
        || "Did not enter".to_string(),
        |stage| format!("Eliminated in {}", stage.label()),
    )
}

fn continental_cup_run(game: &Game, club_id: ClubId) -> String {
    let Some(cup) = game
        .cups
        .continental
        .as_ref()
        .filter(|cup| cup.season_start_year == game.season_start_year)
    else {
        return "Did not qualify".to_string();
    };
    if !cup.entrants.contains(&club_id) {
        return "Did not qualify".to_string();
    }
    if cup.winner == Some(club_id) {
        return "Winners".to_string();
    }
    if cup.runner_up == Some(club_id) {
        return "Runners-up".to_string();
    }
    let mut last_stage = None;
    let group_appearance = cup.groups.iter().any(|group| {
        group.fixture_ids.iter().any(|fixture_id| {
            game.world.fixtures.iter().any(|fixture| {
                fixture.id == *fixture_id
                    && (fixture.home_club_id == club_id || fixture.away_club_id == club_id)
            })
        })
    }) || cup
        .groups
        .iter()
        .any(|group| group.club_ids.contains(&club_id));
    if group_appearance {
        last_stage = Some(crate::CupStage::Group);
    }
    for round in &cup.knockout {
        let appeared = round.fixture_ids.iter().any(|fixture_id| {
            game.world.fixtures.iter().any(|fixture| {
                fixture.id == *fixture_id
                    && (fixture.home_club_id == club_id || fixture.away_club_id == club_id)
            })
        });
        if appeared {
            last_stage = Some(round.stage);
        }
    }
    last_stage.map_or_else(
        || "Group Stage".to_string(),
        |stage| stage.label().to_string(),
    )
}

fn biggest_win(game: &Game, club_id: ClubId) -> Option<WrappedMatchHighlight> {
    let season = game.season_start_year;
    let mut best: Option<(i16, u8, GameDate, u32, WrappedMatchHighlight)> = None;
    for fixture in &game.world.fixtures {
        if fixture.season_start_year != season {
            continue;
        }
        let Some(result) = fixture.result else {
            continue;
        };
        let (goals_for, goals_against, opponent_club_id) = if fixture.home_club_id == club_id {
            (result.home_goals, result.away_goals, fixture.away_club_id)
        } else if fixture.away_club_id == club_id {
            (result.away_goals, result.home_goals, fixture.home_club_id)
        } else {
            continue;
        };
        if goals_for <= goals_against {
            continue;
        }
        let margin = i16::from(goals_for) - i16::from(goals_against);
        let better = best
            .as_ref()
            .is_none_or(|(best_margin, best_for, best_date, best_id, _)| {
                (margin, goals_for, fixture.date, fixture.id)
                    > (*best_margin, *best_for, *best_date, *best_id)
            });
        if better {
            let opponent_name = game.world.club(opponent_club_id).map_or_else(
                || format!("Club {opponent_club_id}"),
                |club| club.name.clone(),
            );
            best = Some((
                margin,
                goals_for,
                fixture.date,
                fixture.id,
                WrappedMatchHighlight {
                    scoreline: format!("{goals_for}-{goals_against}"),
                    opponent_club_id,
                    opponent_name,
                    competition: competition_label(game, fixture),
                    date: fixture.date,
                    goals_for,
                    goals_against,
                },
            ));
        }
    }
    best.map(|(_, _, _, _, highlight)| highlight)
}

fn managed_player_of_season(game: &Game, club_id: ClubId) -> Option<WrappedPlayerHighlight> {
    let mut candidates: Vec<(f64, u32, PlayerId, WrappedPlayerHighlight)> = Vec::new();
    for stats in game.player_stats.values() {
        if stats.club_id != Some(club_id) || stats.apps == 0 || stats.rating_count == 0 {
            continue;
        }
        let Some(player) = game.world.player(stats.player_id) else {
            continue;
        };
        let average = stats.average_rating();
        let contributions = u32::from(stats.goals)
            .saturating_mul(3)
            .saturating_add(u32::from(stats.assists));
        candidates.push((
            average,
            contributions,
            player.id,
            WrappedPlayerHighlight {
                player_id: player.id,
                player_name: player.name.clone(),
                detail: format!("{:.2} avg · {}g {}a", average, stats.goals, stats.assists),
            },
        ));
    }
    candidates
        .into_iter()
        .max_by(|first, second| {
            first
                .0
                .partial_cmp(&second.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| first.1.cmp(&second.1))
                .then_with(|| second.2.cmp(&first.2))
        })
        .map(|(_, _, _, highlight)| highlight)
}

fn breakthrough_youth(game: &Game, club_id: ClubId) -> Option<WrappedPlayerHighlight> {
    let mut candidates: Vec<(i32, u32, PlayerId, WrappedPlayerHighlight)> = Vec::new();
    for stats in game.player_stats.values() {
        if stats.club_id != Some(club_id) || stats.apps == 0 {
            continue;
        }
        let Some(player) = game.world.player(stats.player_id) else {
            continue;
        };
        if player.age > 21 && player.squad_tier != crate::SquadTier::Academy {
            continue;
        }
        let average = stats.average_rating();
        let score = i32::from(stats.goals) * 4
            + i32::from(stats.assists) * 2
            + (average * 10.0).round() as i32
            - i32::from(player.age);
        candidates.push((
            score,
            u32::from(stats.apps),
            player.id,
            WrappedPlayerHighlight {
                player_id: player.id,
                player_name: player.name.clone(),
                detail: format!(
                    "{}yo · {} apps · {}g {}a",
                    player.age, stats.apps, stats.goals, stats.assists
                ),
            },
        ));
    }
    candidates
        .into_iter()
        .max_by(|first, second| {
            first
                .0
                .cmp(&second.0)
                .then_with(|| first.1.cmp(&second.1))
                .then_with(|| second.2.cmp(&first.2))
        })
        .map(|(_, _, _, highlight)| highlight)
}

fn signing_of_season(game: &Game, club_id: ClubId) -> Option<WrappedSigningHighlight> {
    let season = game.season_start_year;
    let mut best: Option<(f64, PlayerId, WrappedSigningHighlight)> = None;
    for record in game
        .transfer_history
        .iter()
        .filter(|record| record.season_start_year == season && record.to_club_id == club_id)
    {
        if game.world.player(record.player_id).is_none() {
            continue;
        }
        let stats = game.player_stats.get(&record.player_id);
        let rating = stats
            .filter(|stats| stats.apps > 0 && stats.rating_count > 0)
            .map(|stats| stats.average_rating())
            .unwrap_or(0.0);
        let value_ratio = if record.fee > 0 {
            record.value as f64 / record.fee as f64
        } else {
            2.5
        };
        let score = rating * 100.0 + f64::from(record.current_ability) + value_ratio.min(6.0) * 6.0;
        let fee_label = if record.fee > 0 {
            format!("£{:.1}M", record.fee as f64 / 1_000_000.0)
        } else {
            "Free".to_string()
        };
        let detail = match stats.filter(|stats| stats.apps > 0) {
            Some(stats) => format!(
                "{}g {}a · {:.2} avg · {} from {}",
                stats.goals,
                stats.assists,
                stats.average_rating(),
                fee_label,
                record.from_club_name
            ),
            None => format!(
                "{} · {} from {}",
                fee_label,
                record.position.code(),
                record.from_club_name
            ),
        };
        let highlight = WrappedSigningHighlight {
            player_id: record.player_id,
            player_name: record.player_name.clone(),
            from_club_id: record.from_club_id,
            from_club_name: record.from_club_name.clone(),
            fee: record.fee,
            detail,
        };
        if best.as_ref().is_none_or(|(best_score, best_id, _)| {
            score > *best_score || (score == *best_score && record.player_id < *best_id)
        }) {
            best = Some((score, record.player_id, highlight));
        }
    }
    best.map(|(_, _, highlight)| highlight)
}

fn identity_verdict(matches: u32, alignment: u8) -> String {
    if matches == 0 {
        return "No competitive minutes to judge the style map.".to_string();
    }
    if alignment >= 80 {
        "Executed to plan across the season.".to_string()
    } else if alignment >= 65 {
        "Mostly on plan; a few axes drifted.".to_string()
    } else if alignment >= 50 {
        "Identity drifted from the target style.".to_string()
    } else {
        "Tactical mismatch between plan and pitch.".to_string()
    }
}

fn board_verdict(relegated: bool, delta: i8, trophies: u32) -> String {
    if relegated || delta <= -3 {
        "Furious".to_string()
    } else if delta < 0 {
        "Under pressure".to_string()
    } else if trophies > 0 || delta >= 3 {
        "Delighted".to_string()
    } else if delta >= 1 {
        "Satisfied".to_string()
    } else {
        "Met expectations".to_string()
    }
}

impl Game {
    /// Build, persist, and return the managed club's Season Wrapped summary.
    pub(crate) fn build_season_wrapped_summary(
        &mut self,
        summary: &SeasonSummary,
    ) -> SeasonWrappedSummary {
        let club_id = self.user_club_id;
        let season_start_year = self.season_start_year;
        let league_name = self.user_league().name.clone();
        let league_tier = self.user_league().tier;
        let row: Option<LeagueTableRow> = self.user_table().row(club_id).cloned();
        let league_position = row
            .as_ref()
            .map_or(summary.user_position, |row| row.position);
        let points = row.as_ref().map_or(summary.user_points, |row| row.points);
        let played = row.as_ref().map_or(0, |row| row.played);
        let won = row.as_ref().map_or(0, |row| row.won);
        let drawn = row.as_ref().map_or(0, |row| row.drawn);
        let lost = row.as_ref().map_or(0, |row| row.lost);
        let goals_for = row.as_ref().map_or(0, |row| row.goals_for);
        let goals_against = row.as_ref().map_or(0, |row| row.goals_against);
        let board_expectation = self.board_expectation_for_club(club_id);

        let domestic_cup_run = domestic_cup_run(self, club_id);
        let continental_cup_run = continental_cup_run(self, club_id);

        let identity = self.club_identity(club_id);
        let profile = self.club_style_profile(club_id);
        let identity_alignment = if profile.matches == 0 {
            0
        } else {
            profile.alignment_score
        };
        let identity_verdict = identity_verdict(profile.matches, identity_alignment);

        let biggest_win = biggest_win(self, club_id);
        let top_scorer = summary
            .top_scorer
            .as_ref()
            .map(|scorer| WrappedPlayerHighlight {
                player_id: scorer.player_id,
                player_name: scorer.player_name.clone(),
                detail: format!("{} goals", scorer.goals),
            });
        let player_of_season = managed_player_of_season(self, club_id);
        let signing_of_season = signing_of_season(self, club_id);
        let breakthrough_youth = breakthrough_youth(self, club_id);
        let mut records_broken = self.season_record_breaks.clone();
        records_broken.sort();
        records_broken.dedup();

        let team_count = self.user_table().rows.len() as u16;
        let relegation_spots = self.user_league().relegation_spots;
        let relegated = relegation_spots > 0
            && league_position > team_count.saturating_sub(u16::from(relegation_spots));
        let league_champion = league_position == 1;
        let domestic_winner =
            self.cups.domestic.iter().any(|cup| {
                cup.season_start_year == season_start_year && cup.winner == Some(club_id)
            });
        let continental_winner = self.cups.continental.as_ref().is_some_and(|cup| {
            cup.season_start_year == season_start_year && cup.winner == Some(club_id)
        });
        let trophies =
            u32::from(league_champion) + u32::from(domestic_winner) + u32::from(continental_winner);
        let overperformance = i32::from(board_expectation) - i32::from(league_position);
        let mut delta = if overperformance >= 10 {
            4
        } else if overperformance >= 5 {
            3
        } else if overperformance >= 2 {
            2
        } else if overperformance >= 1 {
            1
        } else if overperformance == 0 {
            0
        } else if overperformance >= -2 {
            -1
        } else if overperformance >= -6 {
            -2
        } else {
            -3
        };
        if league_champion {
            delta += 1;
        }
        delta += trophies as i32;
        if relegated {
            delta = delta.min(-3);
        }
        let reputation_delta = delta.clamp(-5, 5) as i8;
        let verdict = board_verdict(relegated, reputation_delta, trophies);
        let current_reputation = self.manager_reputation.clamp(1, 20);
        let new_reputation =
            (i16::from(current_reputation) + i16::from(reputation_delta)).clamp(1, 20) as u8;
        self.manager_reputation = new_reputation;
        self.adjust_board_confidence(reputation_delta.saturating_mul(2));
        let board_confidence = self.board_confidence.score;
        let chapter_readout = self.chapter_readout();

        SeasonWrappedSummary {
            season_label: summary.season_label.clone(),
            season_start_year,
            club_id: Some(club_id),
            league_name,
            league_tier,
            league_position,
            board_expectation,
            played,
            won,
            drawn,
            lost,
            points,
            goals_for,
            goals_against,
            domestic_cup_run,
            continental_cup_run,
            identity_preset: identity.preset,
            identity_preset_label: identity.preset.label().to_string(),
            squad_ethos: identity.squad_ethos,
            squad_ethos_label: identity.squad_ethos.label().to_string(),
            identity_alignment,
            identity_verdict,
            biggest_win,
            top_scorer,
            player_of_season,
            signing_of_season,
            breakthrough_youth,
            records_broken,
            board_verdict: verdict,
            reputation_delta,
            manager_reputation: new_reputation,
            board_confidence,
            chapter_readout,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate_world, NewGameConfig, WorldGenConfig};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn season_wrapped_generates_persists_and_survives_rollover() {
        let mut game = game();
        let user_club_id = game.user_club_id;
        let user_league_id = game.user_league_id();
        // Seed a played fixture and managed player stats so the highlights are populated.
        let fixture_index = game
            .world
            .fixtures
            .iter()
            .position(|fixture| {
                fixture.season_start_year == game.season_start_year
                    && fixture.home_club_id == user_club_id
            })
            .expect("user home fixture");
        {
            let fixture = &mut game.world.fixtures[fixture_index];
            fixture.result = Some(crate::MatchResult {
                home_goals: 4,
                away_goals: 0,
            });
        }
        let opponent_id = game.world.fixtures[fixture_index].away_club_id;
        let player_id = game
            .world
            .senior_players_of_club(user_club_id)
            .map(|player| player.id)
            .find(|player_id| {
                let player = game.world.player(*player_id).expect("player");
                game.world
                    .players
                    .iter()
                    .any(|other| other.id == player.id && other.club_id == Some(user_club_id))
            })
            .expect("user player");
        let mut stats = crate::PlayerSeasonStats::new(player_id, Some(user_club_id));
        stats.apps = 30;
        stats.starts = 30;
        stats.minutes = 2_700;
        stats.goals = 20;
        stats.assists = 5;
        stats.rating_count = 30;
        stats.rating_total = 210.0;
        game.player_stats.insert(player_id, stats);
        game.season_matches = 38;
        game.season_goals = 60;
        game.season_home_wins = 14;
        game.season_draws = 10;
        game.season_away_wins = 8;
        game.season_home_wins = 14;
        game.date = GameDate::new(2026, 6, 30).expect("date");
        let _ = user_league_id;
        let report = game.step_day().expect("rollover");
        assert!(report.season_changed);
        assert_eq!(game.season_start_year, 2026);
        assert_eq!(game.season_wrapped_summaries.len(), 1);
        let wrapped = &game.season_wrapped_summaries[0];
        assert_eq!(wrapped.season_label, "2025/26");
        assert_eq!(
            wrapped.identity_preset,
            game.club_identity(user_club_id).preset
        );
        assert!(!wrapped.identity_verdict.is_empty());
        assert!(!wrapped.board_verdict.is_empty());
        assert!((-5..=5).contains(&wrapped.reputation_delta));
        assert!((1..=20).contains(&wrapped.manager_reputation));
        assert_eq!(
            wrapped.biggest_win.as_ref().map(|win| win.opponent_club_id),
            Some(opponent_id)
        );
        assert!(wrapped.top_scorer.is_some());
        assert!(wrapped.player_of_season.is_some());
        assert!(wrapped.breakthrough_youth.is_some());

        // Persistence across a serialised round trip and a second rollover.
        let json = serde_json::to_string(&game).expect("serialize");
        let restored: Game = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(
            restored.season_wrapped_summaries,
            game.season_wrapped_summaries
        );
        restored.validate().expect("restored game valid");

        game.season_matches = 1;
        game.season_goals = 2;
        game.date = GameDate::new(2027, 6, 30).expect("date");
        let report = game.step_day().expect("second rollover");
        assert!(report.season_changed);
        assert_eq!(game.season_wrapped_summaries.len(), 2);
        assert!(
            game.season_wrapped_summaries[0].season_start_year
                < game.season_wrapped_summaries[1].season_start_year
        );
        game.validate().expect("two wrapped seasons valid");
    }

    #[test]
    fn legacy_save_and_world_pack_start_with_defaults_and_seeded_managers() {
        let game = game();
        let mut value = serde_json::to_value(&game).expect("serialize");
        let object = value.as_object_mut().expect("object");
        for key in [
            "ai_managers",
            "manager_h2h",
            "manager_sacking_log",
            "world_event_history",
            "season_wrapped_summaries",
            "manager_reputation",
            "manager_midseason_reviewed_season",
            "world_event_midseason_season",
            "world_event_offseason_season",
            "board_expectation_boost",
            "fire_sale_listings",
            "season_record_breaks",
        ] {
            object.remove(key);
        }
        let mut legacy: Game = serde_json::from_value(value).expect("legacy save parses");
        assert!(legacy.season_wrapped_summaries.is_empty());
        assert!(legacy.ai_managers.is_empty());
        legacy.ensure_support_data();
        assert!(!legacy.ai_managers.is_empty());
        assert!((12..=18).contains(&legacy.free_agent_managers().len()));
        legacy.validate().expect("legacy save backfilled");

        let world = generate_world(&WorldGenConfig::default());
        let from_pack = Game::from_world(world, "Pack Manager", 1, true).expect("from v1 world");
        from_pack.validate().expect("v1 world pack career valid");
        assert!(from_pack.season_wrapped_summaries.is_empty());
        assert_eq!(from_pack.world.clubs.len(), 120);
    }
}
