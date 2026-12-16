//! Domestic and continental cup competitions.
//!
//! Domestic cups combine both divisions of one nation: sixteen bottom seeds
//! play a preliminary round, then the twenty-four byes join the eight winners
//! in a 32-team knockout. The continental cup takes the top five of each Tier 1
//! league plus the reigning holder (or the best sixth-place side), seeds sixteen
//! clubs into four groups of four home and away, then runs a single-leg
//! quarter-final, semi-final, and final. All ties are resolved with extra time
//! and penalties by the match engine.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::career::DayReport;
use crate::finance::cup_prize_for_round;
use crate::inbox::{InboxEntity, InboxKind};
use crate::rng::SplitMix64;
use crate::{
    Club, ClubId, CupStage, Fixture, FixtureCompetition, FixtureId, Game, GameDate, NationId,
};

pub const CONTINENTAL_CUP_ID: u32 = 100;
/// Revision bumped when group scheduling changes so pre-season saves can redraw.
pub const CONTINENTAL_SCHEDULE_REVISION: u8 = 3;

/// One knockout round in a cup state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CupRound {
    pub stage: CupStage,
    pub date: GameDate,
    pub fixture_ids: Vec<FixtureId>,
    pub drawn: bool,
    pub completed: bool,
}

impl CupRound {
    pub fn new(stage: CupStage, date: GameDate) -> Self {
        Self {
            stage,
            date,
            fixture_ids: Vec::new(),
            drawn: false,
            completed: false,
        }
    }

    pub fn label(&self) -> String {
        self.stage.label().to_string()
    }
}

/// One nation's combined Tier 1 + Tier 2 cup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomesticCup {
    pub id: u32,
    pub nation_id: NationId,
    pub name: String,
    pub season_start_year: u16,
    pub entrants: Vec<ClubId>,
    pub rounds: Vec<CupRound>,
    pub winner: Option<ClubId>,
    pub runner_up: Option<ClubId>,
}

impl DomesticCup {
    pub fn round_index(&self, stage: CupStage) -> Option<usize> {
        self.rounds.iter().position(|round| round.stage == stage)
    }

    pub fn round_by_stage(&self, stage: CupStage) -> Option<&CupRound> {
        self.rounds.iter().find(|round| round.stage == stage)
    }
}

/// One four-club continental group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinentalGroup {
    pub name: String,
    pub club_ids: Vec<ClubId>,
    pub fixture_ids: Vec<FixtureId>,
}

/// Cross-nation Tier 1 elite cup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinentalCup {
    pub id: u32,
    pub name: String,
    pub season_start_year: u16,
    #[serde(default)]
    pub schedule_revision: u8,
    pub entrants: Vec<ClubId>,
    pub groups: Vec<ContinentalGroup>,
    pub group_dates: Vec<GameDate>,
    pub knockout: Vec<CupRound>,
    pub winner: Option<ClubId>,
    pub runner_up: Option<ClubId>,
}

/// All cup state for one season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CupState {
    #[serde(default)]
    pub season_start_year: u16,
    #[serde(default)]
    pub domestic: Vec<DomesticCup>,
    #[serde(default)]
    pub continental: Option<ContinentalCup>,
}

impl CupState {
    pub fn is_initialized(&self) -> bool {
        self.season_start_year != 0
    }

    pub fn domestic_for_nation(&self, nation_id: NationId) -> Option<&DomesticCup> {
        self.domestic.iter().find(|cup| cup.nation_id == nation_id)
    }

    pub fn domestic_for_club(&self, game: &Game, club_id: ClubId) -> Option<&DomesticCup> {
        let nation_id = game.world.club(club_id)?.nation_id;
        self.domestic_for_nation(nation_id)
    }

    pub fn continental(&self) -> Option<&ContinentalCup> {
        self.continental.as_ref()
    }

    pub fn reached_quarter_final(&self, club_id: ClubId) -> bool {
        for cup in &self.domestic {
            for round in &cup.rounds {
                if matches!(
                    round.stage,
                    CupStage::QuarterFinal | CupStage::SemiFinal | CupStage::Final
                ) && round_contains_club_placeholder(round, club_id)
                {
                    // Placeholder until we can inspect fixtures; the game-aware
                    // helper below does the real check through fixture winners.
                    return true;
                }
            }
        }
        self.continental.as_ref().is_some_and(|cup| {
            cup.knockout.iter().any(|round| {
                matches!(
                    round.stage,
                    CupStage::QuarterFinal | CupStage::SemiFinal | CupStage::Final
                ) && round_contains_club_placeholder(round, club_id)
            })
        })
    }
}

fn round_contains_club_placeholder(_round: &CupRound, _club_id: ClubId) -> bool {
    false
}

/// A continental group table row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupStanding {
    pub club_id: ClubId,
    pub club_name: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub goal_difference: i16,
    pub points: u16,
}

pub fn continental_group_table(
    game: &Game,
    cup: &ContinentalCup,
    group: &ContinentalGroup,
) -> Vec<GroupStanding> {
    let mut rows: BTreeMap<ClubId, GroupStanding> = group
        .club_ids
        .iter()
        .map(|club_id| {
            (
                *club_id,
                GroupStanding {
                    club_id: *club_id,
                    club_name: game
                        .world
                        .club(*club_id)
                        .map_or_else(|| format!("Club {club_id}"), |club| club.name.clone()),
                    played: 0,
                    won: 0,
                    drawn: 0,
                    lost: 0,
                    goals_for: 0,
                    goals_against: 0,
                    goal_difference: 0,
                    points: 0,
                },
            )
        })
        .collect();
    let group_fixtures: HashSet<FixtureId> = group.fixture_ids.iter().copied().collect();
    let _ = cup;
    for fixture in &game.world.fixtures {
        if fixture.cup_id != Some(CONTINENTAL_CUP_ID)
            || fixture.stage != Some(CupStage::Group)
            || !group_fixtures.contains(&fixture.id)
        {
            continue;
        }
        let Some(result) = fixture.result else {
            continue;
        };
        if !rows.contains_key(&fixture.home_club_id) || !rows.contains_key(&fixture.away_club_id) {
            continue;
        }
        let home_id = fixture.home_club_id;
        let away_id = fixture.away_club_id;
        if let Some(home) = rows.get_mut(&home_id) {
            home.played += 1;
            home.goals_for += u16::from(result.home_goals);
            home.goals_against += u16::from(result.away_goals);
            match result.home_goals.cmp(&result.away_goals) {
                std::cmp::Ordering::Greater => {
                    home.won += 1;
                    home.points += 3;
                }
                std::cmp::Ordering::Less => {
                    home.lost += 1;
                }
                std::cmp::Ordering::Equal => {
                    home.drawn += 1;
                    home.points += 1;
                }
            }
        }
        if let Some(away) = rows.get_mut(&away_id) {
            away.played += 1;
            away.goals_for += u16::from(result.away_goals);
            away.goals_against += u16::from(result.home_goals);
            match result.home_goals.cmp(&result.away_goals) {
                std::cmp::Ordering::Greater => {
                    away.lost += 1;
                }
                std::cmp::Ordering::Less => {
                    away.won += 1;
                    away.points += 3;
                }
                std::cmp::Ordering::Equal => {
                    away.drawn += 1;
                    away.points += 1;
                }
            }
        }
    }
    let mut table: Vec<GroupStanding> = rows.into_values().collect();
    for row in &mut table {
        row.goal_difference = row.goals_for as i16 - row.goals_against as i16;
    }
    table.sort_by(|first, second| {
        second
            .points
            .cmp(&first.points)
            .then_with(|| second.goal_difference.cmp(&first.goal_difference))
            .then_with(|| second.goals_for.cmp(&first.goals_for))
            .then_with(|| first.club_id.cmp(&second.club_id))
    });
    table
}

fn date(year: u16, month: u8, day: u8) -> GameDate {
    GameDate::new(year, month, day).expect("cup date is valid")
}

pub fn domestic_cup_name(nation_name: &str) -> String {
    match nation_name {
        "Albion" => "Albion Cup".to_string(),
        "Esperia" => "Copa de Esperia".to_string(),
        "Norrland" => "Norrlandscupen".to_string(),
        other => format!("{other} Cup"),
    }
}

fn domestic_round_dates(season: u16) -> [(CupStage, GameDate); 6] {
    [
        (CupStage::Preliminary, date(season, 9, 3)),
        (CupStage::RoundOf32, date(season, 10, 1)),
        (CupStage::RoundOf16, date(season, 11, 5)),
        (CupStage::QuarterFinal, date(season, 12, 17)),
        (CupStage::SemiFinal, date(season + 1, 2, 4)),
        (CupStage::Final, date(season + 1, 5, 6)),
    ]
}

fn continental_group_dates(season: u16) -> Vec<GameDate> {
    vec![
        date(season, 9, 17),
        date(season, 10, 15),
        date(season, 11, 19),
        date(season, 12, 10),
        date(season + 1, 1, 7),
        date(season + 1, 1, 21),
        date(season + 1, 2, 18),
    ]
}

/// Seven-date four-team double round robin with staggered byes. Every club
/// still plays each opponent home and away (six matches), but the two bye
/// stagger lets all four clubs alternate home and away without a repeat.
fn four_team_group_rounds(club_ids: &[ClubId], seed: u64) -> Vec<Vec<(ClubId, ClubId)>> {
    let mut rotated = club_ids.to_vec();
    shuffle(&mut rotated, seed);
    if rotated.len() != 4 {
        return Vec::new();
    }
    let [a, b, c, d] = [rotated[0], rotated[1], rotated[2], rotated[3]];
    vec![
        vec![(c, d)],
        vec![(a, c), (d, b)],
        vec![(b, d), (c, a)],
        vec![(a, b)],
        vec![(b, a), (d, c)],
        vec![(a, d), (c, b)],
        vec![(b, c), (d, a)],
    ]
}

fn continental_knockout_dates(season: u16) -> [(CupStage, GameDate); 3] {
    [
        (CupStage::QuarterFinal, date(season + 1, 3, 11)),
        (CupStage::SemiFinal, date(season + 1, 4, 15)),
        (CupStage::Final, date(season + 1, 5, 20)),
    ]
}

fn stage_index(stage: CupStage, domestic: bool) -> usize {
    if domestic {
        match stage {
            CupStage::Preliminary => 0,
            CupStage::RoundOf32 => 1,
            CupStage::RoundOf16 => 2,
            CupStage::QuarterFinal => 3,
            CupStage::SemiFinal => 4,
            CupStage::Final => 5,
            CupStage::Group => 0,
        }
    } else {
        match stage {
            CupStage::QuarterFinal => 0,
            CupStage::SemiFinal => 1,
            CupStage::Final => 2,
            _ => 0,
        }
    }
}

fn shuffle<T>(items: &mut [T], seed: u64) {
    let mut rng = SplitMix64::new(seed);
    for index in (1..items.len()).rev() {
        let swap = rng.range_usize(0, index);
        items.swap(index, swap);
    }
}

fn next_fixture_id(game: &Game) -> FixtureId {
    game.world
        .fixtures
        .iter()
        .map(|fixture| fixture.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn create_fixture(
    fixtures: &mut Vec<Fixture>,
    next_id: &mut FixtureId,
    cup_id: u32,
    competition: FixtureCompetition,
    stage: CupStage,
    matchday: u16,
    date: GameDate,
    season_start_year: u16,
    home: ClubId,
    away: ClubId,
) -> FixtureId {
    let id = *next_id;
    *next_id = next_id.saturating_add(1);
    fixtures.push(Fixture {
        id,
        league_id: 0,
        season_start_year,
        matchday,
        date,
        home_club_id: home,
        away_club_id: away,
        result: None,
        competition,
        cup_id: Some(cup_id),
        stage: Some(stage),
    });
    id
}

fn pair_clubs(clubs: &mut Vec<ClubId>, seed: u64) -> Vec<(ClubId, ClubId)> {
    shuffle(clubs, seed);
    clubs
        .chunks_exact(2)
        .map(|pair| (pair[0], pair[1]))
        .collect()
}

fn last_cup_was_home(
    game: &Game,
    club_id: ClubId,
    cup_id: u32,
    season_start_year: u16,
) -> Option<bool> {
    game.world
        .fixtures
        .iter()
        .filter(|fixture| {
            fixture.cup_id == Some(cup_id)
                && fixture.season_start_year == season_start_year
                && (fixture.home_club_id == club_id || fixture.away_club_id == club_id)
        })
        .max_by_key(|fixture| (fixture.date, fixture.id))
        .map(|fixture| fixture.home_club_id == club_id)
}

fn orient_cup_pair(
    game: &Game,
    cup_id: u32,
    season_start_year: u16,
    first: ClubId,
    second: ClubId,
    seed: u64,
) -> (ClubId, ClubId) {
    let first_home = last_cup_was_home(game, first, cup_id, season_start_year);
    let second_home = last_cup_was_home(game, second, cup_id, season_start_year);
    match (first_home, second_home) {
        // If one side was away in its last cup match, put it at home now.
        (Some(false), _) => (first, second),
        (None, Some(false)) => (second, first),
        // Otherwise keep the side that was home last time on the road.
        (Some(true), Some(true)) | (Some(true), None) | (None, Some(true)) => (second, first),
        _ => {
            let mut rng = SplitMix64::new(seed);
            if rng.chance(50) {
                (first, second)
            } else {
                (second, first)
            }
        }
    }
}

fn pair_clubs_for_cup(
    game: &Game,
    clubs: &mut Vec<ClubId>,
    cup_id: u32,
    season_start_year: u16,
    seed: u64,
) -> Vec<(ClubId, ClubId)> {
    shuffle(clubs, seed);
    clubs
        .chunks_exact(2)
        .enumerate()
        .map(|(index, pair)| {
            orient_cup_pair(
                game,
                cup_id,
                season_start_year,
                pair[0],
                pair[1],
                seed ^ (index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            )
        })
        .collect()
}

fn fixture_winner(game: &Game, fixture_id: FixtureId) -> Option<ClubId> {
    let fixture = game.world.fixtures.iter().find(|f| f.id == fixture_id)?;
    let result = fixture.result?;
    if result.home_goals > result.away_goals {
        return Some(fixture.home_club_id);
    }
    if result.away_goals > result.home_goals {
        return Some(fixture.away_club_id);
    }
    let detail = game.match_details.get(&fixture_id)?;
    let shootout = detail.shootout.as_ref()?;
    match shootout.winner {
        crate::TeamSide::Home => Some(fixture.home_club_id),
        crate::TeamSide::Away => Some(fixture.away_club_id),
    }
}

fn club_tier(game: &Game, club_id: ClubId) -> u8 {
    game.world
        .club(club_id)
        .and_then(|club| game.world.league(club.league_id))
        .map_or(2, |league| league.tier)
}

fn pay_prize(game: &mut Game, club_id: ClubId, amount: i64) {
    if amount <= 0 {
        return;
    }
    if let Some(club) = game.world.clubs.iter_mut().find(|club| club.id == club_id) {
        club.balance = club.balance.saturating_add(amount);
    }
    let ledger = game.ledger_entry(club_id);
    ledger.prize_money = ledger.prize_money.saturating_add(amount);
}

fn push_cup_note(
    game: &mut Game,
    report: &mut DayReport,
    headline: String,
    body: Vec<String>,
    club_id: ClubId,
) {
    let club_name = game
        .world
        .club(club_id)
        .map_or_else(|| format!("Club {club_id}"), |club| club.name.clone());
    game.push_inbox(
        report,
        InboxKind::CupRoundup,
        headline,
        body,
        vec![InboxEntity::club(club_id, club_name)],
    );
}

/// Initialize cups for a new career or an old save in pre-season.
pub fn ensure_current_season(game: &mut Game) {
    let season = game.season_start_year;
    let pre_season = matches!(game.date.month(), 7 | 8);
    if game.cups.is_initialized() && game.cups.season_start_year == season {
        let legacy_format = game.cups.continental.as_ref().is_some_and(|cup| {
            cup.entrants.len() != 16
                || cup.groups.len() != 4
                || cup.groups.iter().any(|group| group.club_ids.len() != 4)
        });
        let any_season_match_played = game
            .world
            .fixtures
            .iter()
            .any(|fixture| fixture.season_start_year == season && fixture.result.is_some());
        if legacy_format && pre_season && !any_season_match_played {
            // Regenerate a pre-season save that still has the old 12-club draw.
            game.world
                .fixtures
                .retain(|fixture| !(fixture.is_cup() && fixture.season_start_year == season));
            generate_cups_for_season(game, season);
            return;
        }
        let schedule_outdated = game
            .cups
            .continental
            .as_ref()
            .is_some_and(|cup| cup.schedule_revision < CONTINENTAL_SCHEDULE_REVISION);
        let any_continental_played = game.world.fixtures.iter().any(|fixture| {
            fixture.season_start_year == season
                && fixture.cup_id == Some(CONTINENTAL_CUP_ID)
                && fixture.result.is_some()
        });
        if schedule_outdated && !any_continental_played {
            redraw_continental_schedule(game);
        }
        return;
    }
    if !pre_season {
        // An old mid-season save keeps playing league football cleanly and gets
        // cups on the next rollover.
        return;
    }
    generate_cups_for_season(game, season);
}

/// Redraw unplayed continental group fixtures with the current schedule
/// revision while keeping the existing groups and entrants intact.
fn redraw_continental_schedule(game: &mut Game) {
    let Some(mut continental) = game.cups.continental.clone() else {
        return;
    };
    let season = continental.season_start_year;
    let seed = game
        .seed
        .wrapping_mul(0x517C_C1B7_2722_0A95)
        .wrapping_add(u64::from(season) * 977);
    let group_dates = continental.group_dates.clone();
    game.world.fixtures.retain(|fixture| {
        !(fixture.cup_id == Some(CONTINENTAL_CUP_ID) && fixture.season_start_year == season)
    });
    let mut fixtures: Vec<Fixture> = Vec::new();
    let mut next_id = next_fixture_id(game);
    for (group_index, group) in continental.groups.iter_mut().enumerate() {
        let group_seed = seed ^ (group_index as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        let club_ids = group.club_ids.clone();
        group.fixture_ids.clear();
        for (round_index, round) in four_team_group_rounds(&club_ids, group_seed)
            .into_iter()
            .enumerate()
        {
            let date = group_dates[round_index.min(group_dates.len().saturating_sub(1))];
            for (home, away) in round {
                let fixture_id = create_fixture(
                    &mut fixtures,
                    &mut next_id,
                    CONTINENTAL_CUP_ID,
                    FixtureCompetition::ContinentalCup,
                    CupStage::Group,
                    (round_index + 1) as u16,
                    date,
                    season,
                    home,
                    away,
                );
                group.fixture_ids.push(fixture_id);
            }
        }
    }
    continental.schedule_revision = CONTINENTAL_SCHEDULE_REVISION;
    game.world.fixtures.extend(fixtures);
    game.cups.continental = Some(continental);
}

/// Seed the 16 continental qualifiers into four pots and four groups, keeping
/// clubs from the same nation apart where the draw allows it.
fn seed_continental_groups(game: &Game, qualifiers: &[ClubId], seed: u64) -> Vec<Vec<ClubId>> {
    let mut seeded = qualifiers.to_vec();
    seeded.sort_by(|first, second| {
        let first_rep = game.world.club(*first).map_or(0, |club| club.reputation);
        let second_rep = game.world.club(*second).map_or(0, |club| club.reputation);
        second_rep.cmp(&first_rep).then_with(|| first.cmp(second))
    });
    let pots: Vec<Vec<ClubId>> = seeded.chunks(4).map(|chunk| chunk.to_vec()).collect();
    let mut groups: Vec<Vec<ClubId>> = vec![Vec::new(); 4];
    let mut permutations: Vec<[usize; 4]> = Vec::new();
    for a in 0..4 {
        for b in 0..4 {
            if b == a {
                continue;
            }
            for c in 0..4 {
                if c == a || c == b {
                    continue;
                }
                let d = 6usize.saturating_sub(a + b + c);
                permutations.push([a, b, c, d]);
            }
        }
    }
    for (pot_index, pot) in pots.iter().enumerate() {
        if pot.len() != 4 {
            continue;
        }
        shuffle(
            &mut permutations,
            seed ^ ((pot_index as u64 + 1) * 0x9E37_79B9),
        );
        let mut best: Option<([usize; 4], usize)> = None;
        for permutation in &permutations {
            let mut conflicts = 0usize;
            for (club_index, club_id) in pot.iter().enumerate() {
                let group_index = permutation[club_index];
                let Some(nation_id) = game.world.club(*club_id).map(|club| club.nation_id) else {
                    continue;
                };
                conflicts += groups[group_index]
                    .iter()
                    .filter(|other| {
                        game.world
                            .club(**other)
                            .is_some_and(|club| club.nation_id == nation_id)
                    })
                    .count();
            }
            if best.is_none_or(|(_, best_conflicts)| conflicts < best_conflicts) {
                best = Some((*permutation, conflicts));
            }
        }
        if let Some((permutation, _)) = best {
            for (club_index, club_id) in pot.iter().enumerate() {
                groups[permutation[club_index]].push(*club_id);
            }
        }
    }
    groups
}

/// Select the 16 continental entrants: top five in each Tier 1 league plus the
/// reigning holder (or the best sixth-place Tier 1 club when the holder is
/// already qualified, or in Season 1).
fn select_continental_qualifiers(game: &Game, tier_one_leagues: &[u32]) -> Vec<ClubId> {
    let use_reputation_seed = game.season_summaries.is_empty()
        || tier_one_leagues.iter().all(|league_id| {
            game.tables
                .get(league_id)
                .is_none_or(|table| table.rows.iter().all(|row| row.played == 0))
        });
    let mut qualifiers: Vec<ClubId> = Vec::new();
    let mut sixth_candidates: Vec<ClubId> = Vec::new();
    if use_reputation_seed {
        for league_id in tier_one_leagues {
            let mut clubs: Vec<Club> = game.world.clubs_in_league(*league_id).cloned().collect();
            clubs.sort_by(|first, second| {
                second
                    .reputation
                    .cmp(&first.reputation)
                    .then_with(|| first.id.cmp(&second.id))
            });
            qualifiers.extend(clubs.iter().take(5).map(|club| club.id));
            if let Some(club) = clubs.get(5) {
                sixth_candidates.push(club.id);
            }
        }
    } else {
        for league_id in tier_one_leagues {
            if let Some(table) = game.tables.get(league_id) {
                qualifiers.extend(table.rows.iter().take(5).map(|row| row.club_id));
                if let Some(row) = table.rows.get(5) {
                    sixth_candidates.push(row.club_id);
                }
            } else {
                let mut clubs: Vec<Club> =
                    game.world.clubs_in_league(*league_id).cloned().collect();
                clubs.sort_by(|first, second| {
                    second
                        .reputation
                        .cmp(&first.reputation)
                        .then_with(|| first.id.cmp(&second.id))
                });
                qualifiers.extend(clubs.iter().take(5).map(|club| club.id));
                if let Some(club) = clubs.get(5) {
                    sixth_candidates.push(club.id);
                }
            }
        }
    }
    qualifiers.sort_unstable();
    qualifiers.dedup();

    if let Some(holder) = game.cups.continental.as_ref().and_then(|cup| cup.winner) {
        if game.world.club(holder).is_some() && !qualifiers.contains(&holder) {
            qualifiers.push(holder);
        }
    }
    if qualifiers.len() < 16 {
        if use_reputation_seed {
            let mut ranked = sixth_candidates.clone();
            ranked.sort_by(|first, second| {
                let first_rep = game.world.club(*first).map_or(0, |club| club.reputation);
                let second_rep = game.world.club(*second).map_or(0, |club| club.reputation);
                second_rep.cmp(&first_rep).then_with(|| first.cmp(second))
            });
            if let Some(candidate) = ranked.into_iter().find(|club| !qualifiers.contains(club)) {
                qualifiers.push(candidate);
            }
        } else {
            let row_key = |club_id: ClubId| -> Option<(u16, i16, u16)> {
                game.tables.values().find_map(|table| {
                    table
                        .row(club_id)
                        .map(|row| (row.points, row.goal_difference, row.goals_for))
                })
            };
            let mut ranked = sixth_candidates.clone();
            ranked.sort_by(|first, second| {
                let first_table = row_key(*first);
                let second_table = row_key(*second);
                let first_rep = game.world.club(*first).map_or(0, |club| club.reputation);
                let second_rep = game.world.club(*second).map_or(0, |club| club.reputation);
                second_table
                    .cmp(&first_table)
                    .then_with(|| second_rep.cmp(&first_rep))
                    .then_with(|| first.cmp(second))
            });
            if let Some(candidate) = ranked.into_iter().find(|club| !qualifiers.contains(club)) {
                qualifiers.push(candidate);
            }
        }
    }
    if qualifiers.len() < 16 {
        let mut remaining: Vec<(u8, ClubId)> = game
            .world
            .clubs
            .iter()
            .filter(|club| {
                tier_one_leagues.contains(&club.league_id) && !qualifiers.contains(&club.id)
            })
            .map(|club| (club.reputation, club.id))
            .collect();
        remaining
            .sort_by(|first, second| second.0.cmp(&first.0).then_with(|| first.1.cmp(&second.1)));
        for (_, club_id) in remaining {
            if qualifiers.len() >= 16 {
                break;
            }
            qualifiers.push(club_id);
        }
    }
    qualifiers.sort_unstable();
    qualifiers.dedup();
    qualifiers
}

/// Build the full domestic and continental cup calendar for a season.
pub fn generate_cups_for_season(game: &mut Game, season_start_year: u16) {
    let mut fixtures: Vec<Fixture> = Vec::new();
    let mut next_id = next_fixture_id(game);
    let mut domestic_cups: Vec<DomesticCup> = Vec::new();

    let nations = game.world.nations.clone();
    for nation in &nations {
        let mut entrants: Vec<Club> = game
            .world
            .clubs
            .iter()
            .filter(|club| {
                club.nation_id == nation.id
                    && game
                        .world
                        .league(club.league_id)
                        .is_some_and(|league| league.tier <= 2)
            })
            .cloned()
            .collect();
        entrants.sort_by(|first, second| {
            second
                .reputation
                .cmp(&first.reputation)
                .then_with(|| first.id.cmp(&second.id))
        });
        entrants.truncate(40);
        let entrant_ids: Vec<ClubId> = entrants.iter().map(|club| club.id).collect();
        let cup_id = nation.id;
        let cup_name = domestic_cup_name(&nation.name);
        let rounds = domestic_round_dates(season_start_year)
            .into_iter()
            .map(|(stage, date)| CupRound::new(stage, date))
            .collect::<Vec<_>>();
        let mut cup = DomesticCup {
            id: cup_id,
            nation_id: nation.id,
            name: cup_name,
            season_start_year,
            entrants: entrant_ids.clone(),
            rounds,
            winner: None,
            runner_up: None,
        };
        if entrant_ids.len() == 40 {
            // Bottom sixteen seeds contest the preliminary round; the top
            // twenty-four receive byes into the Round of 32.
            let prelim_seeds: Vec<ClubId> = entrants.iter().skip(24).map(|club| club.id).collect();
            let seed = game
                .seed
                .wrapping_mul(0x9E37_79B9_7F4A_7C15)
                .wrapping_add(u64::from(season_start_year) * 131 + u64::from(cup_id));
            let pairs = pair_clubs(&mut prelim_seeds.clone(), seed ^ 0xC0FF_EE00);
            let round = &mut cup.rounds[0];
            for (index, (home, away)) in pairs.into_iter().enumerate() {
                let fixture_id = create_fixture(
                    &mut fixtures,
                    &mut next_id,
                    cup_id,
                    FixtureCompetition::DomesticCup,
                    CupStage::Preliminary,
                    1,
                    round.date,
                    season_start_year,
                    home,
                    away,
                );
                let _ = index;
                round.fixture_ids.push(fixture_id);
            }
            round.drawn = true;
        }
        domestic_cups.push(cup);
    }

    // Continental qualification: Season 1 uses reputation seeding; later
    // seasons use the previous season's Tier 1 table and continental holder.
    let tier_one_leagues: Vec<u32> = game
        .world
        .leagues
        .iter()
        .filter(|league| league.tier == 1)
        .map(|league| league.id)
        .collect();
    let qualifiers = select_continental_qualifiers(game, &tier_one_leagues);

    let group_dates = continental_group_dates(season_start_year);
    let mut continental = ContinentalCup {
        id: CONTINENTAL_CUP_ID,
        name: "Continental Cup".to_string(),
        season_start_year,
        schedule_revision: CONTINENTAL_SCHEDULE_REVISION,
        entrants: qualifiers.clone(),
        groups: Vec::new(),
        group_dates: group_dates.clone(),
        knockout: continental_knockout_dates(season_start_year)
            .into_iter()
            .map(|(stage, date)| CupRound::new(stage, date))
            .collect(),
        winner: None,
        runner_up: None,
    };
    if qualifiers.len() == 16 {
        let seed = game
            .seed
            .wrapping_mul(0x517C_C1B7_2722_0A95)
            .wrapping_add(u64::from(season_start_year) * 977);
        let groups = seed_continental_groups(game, &qualifiers, seed);
        let group_names = ["Group A", "Group B", "Group C", "Group D"];
        for (group_index, club_ids) in groups.into_iter().enumerate() {
            if club_ids.len() != 4 {
                continue;
            }
            let group_seed = seed ^ (group_index as u64 + 1).wrapping_mul(0xD6E8_FEB8_6659_FD93);
            let mut group = ContinentalGroup {
                name: group_names[group_index].to_string(),
                club_ids,
                fixture_ids: Vec::new(),
            };
            for (round_index, round) in four_team_group_rounds(&group.club_ids, group_seed)
                .into_iter()
                .enumerate()
            {
                let date = group_dates[round_index.min(group_dates.len() - 1)];
                for (home, away) in round {
                    let fixture_id = create_fixture(
                        &mut fixtures,
                        &mut next_id,
                        CONTINENTAL_CUP_ID,
                        FixtureCompetition::ContinentalCup,
                        CupStage::Group,
                        (round_index + 1) as u16,
                        date,
                        season_start_year,
                        home,
                        away,
                    );
                    group.fixture_ids.push(fixture_id);
                }
            }
            continental.groups.push(group);
        }
    }

    game.world.fixtures.extend(fixtures);
    game.cups = CupState {
        season_start_year,
        domestic: domestic_cups,
        continental: Some(continental),
    };
}

fn draw_domestic_round(game: &mut Game, cup: &mut DomesticCup, next_round_index: usize) -> bool {
    if next_round_index >= cup.rounds.len() || cup.rounds[next_round_index].drawn {
        return false;
    }
    let previous = next_round_index - 1;
    let previous_round = cup.rounds[previous].clone();
    let mut qualifiers: Vec<ClubId> = Vec::new();
    if previous_round.stage == CupStage::Preliminary {
        let preliminary_clubs: HashSet<ClubId> = previous_round
            .fixture_ids
            .iter()
            .filter_map(|fixture_id| {
                game.world
                    .fixtures
                    .iter()
                    .find(|fixture| fixture.id == *fixture_id)
            })
            .flat_map(|fixture| [fixture.home_club_id, fixture.away_club_id])
            .collect();
        for club_id in &cup.entrants {
            if !preliminary_clubs.contains(club_id) {
                qualifiers.push(*club_id);
            }
        }
        for fixture_id in &previous_round.fixture_ids {
            if let Some(winner) = fixture_winner(game, *fixture_id) {
                qualifiers.push(winner);
            }
        }
    } else {
        for fixture_id in &previous_round.fixture_ids {
            if let Some(winner) = fixture_winner(game, *fixture_id) {
                qualifiers.push(winner);
            }
        }
    }
    qualifiers.sort_unstable();
    qualifiers.dedup();
    if qualifiers.len() < 2 {
        return false;
    }
    let seed = game
        .seed
        .wrapping_mul(0xD6E8_FEB8_6659_FD93)
        .wrapping_add(u64::from(cup.season_start_year) * 313)
        .wrapping_add(u64::from(cup.id) * 53)
        .wrapping_add(next_round_index as u64 * 17);
    let pairs = pair_clubs_for_cup(game, &mut qualifiers, cup.id, cup.season_start_year, seed);
    let mut new_fixtures: Vec<Fixture> = Vec::new();
    let mut next_id = next_fixture_id(game);
    let round_date = cup.rounds[next_round_index].date;
    let stage = cup.rounds[next_round_index].stage;
    let matchday = next_round_index as u16 + 1;
    let mut fixture_ids = Vec::new();
    for (home, away) in pairs {
        let fixture_id = create_fixture(
            &mut new_fixtures,
            &mut next_id,
            cup.id,
            FixtureCompetition::DomesticCup,
            stage,
            matchday,
            round_date,
            cup.season_start_year,
            home,
            away,
        );
        fixture_ids.push(fixture_id);
    }
    game.world.fixtures.extend(new_fixtures);
    let round = &mut cup.rounds[next_round_index];
    round.fixture_ids = fixture_ids;
    round.drawn = true;
    true
}

fn draw_continental_knockout(
    game: &mut Game,
    cup: &mut ContinentalCup,
    next_round_index: usize,
    group_qualifiers: Option<Vec<ClubId>>,
) -> bool {
    if next_round_index >= cup.knockout.len() || cup.knockout[next_round_index].drawn {
        return false;
    }
    let qualifiers = if next_round_index == 0 {
        group_qualifiers.unwrap_or_default()
    } else {
        let previous = cup.knockout[next_round_index - 1].clone();
        previous
            .fixture_ids
            .iter()
            .filter_map(|fixture_id| fixture_winner(game, *fixture_id))
            .collect()
    };
    if qualifiers.len() < 2 {
        return false;
    }
    let seed = game
        .seed
        .wrapping_mul(0xA5A5_5A5A_C3C3_3C3C)
        .wrapping_add(u64::from(cup.season_start_year) * 419)
        .wrapping_add(next_round_index as u64 * 29);
    let mut qualifiers = qualifiers;
    let pairs = pair_clubs_for_cup(
        game,
        &mut qualifiers,
        CONTINENTAL_CUP_ID,
        cup.season_start_year,
        seed,
    );
    let mut new_fixtures = Vec::new();
    let mut next_id = next_fixture_id(game);
    let stage = cup.knockout[next_round_index].stage;
    let round_date = cup.knockout[next_round_index].date;
    let matchday = (8 + next_round_index) as u16;
    let mut fixture_ids = Vec::new();
    for (home, away) in pairs {
        let fixture_id = create_fixture(
            &mut new_fixtures,
            &mut next_id,
            CONTINENTAL_CUP_ID,
            FixtureCompetition::ContinentalCup,
            stage,
            matchday,
            round_date,
            cup.season_start_year,
            home,
            away,
        );
        fixture_ids.push(fixture_id);
    }
    game.world.fixtures.extend(new_fixtures);
    let round = &mut cup.knockout[next_round_index];
    round.fixture_ids = fixture_ids;
    round.drawn = true;
    true
}

fn settle_domestic_round(
    game: &mut Game,
    cup: &mut DomesticCup,
    round_index: usize,
    report: &mut DayReport,
) -> bool {
    let round = cup.rounds[round_index].clone();
    if round.completed || round.fixture_ids.is_empty() {
        return false;
    }
    if game
        .world
        .fixtures
        .iter()
        .any(|fixture| round.fixture_ids.contains(&fixture.id) && fixture.result.is_none())
    {
        return false;
    }
    let stage = round.stage;
    let prize_index = stage_index(stage, true) as u8;
    let mut winners = Vec::new();
    let mut user_prize = 0i64;
    let mut user_won = false;
    let user_club = game.user_club_id;
    for fixture_id in &round.fixture_ids {
        let Some(winner) = fixture_winner(game, *fixture_id) else {
            continue;
        };
        winners.push(winner);
        let prize = cup_prize_for_round(true, club_tier(game, winner), prize_index);
        pay_prize(game, winner, prize);
        if winner == user_club {
            user_prize = user_prize.saturating_add(prize);
            user_won = true;
        }
    }
    if stage == CupStage::Final {
        cup.winner = winners.first().copied();
        let loser = round.fixture_ids.iter().find_map(|fixture_id| {
            fixture_winner(game, *fixture_id).map(|winner| {
                let fixture = game
                    .world
                    .fixtures
                    .iter()
                    .find(|fixture| fixture.id == *fixture_id)?;
                if fixture.home_club_id == winner {
                    Some(fixture.away_club_id)
                } else {
                    Some(fixture.home_club_id)
                }
            })?
        });
        cup.runner_up = loser;
        let champion_name = cup
            .winner
            .and_then(|club_id| game.world.club(club_id))
            .map_or_else(|| "The cup winner".to_string(), |club| club.name.clone());
        if cup.winner == Some(user_club) {
            push_cup_note(
                game,
                report,
                format!("{} winners — {champion_name}!", cup.name),
                vec![
                    "The final whistle sparks celebrations around the ground.".to_string(),
                    format!("Prize money banked: £{}K.", user_prize / 1_000),
                ],
                user_club,
            );
        }
    } else if user_won {
        push_cup_note(
            game,
            report,
            format!("{} — {} progress", cup.name, stage.label()),
            vec![format!(
                "The cup run continues. Round prize money: £{}K.",
                user_prize / 1_000
            )],
            user_club,
        );
    }
    let round = &mut cup.rounds[round_index];
    round.completed = true;
    true
}

fn draw_continental_group_qualifiers(game: &Game, cup: &ContinentalCup) -> Option<Vec<ClubId>> {
    if cup.groups.len() != 4 {
        return None;
    }
    let mut qualified = Vec::new();
    for group in &cup.groups {
        let table = continental_group_table(game, cup, group);
        qualified.extend(table.into_iter().take(2).map(|row| row.club_id));
    }
    if qualified.len() == 8 {
        Some(qualified)
    } else {
        None
    }
}

fn settle_continental_round(
    game: &mut Game,
    cup: &mut ContinentalCup,
    round_index: usize,
    report: &mut DayReport,
) -> bool {
    let round = cup.knockout[round_index].clone();
    if round.completed || round.fixture_ids.is_empty() {
        return false;
    }
    if game
        .world
        .fixtures
        .iter()
        .any(|fixture| round.fixture_ids.contains(&fixture.id) && fixture.result.is_none())
    {
        return false;
    }
    let stage = round.stage;
    let prize_index = stage_index(stage, false) as u8;
    let mut winners = Vec::new();
    let user_club = game.user_club_id;
    let mut user_prize = 0i64;
    let mut user_won = false;
    for fixture_id in &round.fixture_ids {
        let Some(winner) = fixture_winner(game, *fixture_id) else {
            continue;
        };
        winners.push(winner);
        let prize = cup_prize_for_round(false, 1, prize_index);
        pay_prize(game, winner, prize);
        if winner == user_club {
            user_prize = user_prize.saturating_add(prize);
            user_won = true;
        }
    }
    if stage == CupStage::Final {
        cup.winner = winners.first().copied();
        cup.runner_up = round.fixture_ids.iter().find_map(|fixture_id| {
            let fixture = game
                .world
                .fixtures
                .iter()
                .find(|fixture| fixture.id == *fixture_id)?;
            let winner = fixture_winner(game, *fixture_id)?;
            if fixture.home_club_id == winner {
                Some(fixture.away_club_id)
            } else {
                Some(fixture.home_club_id)
            }
        });
        if let Some(winner) = cup.winner {
            let prize = cup_prize_for_round(false, 1, 3);
            pay_prize(game, winner, prize);
            if let Some(club) = game.world.clubs.iter_mut().find(|club| club.id == winner) {
                club.reputation = club.reputation.saturating_add(1).min(20);
            }
            if winner == user_club {
                let name = game
                    .world
                    .club(winner)
                    .map_or_else(|| "Your club".to_string(), |club| club.name.clone());
                push_cup_note(
                    game,
                    report,
                    format!("{} winners — {name}!", cup.name),
                    vec![
                        "Continental glory and a reputation boost.".to_string(),
                        format!("Prize money banked: £{}K.", prize / 1_000),
                    ],
                    user_club,
                );
            }
        }
    } else if user_won {
        push_cup_note(
            game,
            report,
            format!("{} — {} progress", cup.name, stage.label()),
            vec![format!(
                "Into the next round. Prize money: £{}K.",
                user_prize / 1_000
            )],
            user_club,
        );
    }
    let round = &mut cup.knockout[round_index];
    round.completed = true;
    true
}

/// Progress cup draws, prizes, and winners after a day's fixtures. Safe to call
/// every day: completed rounds settle exactly once.
pub fn progress_after_day(game: &mut Game, report: &mut DayReport) {
    if !game.cups.is_initialized() || game.cups.season_start_year != game.season_start_year {
        return;
    }
    let domestic_count = game.cups.domestic.len();
    for cup_index in 0..domestic_count {
        let mut cup = game.cups.domestic[cup_index].clone();
        loop {
            let mut changed = false;
            for round_index in 0..cup.rounds.len() {
                if settle_domestic_round(game, &mut cup, round_index, report) {
                    changed = true;
                }
                if cup.rounds[round_index].completed && round_index + 1 < cup.rounds.len() {
                    if draw_domestic_round(game, &mut cup, round_index + 1) {
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        game.cups.domestic[cup_index] = cup;
    }

    if let Some(mut continental) = game.cups.continental.clone() {
        let group_fixture_ids: Vec<FixtureId> = continental
            .groups
            .iter()
            .flat_map(|group| group.fixture_ids.iter().copied())
            .collect();
        let groups_complete = continental.groups.len() == 4
            && !group_fixture_ids.is_empty()
            && group_fixture_ids.iter().all(|fixture_id| {
                game.world
                    .fixtures
                    .iter()
                    .find(|fixture| fixture.id == *fixture_id)
                    .is_some_and(|fixture| fixture.result.is_some())
            });
        if groups_complete && !continental.knockout[0].drawn {
            if let Some(qualifiers) = draw_continental_group_qualifiers(game, &continental) {
                // Reward every club that reaches the knockout stage.
                let user_club = game.user_club_id;
                for club_id in &qualifiers {
                    let prize = cup_prize_for_round(false, 1, 0);
                    pay_prize(game, *club_id, prize);
                    if *club_id == user_club {
                        push_cup_note(
                            game,
                            report,
                            format!("{} — knockout qualification", continental.name),
                            vec![format!(
                                "Top two in the group. Qualification prize: £{}K.",
                                prize / 1_000
                            )],
                            user_club,
                        );
                    }
                }
                draw_continental_knockout(game, &mut continental, 0, Some(qualifiers));
            }
        }
        loop {
            let mut changed = false;
            for round_index in 0..continental.knockout.len() {
                if settle_continental_round(game, &mut continental, round_index, report) {
                    changed = true;
                }
                if continental.knockout[round_index].completed
                    && round_index + 1 < continental.knockout.len()
                {
                    if draw_continental_knockout(game, &mut continental, round_index + 1, None) {
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        game.cups.continental = Some(continental);
    }
}

/// Check whether a club reached the quarter-final stage of any cup this season.
pub fn reached_quarter_final(game: &Game, club_id: ClubId) -> bool {
    let Some(nation_id) = game.world.club(club_id).map(|club| club.nation_id) else {
        return false;
    };
    let check_rounds = |rounds: &[CupRound]| -> bool {
        rounds.iter().any(|round| {
            matches!(
                round.stage,
                CupStage::QuarterFinal | CupStage::SemiFinal | CupStage::Final
            ) && round.fixture_ids.iter().any(|fixture_id| {
                game.world
                    .fixtures
                    .iter()
                    .find(|fixture| fixture.id == *fixture_id)
                    .is_some_and(|fixture| {
                        fixture.home_club_id == club_id || fixture.away_club_id == club_id
                    })
            })
        })
    };
    if let Some(cup) = game.cups.domestic_for_nation(nation_id) {
        if check_rounds(&cup.rounds) {
            return true;
        }
    }
    game.cups
        .continental
        .as_ref()
        .is_some_and(|cup| check_rounds(&cup.knockout))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewGameConfig, SeasonEconomyReport};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn domestic_cup_has_forty_clubs_and_six_rounds() {
        let game = game();
        assert_eq!(game.cups.domestic.len(), 3);
        let names: Vec<&str> = game.cups.domestic.iter().map(|c| c.name.as_str()).collect();
        assert!(names.contains(&"Albion Cup"));
        assert!(names.contains(&"Copa de Esperia"));
        assert!(names.contains(&"Norrlandscupen"));
        for cup in &game.cups.domestic {
            assert_eq!(cup.entrants.len(), 40);
            assert_eq!(cup.rounds.len(), 6);
            assert_eq!(cup.rounds[0].stage, CupStage::Preliminary);
            assert_eq!(cup.rounds[0].fixture_ids.len(), 8);
            assert_eq!(cup.rounds[5].stage, CupStage::Final);
        }
    }

    #[test]
    fn continental_cup_has_groups_and_knockout_slots() {
        let game = game();
        let cup = game.cups.continental.as_ref().expect("continental cup");
        assert_eq!(cup.entrants.len(), 16);
        assert_eq!(cup.groups.len(), 4);
        for group in &cup.groups {
            assert_eq!(group.club_ids.len(), 4);
            assert_eq!(group.fixture_ids.len(), 12);
        }
        let mut all_clubs: Vec<ClubId> = cup
            .groups
            .iter()
            .flat_map(|group| group.club_ids.iter().copied())
            .collect();
        all_clubs.sort_unstable();
        all_clubs.dedup();
        assert_eq!(all_clubs.len(), 16);
        assert_eq!(cup.knockout.len(), 3);
        assert_eq!(cup.knockout[0].stage, CupStage::QuarterFinal);
    }

    #[test]
    fn continental_groups_separate_nations_where_possible() {
        let game = game();
        let cup = game.cups.continental.as_ref().expect("continental cup");
        for group in &cup.groups {
            let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
            for club_id in &group.club_ids {
                let nation = game.world.club(*club_id).expect("club").nation_id;
                *counts.entry(nation).or_default() += 1;
            }
            assert!(
                counts.values().all(|count| *count <= 2),
                "group {} stacks one nation: {counts:?}",
                group.name
            );
        }
    }

    #[test]
    fn continental_group_fixtures_alternate_every_club() {
        let game = game();
        let cup = game.cups.continental.as_ref().expect("continental cup");
        for group in &cup.groups {
            let mut venues: BTreeMap<ClubId, Vec<char>> = group
                .club_ids
                .iter()
                .map(|club_id| (*club_id, Vec::new()))
                .collect();
            let mut fixtures: Vec<&Fixture> = game
                .world
                .fixtures
                .iter()
                .filter(|fixture| group.fixture_ids.contains(&fixture.id))
                .collect();
            fixtures.sort_by_key(|fixture| (fixture.date, fixture.id));
            assert_eq!(fixtures.len(), 12);
            for fixture in fixtures {
                venues
                    .get_mut(&fixture.home_club_id)
                    .expect("home club")
                    .push('H');
                venues
                    .get_mut(&fixture.away_club_id)
                    .expect("away club")
                    .push('A');
            }
            for sequence in venues.values() {
                assert_eq!(sequence.len(), 6);
                assert_eq!(sequence.iter().filter(|venue| **venue == 'H').count(), 3);
                assert_eq!(sequence.iter().filter(|venue| **venue == 'A').count(), 3);
                assert!(
                    sequence.windows(2).all(|pair| pair[0] != pair[1]),
                    "club has consecutive same-venue games: {sequence:?}"
                );
            }
        }
    }

    #[test]
    fn continental_qualifiers_include_top_five_and_best_sixth_or_holder() {
        let mut game = game();
        let league_ids: Vec<u32> = game
            .world
            .leagues
            .iter()
            .filter(|league| league.tier == 1)
            .map(|league| league.id)
            .collect();
        let qualifiers = select_continental_qualifiers(&game, &league_ids);
        assert_eq!(qualifiers.len(), 16);
        // Season 1 has no holder, so the extra berth is the best sixth-place
        // reputation side from the three Tier 1 leagues.
        for league_id in &league_ids {
            let mut clubs: Vec<Club> = game.world.clubs_in_league(*league_id).cloned().collect();
            clubs.sort_by(|first, second| {
                second
                    .reputation
                    .cmp(&first.reputation)
                    .then_with(|| first.id.cmp(&second.id))
            });
            for club in clubs.iter().take(5) {
                assert!(qualifiers.contains(&club.id));
            }
        }
        let holder = game
            .world
            .clubs
            .iter()
            .find(|club| !qualifiers.contains(&club.id))
            .expect("club outside qualifiers")
            .id;
        let mut cup = game.cups.continental.clone().expect("continental");
        cup.winner = Some(holder);
        game.cups.continental = Some(cup);
        let with_holder = select_continental_qualifiers(&game, &league_ids);
        assert_eq!(with_holder.len(), 16);
        assert!(with_holder.contains(&holder));
    }

    #[test]
    fn legacy_twelve_club_cup_regenerates_only_before_any_cup_match() {
        let mut pre_season = game();
        if let Some(cup) = pre_season.cups.continental.as_mut() {
            cup.entrants.truncate(12);
        }
        ensure_current_season(&mut pre_season);
        let cup = pre_season.cups.continental.as_ref().expect("continental");
        assert_eq!(cup.entrants.len(), 16);
        assert_eq!(cup.schedule_revision, CONTINENTAL_SCHEDULE_REVISION);
        assert!(cup.groups.iter().all(|group| group.club_ids.len() == 4));

        // A pre-season 16-club draw from an older scheduling revision also
        // redraws once; an in-progress season keeps it until rollover.
        let mut outdated = game();
        if let Some(cup) = outdated.cups.continental.as_mut() {
            cup.schedule_revision = 0;
        }
        ensure_current_season(&mut outdated);
        assert_eq!(
            outdated
                .cups
                .continental
                .as_ref()
                .expect("continental")
                .schedule_revision,
            CONTINENTAL_SCHEDULE_REVISION
        );

        let mut in_progress = game();
        if let Some(cup) = in_progress.cups.continental.as_mut() {
            cup.entrants.truncate(12);
        }
        in_progress.date = GameDate::new(2025, 9, 20).expect("date");
        ensure_current_season(&mut in_progress);
        let cup = in_progress.cups.continental.as_ref().expect("continental");
        assert_eq!(
            cup.entrants.len(),
            12,
            "mid-season 12-club cup stays intact"
        );
    }

    #[test]
    fn pnl_report_round_trips_breakdown() {
        let report = SeasonEconomyReport {
            season_label: "2025/26".to_string(),
            season_start_year: 2025,
            clubs: 120,
            transfers: 0,
            transfers_per_club: 0.0,
            paid_transfers: 0,
            free_signings: 0,
            listed_players: 0,
            listed_moved: 0,
            listed_move_percent: 0.0,
            median_fee: 0,
            p90_fee: 0,
            record_fee: 0,
            median_fee_value_ratio: 0.0,
            p90_fee_value_ratio: 0.0,
            total_spend: 0,
            total_cash: 0,
            spend_to_cash_percent: 0.0,
            balance_min: 0,
            balance_median: 0,
            balance_max: 0,
            tier_balances: Vec::new(),
            negative_clubs: 0,
            wage_utilisation_percent: 0.0,
            squad_min: 0,
            squad_average: 0.0,
            squad_max: 0,
            clubs_under_two_gks: 0,
            clubs_over_four_gks: 0,
            clubs_without_defenders: 0,
            clubs_without_midfielders: 0,
            clubs_without_forwards: 0,
            average_age: 0.0,
            age_21_and_under_percent: 0.0,
            age_22_to_29_percent: 0.0,
            age_30_plus_percent: 0.0,
            tier_moves_up: 0,
            tier_moves_same: 0,
            tier_moves_down: 0,
            ping_pong_transfers: 0,
            top_deals: Vec::new(),
            facility_investment: 0,
            facility_upkeep: 0,
            staff_wage_bill: 0,
            staff_count: 0,
            academy_players: 0,
            average_senior_ability: 0.0,
            max_senior_ability: 0,
            pnl_breakdown: Vec::new(),
        };
        let json = serde_json::to_string(&report).expect("serialize");
        let back: SeasonEconomyReport = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, report);
    }
    fn set_result(game: &mut Game, fixture_id: FixtureId, home_goals: u8, away_goals: u8) {
        if let Some(fixture) = game.world.fixtures.iter_mut().find(|f| f.id == fixture_id) {
            fixture.result = Some(crate::MatchResult {
                home_goals,
                away_goals,
            });
        }
    }

    #[test]
    fn domestic_and_continental_cups_progress_to_winners() {
        let mut game = game();
        let user = game.user_club_id;

        // Domestic preliminary -> Round of 32.
        let cup_id = game.cups.domestic[0].id;
        let prelim_ids = game.cups.domestic[0].rounds[0].fixture_ids.clone();
        for (index, fixture_id) in prelim_ids.iter().enumerate() {
            set_result(&mut game, *fixture_id, 2, 0 + (index % 2) as u8);
            if index % 2 == 1 {
                // Ensure a decisive score even on the odd pattern.
                set_result(&mut game, *fixture_id, 2, 0);
            }
        }
        let mut report = DayReport::new(game.date, game.date);
        progress_after_day(&mut game, &mut report);
        let cup = game
            .cups
            .domestic
            .iter()
            .find(|c| c.id == cup_id)
            .expect("cup");
        assert!(cup.rounds[0].completed);
        assert!(cup.rounds[1].drawn);
        assert_eq!(cup.rounds[1].fixture_ids.len(), 16);

        // Play every remaining domestic round with decisive home wins.
        for round_index in 1..6 {
            let ids = game.cups.domestic[0].rounds[round_index]
                .fixture_ids
                .clone();
            assert!(!ids.is_empty(), "round {round_index} should be drawn");
            for fixture_id in &ids {
                set_result(&mut game, *fixture_id, 3, 1);
            }
            let mut report = DayReport::new(game.date, game.date);
            progress_after_day(&mut game, &mut report);
        }
        let cup = game.cups.domestic.iter().find(|c| c.id == cup_id).unwrap();
        assert!(cup.winner.is_some());
        assert!(cup.runner_up.is_some());
        assert_eq!(cup.rounds[5].fixture_ids.len(), 1);

        // Continental groups -> quarter-finals -> final.
        let group_fixture_ids: Vec<FixtureId> = game
            .cups
            .continental
            .as_ref()
            .expect("continental")
            .groups
            .iter()
            .flat_map(|group| group.fixture_ids.iter().copied())
            .collect();
        for (index, fixture_id) in group_fixture_ids.iter().enumerate() {
            set_result(&mut game, *fixture_id, 2, (index % 2) as u8);
        }
        let mut report = DayReport::new(game.date, game.date);
        progress_after_day(&mut game, &mut report);
        let continental = game.cups.continental.as_ref().expect("continental");
        assert!(continental.knockout[0].drawn);
        assert_eq!(continental.knockout[0].fixture_ids.len(), 4);
        for round_index in 0..3 {
            let ids = game.cups.continental.as_ref().unwrap().knockout[round_index]
                .fixture_ids
                .clone();
            for fixture_id in &ids {
                set_result(&mut game, *fixture_id, 1, 0);
            }
            let mut report = DayReport::new(game.date, game.date);
            progress_after_day(&mut game, &mut report);
        }
        let continental = game.cups.continental.as_ref().unwrap();
        assert!(continental.winner.is_some());
        assert!(continental.runner_up.is_some());
        assert_eq!(continental.knockout[2].fixture_ids.len(), 1);
        let _ = user;
    }
}
