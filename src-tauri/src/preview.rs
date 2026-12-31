//! Derived presentation data for the club picker, command palette, division
//! leaders, and season cash-flow summary.
//!
//! Everything here is read-only. The simulation state is never mutated, and the
//! money figures are clearly labelled estimates on the frontend.

use std::collections::HashMap;

use db::WorldPackFiles;
use serde::{Deserialize, Serialize};
use sim_core::{
    BadgeMotif, BadgePattern, BadgeShape, Club, ClubColors, ClubVisualIdentity, Color, Game,
    KitPattern, MatchPlayer, MatchTeam, Player, Position, PositionGroup, TeamSide,
};
use specta::Type;

use crate::career_dto;
use crate::live_dto;
use crate::visual_dto::{
    BadgeMotifView, BadgePatternView, BadgeShapeView, ClubVisualView, KitPatternView,
};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchPreviewPlayerView {
    pub id: u32,
    pub name: String,
    pub position: String,
    pub position_group: String,
    /// Kick-off condition, 0-100.
    pub condition: u8,
    /// 1-20, with 10 neutral.
    pub form: u8,
    /// 1-20, with 10 neutral.
    pub morale: u8,
    /// Position-weighted ability on the 1-200 editor scale.
    pub current_ability: u8,
    pub injured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchPreviewSideView {
    pub club_id: u32,
    pub name: String,
    pub short_name: String,
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub home_kit_pattern: KitPatternView,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_kit_pattern: KitPatternView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
    pub league_position: Option<u16>,
    pub form: Vec<String>,
    pub formation: String,
    pub mentality: String,
    pub passing: String,
    pub pressing: String,
    #[serde(default = "default_marking_code")]
    pub marking: String,
    pub manager: Option<crate::living_dto::ManagerBriefView>,
    pub xi: Vec<MatchPreviewPlayerView>,
    pub bench: Vec<MatchPreviewPlayerView>,
}

fn default_marking_code() -> String {
    "mixed".to_string()
}

/// One contextual stake pill shown on the pre-match header.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchStakeView {
    pub kind: String,
    pub label: String,
    pub note: String,
}

/// Everything the pre-match screen needs without creating a live session.
/// One pre-match threat or exploitable weakness read for the opponent.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct EnemyIntentView {
    pub kind: String,
    pub title: String,
    pub tone: String,
    pub note: String,
}

impl From<sim_core::EnemyIntent> for EnemyIntentView {
    fn from(intent: sim_core::EnemyIntent) -> Self {
        Self {
            kind: intent.kind,
            title: intent.title,
            tone: intent.tone.code().to_string(),
            note: intent.note,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchPreviewView {
    pub fixture_id: u32,
    pub league_name: String,
    pub matchday: u16,
    pub date_iso: String,
    pub venue: String,
    /// `home` or `away` for the manager's club.
    pub user_side: String,
    /// `derby` or `rivalry` when the two clubs are seeded rivals.
    #[serde(default)]
    pub rivalry_kind: Option<String>,
    /// Contextual stakes in priority order; the UI shows at most two pills.
    #[serde(default)]
    pub stakes: Vec<MatchStakeView>,
    pub home: MatchPreviewSideView,
    pub away: MatchPreviewSideView,
    /// 2–3 deterministic tactical threat/weakness badges for the opponent.
    #[serde(default)]
    pub enemy_intent: Vec<EnemyIntentView>,
}

fn preview_player(game: &Game, player: &MatchPlayer) -> MatchPreviewPlayerView {
    MatchPreviewPlayerView {
        id: player.id,
        name: player.name.clone(),
        position: player.position.code().to_string(),
        position_group: position_group_code(player.position).to_string(),
        condition: player.fitness,
        form: player.form,
        morale: player.morale,
        current_ability: player.attributes.position_ability(player.position),
        injured: game.is_injured(player.id),
    }
}

fn preview_xi(game: &Game, team: &MatchTeam) -> Vec<MatchPreviewPlayerView> {
    team.starters
        .iter()
        .filter_map(|player_id| team.player(*player_id))
        .map(|player| preview_player(game, player))
        .collect()
}

fn preview_bench(game: &Game, team: &MatchTeam) -> Vec<MatchPreviewPlayerView> {
    let starters: std::collections::HashSet<u32> = team.starters.iter().copied().collect();
    team.players
        .iter()
        .filter(|player| !starters.contains(&player.id))
        .map(|player| preview_player(game, player))
        .collect()
}

fn preview_side(
    game: &Game,
    team: &MatchTeam,
    short_name: &str,
    league_id: u32,
    date: sim_core::GameDate,
    primary: &str,
    secondary: &str,
) -> MatchPreviewSideView {
    let position = game
        .league_table(league_id)
        .and_then(|table| table.position_of(team.club_id));
    let tactics = live_dto::tactics_view(team.tactics);
    let visual = game
        .world
        .club(team.club_id)
        .map(ClubVisualView::from)
        .unwrap_or_else(|| {
            let primary = Color::from_hex(primary).unwrap_or(Color::rgb(51, 65, 85));
            let secondary = Color::from_hex(secondary).unwrap_or(Color::rgb(15, 23, 42));
            let colors = ClubColors { primary, secondary };
            ClubVisualView::from_parts(
                primary,
                secondary,
                sim_core::derive_club_visual_identity_with_name(team.club_id, colors, &team.name),
            )
        });
    MatchPreviewSideView {
        club_id: team.club_id,
        name: team.name.clone(),
        short_name: short_name.to_string(),
        primary_color: visual.primary_color,
        secondary_color: visual.secondary_color,
        badge_shape: visual.badge_shape,
        badge_pattern: visual.badge_pattern,
        badge_motif: visual.badge_motif,
        home_kit_pattern: visual.home_kit_pattern,
        away_primary_color: visual.away_primary_color,
        away_secondary_color: visual.away_secondary_color,
        away_kit_pattern: visual.away_kit_pattern,
        badge_established: visual.badge_established,
        badge_text: visual.badge_text,
        league_position: position,
        form: if league_id == 0 {
            Vec::new()
        } else {
            career_dto::form_for(game, team.club_id, league_id, date)
        },
        formation: tactics.formation,
        mentality: tactics.mentality,
        passing: tactics.passing,
        pressing: tactics.pressing,
        marking: tactics.marking,
        manager: game
            .ai_manager_for_club(team.club_id)
            .map(|manager| crate::living_dto::manager_brief_view(game, manager)),
        xi: preview_xi(game, team),
        bench: preview_bench(game, team),
    }
}

/// Build the pre-match header and projected XIs for the user's pending fixture.
///
/// Uses the same team-sheet builder as the live session, so the projected XI is
/// exactly the eleven that will walk out. Nothing is committed and no RNG is
/// consumed.
pub fn match_preview(game: &Game, fixture_id: u32) -> Result<MatchPreviewView, String> {
    let setup = game
        .live_match_setup(fixture_id)
        .map_err(|error| error.to_string())?;
    let league_name = setup.league_name.clone();
    let home = preview_side(
        game,
        &setup.config.home,
        &setup.home_short,
        setup.league_id,
        setup.date,
        &setup.home_primary,
        &setup.home_secondary,
    );
    let away = preview_side(
        game,
        &setup.config.away,
        &setup.away_short,
        setup.league_id,
        setup.date,
        &setup.away_primary,
        &setup.away_secondary,
    );
    let stakes = game
        .world
        .fixtures
        .iter()
        .find(|fixture| fixture.id == fixture_id)
        .map(|fixture| {
            sim_core::club_memory::match_stakes(game, fixture)
                .into_iter()
                .map(|stake| MatchStakeView {
                    kind: stake.kind.code().to_string(),
                    label: stake.label,
                    note: stake.note,
                })
                .collect()
        })
        .unwrap_or_default();
    let (opponent_club_id, opponent_team) = match setup.user_side {
        TeamSide::Home => (setup.away_club_id, &setup.config.away),
        TeamSide::Away => (setup.home_club_id, &setup.config.home),
    };
    let projected_xi: Vec<sim_core::MatchPlayer> = opponent_team
        .starters
        .iter()
        .filter_map(|player_id| opponent_team.player(*player_id).cloned())
        .collect();
    let enemy_intent = game
        .world
        .club(opponent_club_id)
        .map(|club| {
            sim_core::analyze_enemy_intent_with_goals(
                club,
                &projected_xi,
                &opponent_team.tactics,
                |player_id| {
                    game.player_stats
                        .get(&player_id)
                        .map_or(0, |stats| stats.goals)
                },
            )
            .into_iter()
            .map(EnemyIntentView::from)
            .collect()
        })
        .unwrap_or_default();
    Ok(MatchPreviewView {
        fixture_id: setup.fixture_id,
        league_name,
        matchday: setup.matchday,
        date_iso: setup.date.to_iso(),
        venue: setup.venue_name,
        user_side: match setup.user_side {
            TeamSide::Home => "home",
            TeamSide::Away => "away",
        }
        .to_string(),
        rivalry_kind: setup.rivalry_kind.map(|kind| kind.code().to_string()),
        stakes,
        home,
        away,
        enemy_intent,
    })
}

use crate::game_dto::{
    ClubFinanceSummaryView, ClubOptionView, ClubPreviewPlayerView, FinanceLineView,
    LeagueLeaderView, LeagueLeadersView, MonthlyAwardsView, NationOptionView, SponsorContractView,
    SponsorOfferView, SponsorProgressView, TicketPolicyImpactView, WorldOptionsView,
    WorldSearchResultView,
};

fn position_group_code(position: Position) -> &'static str {
    match position.group() {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    }
}

fn pack_position(value: &str) -> Position {
    let canonical = value.to_ascii_lowercase();
    match canonical.as_str() {
        "goalkeeper" | "gk" => Position::Goalkeeper,
        "centre_back" | "centre-back" | "dc" => Position::CentreBack,
        "left_back" | "left-back" | "dl" => Position::LeftBack,
        "right_back" | "right-back" | "dr" => Position::RightBack,
        "defensive_midfielder" | "defensive-midfielder" | "dm" => Position::DefensiveMidfielder,
        "centre_midfielder" | "centre-midfielder" | "mc" => Position::CentreMidfielder,
        "attacking_midfielder" | "attacking-midfielder" | "am" => Position::AttackingMidfielder,
        "left_wing" | "left-wing" | "aml" => Position::LeftWing,
        "right_wing" | "right-wing" | "amr" => Position::RightWing,
        _ => Position::Striker,
    }
}

/// A plain-English board target for the club picker. It is presentation copy,
/// not a stored simulation rule.
pub fn board_expectation(reputation: u8, league_average: f32) -> &'static str {
    let reputation = f32::from(reputation);
    if reputation >= league_average + 3.0 {
        "Challenge at the top"
    } else if reputation >= league_average + 1.0 {
        "Push for the top half"
    } else if reputation >= league_average - 1.0 {
        "Establish mid-table"
    } else {
        "Battle for survival"
    }
}

fn league_averages(clubs: impl Iterator<Item = (u32, u8)>) -> HashMap<u32, f32> {
    let mut totals: HashMap<u32, (f32, u32)> = HashMap::new();
    for (league_id, reputation) in clubs {
        let entry = totals.entry(league_id).or_insert((0.0, 0));
        entry.0 += f32::from(reputation);
        entry.1 += 1;
    }
    totals
        .into_iter()
        .map(|(league_id, (total, count))| {
            (
                league_id,
                if count == 0 {
                    0.0
                } else {
                    total / count as f32
                },
            )
        })
        .collect()
}

fn world_top_players(game: &Game, club_id: u32) -> Vec<ClubPreviewPlayerView> {
    let mut players: Vec<&Player> = game.world.senior_players_of_club(club_id).collect();
    players.sort_by(|first, second| {
        second
            .hidden
            .current_ability
            .cmp(&first.hidden.current_ability)
            .then_with(|| first.name.cmp(&second.name))
    });
    players
        .into_iter()
        .take(3)
        .map(|player| ClubPreviewPlayerView {
            id: player.id,
            name: player.name.clone(),
            position: player.position.code().to_string(),
            position_group: position_group_code(player.position).to_string(),
            current_ability: player.hidden.current_ability,
        })
        .collect()
}

/// All selector clubs for the live world, enriched with picker preview data.
pub fn world_club_options(game: &Game) -> Vec<ClubOptionView> {
    let averages = league_averages(
        game.world
            .clubs
            .iter()
            .map(|club| (club.league_id, club.reputation)),
    );
    let mut options: Vec<ClubOptionView> = game
        .world
        .clubs
        .iter()
        .map(|club| {
            let league_name = game
                .world
                .league(club.league_id)
                .map_or_else(|| "League".to_string(), |league| league.name.clone());
            let nation = game
                .world
                .nation(club.nation_id)
                .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone());
            ClubOptionView {
                id: club.id,
                name: club.name.clone(),
                short_name: club.short_name.clone(),
                league_id: club.league_id,
                league_name,
                nation,
                reputation: club.reputation,
                primary_color: club.colors.primary.to_hex(),
                secondary_color: club.colors.secondary.to_hex(),
                badge_shape: club.badge_shape.into(),
                badge_pattern: club.badge_pattern.into(),
                badge_motif: club.badge_motif.into(),
                home_kit_pattern: club.home_kit_pattern.into(),
                away_primary_color: club.away_primary_color.to_hex(),
                away_secondary_color: club.away_secondary_color.to_hex(),
                away_kit_pattern: club.away_kit_pattern.into(),
                badge_established: club.badge_established,
                badge_text: club.badge_text.clone(),
                stadium_name: club.stadium.name.clone(),
                stadium_capacity: club.stadium.capacity,
                balance: club.balance,
                wage_budget: club.wage_budget,
                board_expectation: board_expectation(
                    club.reputation,
                    averages.get(&club.league_id).copied().unwrap_or(10.0),
                )
                .to_string(),
                top_players: world_top_players(game, club.id),
            }
        })
        .collect();
    options.sort_by(|first, second| {
        first
            .nation
            .cmp(&second.nation)
            .then_with(|| first.league_name.cmp(&second.league_name))
            .then_with(|| second.reputation.cmp(&first.reputation))
            .then_with(|| first.name.cmp(&second.name))
    });
    options
}

fn pack_player_score(position: Position, attributes: &db::PackAttributes) -> u8 {
    let values = match position.group() {
        PositionGroup::Goalkeeper => [
            attributes.goalkeeping,
            attributes.decisions,
            attributes.composure,
            attributes.strength,
            attributes.leadership,
        ],
        PositionGroup::Defence => [
            attributes.tackling,
            attributes.marking,
            attributes.strength,
            attributes.decisions,
            attributes.pace,
        ],
        PositionGroup::Midfield => [
            attributes.passing,
            attributes.vision,
            attributes.stamina,
            attributes.decisions,
            attributes.dribbling,
        ],
        PositionGroup::Attack => [
            attributes.finishing,
            attributes.dribbling,
            attributes.pace,
            attributes.composure,
            attributes.crossing,
        ],
    };
    let total: i64 = values.iter().sum();
    u8::try_from((total / values.len() as i64).clamp(1, 20)).unwrap_or(1)
}

/// Selector clubs for a world pack that has not been imported yet. Numeric ids
/// match the importer's file-order mapping so profile links work immediately.
pub fn pack_club_options(pack: &WorldPackFiles) -> Vec<ClubOptionView> {
    let nation_names: HashMap<&str, &str> = pack
        .nations
        .iter()
        .map(|nation| (nation.id.as_str(), nation.name.as_str()))
        .collect();
    let league_names: HashMap<&str, &str> = pack
        .leagues
        .iter()
        .map(|league| (league.id.as_str(), league.name.as_str()))
        .collect();
    let league_ids: HashMap<&str, u32> = pack
        .leagues
        .iter()
        .enumerate()
        .map(|(index, league)| {
            (
                league.id.as_str(),
                u32::try_from(index + 1).unwrap_or(u32::MAX),
            )
        })
        .collect();
    let averages = league_averages(pack.clubs.iter().filter_map(|club| {
        let league_id = league_ids.get(club.league_id.as_str()).copied()?;
        Some((
            league_id,
            u8::try_from(club.reputation).unwrap_or(1).clamp(1, 20),
        ))
    }));

    type TopClubEntry = (u8, u32, String, String, String);
    let mut top_by_club: HashMap<&str, Vec<TopClubEntry>> = HashMap::new();
    for (index, player) in pack.players.iter().enumerate() {
        let Some(club_id) = player.club_id.as_deref() else {
            continue;
        };
        let position = pack_position(&player.position);
        let score = pack_player_score(position, &player.attributes);
        top_by_club.entry(club_id).or_default().push((
            score,
            u32::try_from(index + 1).unwrap_or(u32::MAX),
            player.name.clone(),
            position.code().to_string(),
            position_group_code(position).to_string(),
        ));
    }

    let mut options: Vec<ClubOptionView> = pack
        .clubs
        .iter()
        .enumerate()
        .map(|(index, club)| {
            let mut top = top_by_club.remove(club.id.as_str()).unwrap_or_default();
            top.sort_by(|first, second| {
                second.0.cmp(&first.0).then_with(|| first.2.cmp(&second.2))
            });
            let top_players = top
                .into_iter()
                .take(3)
                .map(
                    |(score, id, name, position, position_group)| ClubPreviewPlayerView {
                        id,
                        name,
                        position,
                        position_group,
                        current_ability: score,
                    },
                )
                .collect();
            let reputation = u8::try_from(club.reputation).unwrap_or(1).clamp(1, 20);
            let club_id = u32::try_from(index + 1).unwrap_or(u32::MAX);
            let visual = pack_club_visual(club, club_id);
            ClubOptionView {
                id: club_id,
                name: club.name.clone(),
                short_name: club.short_name.clone(),
                league_id: league_ids
                    .get(club.league_id.as_str())
                    .copied()
                    .unwrap_or(0),
                league_name: league_names
                    .get(club.league_id.as_str())
                    .copied()
                    .unwrap_or("League")
                    .to_string(),
                nation: nation_names
                    .get(club.nation_id.as_str())
                    .copied()
                    .unwrap_or("Unknown")
                    .to_string(),
                reputation,
                primary_color: visual.primary_color,
                secondary_color: visual.secondary_color,
                badge_shape: visual.badge_shape,
                badge_pattern: visual.badge_pattern,
                badge_motif: visual.badge_motif,
                home_kit_pattern: visual.home_kit_pattern,
                away_primary_color: visual.away_primary_color,
                away_secondary_color: visual.away_secondary_color,
                away_kit_pattern: visual.away_kit_pattern,
                badge_established: visual.badge_established,
                badge_text: visual.badge_text,
                stadium_name: club.stadium.name.clone(),
                stadium_capacity: u32::try_from(club.stadium.capacity).unwrap_or(0),
                balance: club.balance,
                wage_budget: u32::try_from(club.wage_budget).unwrap_or(0),
                board_expectation: board_expectation(
                    reputation,
                    averages
                        .get(&index_league_id(&league_ids, club.league_id.as_str()))
                        .copied()
                        .unwrap_or(10.0),
                )
                .to_string(),
                top_players,
            }
        })
        .collect();
    options.sort_by(|first, second| {
        first
            .nation
            .cmp(&second.nation)
            .then_with(|| first.league_name.cmp(&second.league_name))
            .then_with(|| second.reputation.cmp(&first.reputation))
            .then_with(|| first.name.cmp(&second.name))
    });
    options
}

fn pack_club_visual(club: &db::PackClub, club_id: u32) -> ClubVisualView {
    let primary = Color::from_hex(&club.colors.primary).unwrap_or(Color::rgb(51, 65, 85));
    let secondary = Color::from_hex(&club.colors.secondary).unwrap_or(Color::rgb(15, 23, 42));
    let colors = ClubColors { primary, secondary };
    let seeded = sim_core::derive_club_visual_identity_with_name(club_id, colors, &club.name);
    let visual = ClubVisualIdentity {
        badge_shape: club
            .badge_shape
            .as_deref()
            .and_then(BadgeShape::from_code)
            .unwrap_or(seeded.badge_shape),
        badge_pattern: club
            .badge_pattern
            .as_deref()
            .and_then(BadgePattern::from_code)
            .unwrap_or(seeded.badge_pattern),
        badge_motif: club
            .badge_motif
            .as_deref()
            .and_then(BadgeMotif::from_code)
            .unwrap_or(seeded.badge_motif),
        home_kit_pattern: club
            .home_kit_pattern
            .as_deref()
            .and_then(KitPattern::from_code)
            .unwrap_or(seeded.home_kit_pattern),
        away_primary_color: club
            .away_primary_color
            .as_deref()
            .and_then(Color::from_hex)
            .unwrap_or(seeded.away_primary_color),
        away_secondary_color: club
            .away_secondary_color
            .as_deref()
            .and_then(Color::from_hex)
            .unwrap_or(seeded.away_secondary_color),
        away_kit_pattern: club
            .away_kit_pattern
            .as_deref()
            .and_then(KitPattern::from_code)
            .unwrap_or(seeded.away_kit_pattern),
        badge_established: club
            .badge_established
            .and_then(|year| u16::try_from(year).ok())
            .or(seeded.badge_established),
        badge_text: club.badge_text.clone().or(seeded.badge_text),
    };
    ClubVisualView::from_parts(primary, secondary, visual)
}

fn index_league_id(league_ids: &HashMap<&str, u32>, slug: &str) -> u32 {
    league_ids.get(slug).copied().unwrap_or(0)
}

/// Club and nation selectors for the live world.
pub fn world_options(game: &Game) -> WorldOptionsView {
    let clubs = world_club_options(game);
    let mut nations: Vec<NationOptionView> = game
        .world
        .nations
        .iter()
        .map(|nation| NationOptionView {
            id: nation.id,
            name: nation.name.clone(),
            code: nation.code.clone(),
        })
        .collect();
    nations.sort_by(|first, second| first.name.cmp(&second.name));
    WorldOptionsView { nations, clubs }
}

/// Fast name search used by the global command palette. Results are sectioned
/// by entity kind but ranked globally so a prefix match always wins.
pub fn search_world(game: &Game, query: &str, limit: u32) -> Vec<WorldSearchResultView> {
    let needle = query.trim().to_ascii_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }
    let limit = limit.clamp(1, 50) as usize;
    let mut results: Vec<(u8, WorldSearchResultView)> = Vec::new();

    for player in &game.world.players {
        if results.len() > 400 {
            break;
        }
        let club_name = player
            .club_id
            .and_then(|club_id| game.world.club(club_id))
            .map_or_else(|| "Free agent".to_string(), |club| club.name.clone());
        let haystack = format!("{} {} {}", player.name, club_name, player.position.code());
        let haystack = haystack.to_ascii_lowercase();
        if !haystack.contains(&needle) {
            continue;
        }
        let score = if player.name.to_ascii_lowercase().starts_with(&needle) {
            0
        } else if club_name.to_ascii_lowercase().starts_with(&needle) {
            1
        } else {
            2
        };
        results.push((
            score,
            WorldSearchResultView {
                kind: "player".to_string(),
                id: player.id,
                label: player.name.clone(),
                sublabel: format!("{} · {}", club_name, player.position.code()),
                badge: player.position.code().to_string(),
            },
        ));
    }

    for club in &game.world.clubs {
        let league_name = game
            .world
            .league(club.league_id)
            .map_or_else(|| "League".to_string(), |league| league.name.clone());
        let haystack =
            format!("{} {} {}", club.name, club.short_name, league_name).to_ascii_lowercase();
        if !haystack.contains(&needle) {
            continue;
        }
        let score = if club.name.to_ascii_lowercase().starts_with(&needle) {
            0
        } else if club.short_name.to_ascii_lowercase().starts_with(&needle) {
            1
        } else {
            2
        };
        results.push((
            score,
            WorldSearchResultView {
                kind: "club".to_string(),
                id: club.id,
                label: club.name.clone(),
                sublabel: league_name,
                badge: club.short_name.clone(),
            },
        ));
    }

    for league in &game.world.leagues {
        let nation = game
            .world
            .nation(league.nation_id)
            .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone());
        let haystack = format!("{} {}", league.name, nation).to_ascii_lowercase();
        if !haystack.contains(&needle) {
            continue;
        }
        let score = if league.name.to_ascii_lowercase().starts_with(&needle) {
            0
        } else {
            2
        };
        results.push((
            score,
            WorldSearchResultView {
                kind: "league".to_string(),
                id: league.id,
                label: league.name.clone(),
                sublabel: nation,
                badge: format!("T{}", league.tier),
            },
        ));
    }

    results.sort_by(|first, second| {
        first
            .0
            .cmp(&second.0)
            .then_with(|| first.1.kind.cmp(&second.1.kind))
            .then_with(|| first.1.label.cmp(&second.1.label))
    });
    results
        .into_iter()
        .take(limit)
        .map(|(_, result)| result)
        .collect()
}

fn leader_from_stats(
    game: &Game,
    stats: &sim_core::PlayerSeasonStats,
    value: f64,
    secondary: String,
) -> Option<LeagueLeaderView> {
    let player = game.world.player(stats.player_id)?;
    let club = player
        .club_id
        .and_then(|club_id| game.world.club(club_id))?;
    Some(LeagueLeaderView {
        player_id: player.id,
        player_name: player.name.clone(),
        club_id: club.id,
        club_name: club.name.clone(),
        position: player.position.code().to_string(),
        position_group: position_group_code(player.position).to_string(),
        value,
        secondary,
    })
}

/// Top scorers, assisters, and rated players for one division.
pub fn league_leaders(game: &Game, league_id: u32, limit: u32) -> Option<LeagueLeadersView> {
    let league = game.world.league(league_id)?;
    let limit = limit.clamp(1, 10) as usize;
    let league_name = league.name.clone();
    let season_label = game.season_label();
    let mut scorers: Vec<LeagueLeaderView> = Vec::new();
    let mut assists: Vec<LeagueLeaderView> = Vec::new();
    let mut rated: Vec<LeagueLeaderView> = Vec::new();

    for stats in game.player_stats.values() {
        let Some(player) = game.world.player(stats.player_id) else {
            continue;
        };
        let Some(club_id) = player.club_id else {
            continue;
        };
        let Some(club) = game.world.club(club_id) else {
            continue;
        };
        if club.league_id != league_id {
            continue;
        }
        if stats.apps == 0 {
            continue;
        }
        if let Some(leader) = leader_from_stats(
            game,
            stats,
            f64::from(stats.goals),
            format!("{} assists · {} apps", stats.assists, stats.apps),
        ) {
            if stats.goals > 0 {
                scorers.push(leader);
            }
        }
        if let Some(leader) = leader_from_stats(
            game,
            stats,
            f64::from(stats.assists),
            format!("{} goals · {} apps", stats.goals, stats.apps),
        ) {
            if stats.assists > 0 {
                assists.push(leader);
            }
        }
        if stats.rating_count > 0 {
            if let Some(leader) = leader_from_stats(
                game,
                stats,
                stats.average_rating(),
                format!("{} apps", stats.apps),
            ) {
                rated.push(leader);
            }
        }
    }

    scorers.sort_by(|first, second| {
        second
            .value
            .partial_cmp(&first.value)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| first.player_name.cmp(&second.player_name))
    });
    assists.sort_by(|first, second| {
        second
            .value
            .partial_cmp(&first.value)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| first.player_name.cmp(&second.player_name))
    });
    rated.sort_by(|first, second| {
        second
            .value
            .partial_cmp(&first.value)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| first.player_name.cmp(&second.player_name))
    });
    scorers.truncate(limit);
    assists.truncate(limit);
    rated.truncate(limit);

    Some(LeagueLeadersView {
        league_id,
        league_name,
        season_label,
        top_scorers: scorers,
        top_assists: assists,
        top_rated: rated,
        monthly_award: game
            .latest_monthly_awards_for_league(league_id)
            .map(MonthlyAwardsView::from),
    })
}

/// Season-to-date ledger and compact projected full-season run rate for the
/// finances screen. Both halves read the same finance model used by the soak.
pub fn finance_summary(game: &Game, club: &Club) -> ClubFinanceSummaryView {
    use sim_core::finance::club_finance_snapshot;
    let snapshot = club_finance_snapshot(game, club.id).unwrap_or_else(|| {
        let season = game.season_start_year;
        sim_core::ClubFinanceSnapshot {
            season_label: game.season_label(),
            weeks_elapsed: 1,
            home_matches_played: 0,
            actual: sim_core::ClubFinanceLedger::new(season),
            projected: sim_core::ClubFinanceLedger::new(season),
            weekly_wage_bill: 0,
            annual_wage_bill: 0,
            ticket_pricing: sim_core::TicketPricingPolicy::Standard,
            sponsor_contract: sim_core::SponsorContract::guaranteed_fallback(club, season),
            sponsor_offer_active: false,
            sponsor_offers: Vec::new(),
            ledger_backfilled: false,
            projected_home_matches: 19,
            ticket_policy_projections: Vec::new(),
            sponsor_progress: sim_core::finance::SponsorBonusProgress {
                performance_target_label: "Top 4 finish".to_string(),
                performance_met: false,
                cup_met: false,
                identity_alignment: 0,
                identity_u23_percent: 0,
                identity_met: false,
            },
        }
    });
    let line = |label: &str, amount: i64, hint: String| FinanceLineView {
        label: label.to_string(),
        amount,
        hint,
    };
    let actual = &snapshot.actual;
    let projected = &snapshot.projected;
    let income = vec![
        line(
            "Matchday",
            actual.matchday,
            format!(
                "{} home league games · gate receipts",
                snapshot.home_matches_played
            ),
        ),
        line(
            "Commercial",
            actual.commercial,
            "Sponsor base, baseline commercial income, and bonuses".to_string(),
        ),
        line(
            "Broadcast",
            actual.broadcast,
            "League broadcast distribution".to_string(),
        ),
        line(
            "Prize Money",
            actual.prize_money,
            "League and cup prize payouts banked this season".to_string(),
        ),
        line(
            "Cup Gates",
            actual.cup_gates,
            "Cup gate receipts, including 50/50 domestic splits".to_string(),
        ),
        line(
            "Transfers",
            actual.transfer_income,
            "Fees received this season".to_string(),
        ),
    ];
    let expenditure = vec![
        line(
            "Player Wages",
            actual.player_wages,
            "Paid weekly from the senior wage bill".to_string(),
        ),
        line(
            "Staff Wages",
            actual.staff_wages,
            "Paid weekly from backroom wages".to_string(),
        ),
        line(
            "Facility Upkeep",
            actual.facility_upkeep,
            "Training, academy, and stadium running costs".to_string(),
        ),
        line(
            "Matchday Costs",
            actual.matchday_costs,
            "Stewarding, pitch, and matchday staff".to_string(),
        ),
        line(
            "Operations",
            actual.operations,
            "Administration, travel, and academy running costs".to_string(),
        ),
        line(
            "Board Dividends",
            actual.board_dividends,
            "Cash swept by the board above the reserve".to_string(),
        ),
        line(
            "Transfers",
            actual.transfer_spend,
            "Fees paid this season".to_string(),
        ),
        line(
            "Facility Investment",
            actual.facility_investment,
            "Capital spend on facility projects".to_string(),
        ),
    ];
    let projected_income = vec![
        line(
            "Matchday",
            projected.matchday,
            "Projected league home gate".to_string(),
        ),
        line(
            "Commercial",
            projected.commercial,
            "Annual sponsor and commercial baseline".to_string(),
        ),
        line(
            "Broadcast",
            projected.broadcast,
            "Annual league broadcast".to_string(),
        ),
        line(
            "Prize Money",
            projected.prize_money,
            "Projected league position prize".to_string(),
        ),
        line(
            "Cup Gates",
            projected.cup_gates,
            "Cup gate run-rate".to_string(),
        ),
        line("Transfers", 0, "Excluded from run rate".to_string()),
    ];
    let projected_expenditure = vec![
        line(
            "Player Wages",
            projected.player_wages,
            "Current senior bill × 52".to_string(),
        ),
        line(
            "Staff Wages",
            projected.staff_wages,
            "Current backroom bill × 52".to_string(),
        ),
        line(
            "Facility Upkeep",
            projected.facility_upkeep,
            "Current upkeep × 52".to_string(),
        ),
        line(
            "Matchday Costs",
            projected.matchday_costs,
            "Scheduled league home games".to_string(),
        ),
        line(
            "Operations",
            projected.operations,
            "Annual administration and running cost".to_string(),
        ),
        line("Board Dividends", 0, "Depends on final cash".to_string()),
        line("Transfers", 0, "Excluded from run rate".to_string()),
        line(
            "Facility Investment",
            0,
            "Depends on project decisions".to_string(),
        ),
    ];

    ClubFinanceSummaryView {
        season_label: snapshot.season_label.clone(),
        weeks_elapsed: snapshot.weeks_elapsed,
        home_matches_played: snapshot.home_matches_played,
        total_income: actual.total_income(),
        total_expenditure: actual.total_expenditure(),
        operating_margin: actual.operating_margin_ex_transfers(),
        net: actual.net_cash_change(),
        annual_wage_bill: snapshot.annual_wage_bill,
        income,
        expenditure,
        projected_total_income: projected.total_income(),
        projected_total_expenditure: projected.total_expenditure(),
        projected_net: projected.net_cash_change(),
        projected_operating_margin: projected.operating_margin_ex_transfers(),
        projected_income,
        projected_expenditure,
        ticket_pricing: snapshot.ticket_pricing.code().to_string(),
        ticket_policy_hint: snapshot.ticket_pricing.hint().to_string(),
        ticket_policy_lock_reason: (club.charter == Some(sim_core::ClubCharter::FanOwned))
            .then(|| "Fan Owned clubs are locked to Low or Standard ticket pricing.".to_string()),
        sponsor_contract: SponsorContractView {
            kind: snapshot.sponsor_contract.kind.code().to_string(),
            label: snapshot.sponsor_contract.kind.label().to_string(),
            name: snapshot.sponsor_contract.name.clone(),
            base_seasonal: snapshot.sponsor_contract.base_seasonal,
            seasons_remaining: snapshot.sponsor_contract.seasons_remaining,
            has_bonuses: snapshot.sponsor_contract.has_bonuses(),
        },
        sponsor_offer_active: snapshot.sponsor_offer_active,
        ledger_backfilled: snapshot.ledger_backfilled,
        sponsor_offers: snapshot
            .sponsor_offers
            .iter()
            .map(|offer| SponsorOfferView {
                kind: offer.kind.code().to_string(),
                label: offer.kind.label().to_string(),
                name: offer.name.clone(),
                base_seasonal: offer.base_seasonal,
                seasons: offer.seasons,
                headline: offer.headline.clone(),
                detail: offer.detail.clone(),
                performance_bonus: offer.performance_bonus,
                cup_bonus: offer.cup_bonus,
                identity_bonus: offer.identity_bonus,
            })
            .collect(),
        ticket_policy_options: snapshot
            .ticket_policy_projections
            .iter()
            .map(|option| TicketPolicyImpactView {
                policy: option.policy.code().to_string(),
                label: option.policy.label().to_string(),
                ticket_price: option.ticket_price,
                projected_attendance: option.projected_attendance,
                per_home_match_gate: option.per_home_match_gate,
                projected_season_gate: option.projected_season_gate,
            })
            .collect(),
        sponsor_progress: SponsorProgressView {
            performance_target_label: snapshot.sponsor_progress.performance_target_label.clone(),
            performance_met: snapshot.sponsor_progress.performance_met,
            cup_met: snapshot.sponsor_progress.cup_met,
            identity_alignment: snapshot.sponsor_progress.identity_alignment,
            identity_u23_percent: snapshot.sponsor_progress.identity_u23_percent,
            identity_met: snapshot.sponsor_progress.identity_met,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Game, NewGameConfig};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn club_options_carry_picker_previews() {
        let game = game();
        let options = world_club_options(&game);
        assert_eq!(options.len(), game.world.clubs.len());
        let option = options.first().expect("club option");
        assert!(option.primary_color.starts_with('#'));
        assert!(!option.stadium_name.is_empty());
        assert!(option.stadium_capacity > 0);
        assert!(option.top_players.len() <= 3);
        assert!(!option.board_expectation.is_empty());
    }

    #[test]
    fn palette_search_ranks_players_and_clubs() {
        let game = game();
        let club = game.user_club();
        let results = search_world(&game, &club.name, 10);
        assert!(!results.is_empty());
        assert!(results.iter().any(|entry| entry.kind == "club"));
        let player_stem: String = game
            .world
            .senior_players_of_club(game.user_club_id)
            .next()
            .expect("squad player")
            .name
            .chars()
            .take(4)
            .collect();
        assert!(search_world(&game, &player_stem, 10)
            .iter()
            .any(|entry| entry.kind == "player"));
        assert!(search_world(&game, "  ", 10).is_empty());
    }

    #[test]
    fn finance_summary_is_non_negative_and_labelled() {
        let game = game();
        let summary = finance_summary(&game, game.user_club());
        assert!(summary.total_income >= 0);
        assert!(summary.annual_wage_bill > 0);
        assert_eq!(summary.income.len(), 6);
        assert!(summary.expenditure.len() >= 5);
        assert_eq!(summary.sponsor_offers.len(), 3);
        assert!(summary.projected_total_income > 0);
        assert!(summary.projected_total_expenditure > 0);
    }

    #[test]
    fn match_preview_lists_the_exact_projected_xis() {
        let mut game = game();
        for _ in 0..20 {
            game.advance_to_matchday().expect("continue");
            if game.pending_user_fixture().is_some() {
                break;
            }
        }
        let fixture_id = game.pending_user_fixture().expect("pending fixture").id;
        let preview = match_preview(&game, fixture_id).expect("preview");

        assert_eq!(preview.fixture_id, fixture_id);
        assert_eq!(preview.home.xi.len(), 11);
        assert_eq!(preview.away.xi.len(), 11);
        assert!(!preview.home.bench.is_empty());
        assert!(!preview.away.bench.is_empty());
        assert!(!preview.home.mentality.is_empty());
        assert!(!preview.away.pressing.is_empty());
        assert!(preview.home.form.len() <= 5);
        assert!(preview.away.form.len() <= 5);
        assert!(!preview.league_name.is_empty());
        assert!(!preview.venue.is_empty());
        assert!(preview.matchday >= 1);
        let user_club = game.user_club_id;
        let user_side_matches = (preview.user_side == "home" && preview.home.club_id == user_club)
            || (preview.user_side == "away" && preview.away.club_id == user_club);
        assert!(user_side_matches, "user side must match the user club");
        assert!(preview.home.xi.iter().all(|player| {
            !player.name.is_empty()
                && (1..=100).contains(&player.condition)
                && (1..=200).contains(&player.current_ability)
                && (1..=20).contains(&player.morale)
        }));
    }

    #[test]
    fn league_leaders_only_use_the_requested_division() {
        let game = game();
        let leaders = league_leaders(&game, game.user_league_id(), 5).expect("league");
        assert_eq!(leaders.league_id, game.user_league_id());
        assert!(leaders.top_scorers.len() <= 5);
        assert!(leaders.top_assists.len() <= 5);
        assert!(leaders.top_rated.len() <= 5);
    }
}
