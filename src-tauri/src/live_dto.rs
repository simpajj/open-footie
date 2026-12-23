//! Live matchday DTOs.
//!
//! `sim-core` returns structured events and read-only player snapshots. This
//! module flattens them into the compact, camelCase shapes React needs for the
//! ticker, pitch indicator, stats, and touchline controls.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sim_core::stats::rate_match;
use sim_core::{
    Formation, LiveMatchSetup, Marking, MatchEvent, MatchPlayerState, MatchReport, MatchSession,
    MatchTeam, Mentality, PassingStyle, PitchProblem, Position, PositionGroup, Pressing, Tactics,
    TeamSide,
};

use specta::Type;

use crate::casino_dto::{shootout_view, CasinoLiveView, CasinoShootoutView};
use crate::visual_dto::{BadgeMotifView, BadgePatternView, BadgeShapeView, KitPatternView};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LivePlayerView {
    pub id: u32,
    pub name: String,
    pub position: String,
    /// Exact formation slot currently occupied (e.g. DL, DC, AMR, ST).
    pub slot_position: String,
    pub position_label: String,
    pub position_group: String,
    pub on_pitch: bool,
    pub on_bench: bool,
    pub stamina: f32,
    /// `None` for an unused substitute.
    pub rating: Option<f64>,
    pub yellow_cards: u8,
    pub sent_off: bool,
    pub injured: bool,
    /// Derived live pressure state: `composed`, `rattled`, or `locked_in`.
    pub pressure_state: String,
    /// Chaos squad overall (1–200). `None` in Career Mode matches.
    #[serde(default)]
    pub overall: Option<u8>,
    /// Chaos class name, if any.
    #[serde(default)]
    pub chaos_class: Option<String>,
    /// Chaos wound state code, if any.
    #[serde(default)]
    pub chaos_wound: Option<String>,
    /// Chaos Stress 0–100, if any.
    #[serde(default)]
    pub chaos_stress: Option<u8>,
    /// Equipped Chaos trinket name, if any.
    #[serde(default)]
    pub chaos_trinket: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PitchProblemView {
    pub kind: String,
    pub severity: String,
    pub headline: String,
    pub detail: String,
    pub involved_player_ids: Vec<u32>,
    pub suggested_lever: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveTeamView {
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
    pub score: u8,
    pub is_user: bool,
    pub players: Vec<LivePlayerView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveTeamStatsView {
    pub shots: u16,
    pub shots_on_target: u16,
    pub fouls: u16,
    pub xg: f32,
    pub saves: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
    pub passes: u16,
    pub pass_completion: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveStatsView {
    pub possession_home: f32,
    pub possession_away: f32,
    pub home: LiveTeamStatsView,
    pub away: LiveTeamStatsView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveBallView {
    /// 0 is the home goal line, 4 is the away goal line.
    pub zone_length: u8,
    /// 0 left, 1 centre, 2 right from the home side's view.
    pub zone_lane: u8,
    /// `home` or `away`.
    pub possession: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveEventView {
    pub id: u32,
    pub minute: u8,
    pub kind: String,
    pub side: Option<String>,
    pub zone_length: u8,
    pub zone_lane: u8,
    pub tags: Vec<String>,
    pub actor_id: Option<u32>,
    pub actor_name: Option<String>,
    /// Secondary player: pass target, assist, substitute on, or shooter for a save.
    pub partner_id: Option<u32>,
    pub partner_name: Option<String>,
    /// Opponent involved: interceptor or tackler.
    pub opponent_id: Option<u32>,
    pub opponent_name: Option<String>,
    pub completed: Option<bool>,
    pub score_home: Option<u8>,
    pub score_away: Option<u8>,
    pub xg: Option<f32>,
    pub reason: Option<String>,
    pub severity: Option<String>,
    /// Present on pressure shifts: `rattled` or `locked_in`.
    pub pressure_state: Option<String>,
    /// Present on pressure shifts: goal, big_save, yellow_card, and so on.
    pub pressure_trigger: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveTacticsView {
    pub formation: String,
    pub mentality: String,
    pub passing: String,
    pub pressing: String,
    #[serde(default = "default_marking_code")]
    pub marking: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveMilestoneNoteView {
    pub minute: u8,
    pub player_id: u32,
    pub player_name: String,
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveMatchView {
    pub fixture_id: u32,
    pub league_name: String,
    pub matchday: u16,
    pub date_iso: String,
    pub venue: String,
    /// `derby` or `rivalry` when the two clubs are seeded rivals.
    #[serde(default)]
    pub rivalry_kind: Option<String>,
    /// Managed-club goal milestones and hat-tricks reached during this match.
    #[serde(default)]
    pub milestone_notes: Vec<LiveMilestoneNoteView>,
    pub minute: u8,
    pub max_minute: u8,
    pub extra_time: bool,
    pub shootout_home: Option<u8>,
    pub shootout_away: Option<u8>,
    /// Structured kick sequence for Casino shootouts.
    #[serde(default)]
    pub shootout_detail: Option<CasinoShootoutView>,
    pub finished: bool,
    pub paused: bool,
    pub committed: bool,
    pub user_side: String,
    pub max_substitutions: u8,
    pub substitutions_left: u8,
    pub home: LiveTeamView,
    pub away: LiveTeamView,
    pub stats: LiveStatsView,
    pub ball: LiveBallView,
    pub events: Vec<LiveEventView>,
    pub user_tactics: LiveTacticsView,
    /// At most two active, read-only touchline diagnoses for the user's side.
    pub pitch_problems: Vec<PitchProblemView>,
    /// Present only in Casino Mode live matches: RNGezus HUD and callouts.
    #[serde(default)]
    pub casino: Option<CasinoLiveView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveTacticsRequest {
    pub formation: String,
    pub mentality: String,
    pub passing: String,
    pub pressing: String,
    #[serde(default = "default_marking_code")]
    pub marking: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LiveSubstitutionRequest {
    pub player_off: u32,
    pub player_on: u32,
}

/// Optional pre-match edits that apply to this live match only.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StartLiveMatchRequest {
    pub fixture_id: u32,
    pub tactics: Option<LiveTacticsRequest>,
    pub lineup: Option<Vec<u32>>,
}

/// Build the complete live snapshot. Read-only: calling this never advances the
/// seeded session, so the UI can poll it without changing calibration.
pub fn live_match_view(
    setup: &LiveMatchSetup,
    session: &MatchSession,
    paused: bool,
    committed: bool,
) -> LiveMatchView {
    live_match_view_with_casino(setup, session, paused, committed, None)
}

pub fn live_match_view_with_casino(
    setup: &LiveMatchSetup,
    session: &MatchSession,
    paused: bool,
    committed: bool,
    casino: Option<CasinoLiveView>,
) -> LiveMatchView {
    let report = session.report();
    live_match_view_from_report(setup, session, &report, paused, committed, casino)
}

fn live_match_view_from_report(
    setup: &LiveMatchSetup,
    session: &MatchSession,
    report: &MatchReport,
    paused: bool,
    committed: bool,
    casino: Option<CasinoLiveView>,
) -> LiveMatchView {
    let home_ratings = ratings_by_player(report, &setup.config.home, &setup.config.away, true);
    let away_ratings = ratings_by_player(report, &setup.config.home, &setup.config.away, false);
    let home_states = session.player_states(TeamSide::Home);
    let away_states = session.player_states(TeamSide::Away);
    let names = player_names(&setup.config.home, &setup.config.away);
    let user_side = setup.user_side;
    let milestone_notes = sim_core::goal_milestone_notes(
        &report.events,
        user_side,
        &setup.user_goal_totals,
        |player_id| {
            names
                .get(&player_id)
                .cloned()
                .unwrap_or_else(|| format!("Player {player_id}"))
        },
    )
    .into_iter()
    .map(|note| LiveMilestoneNoteView {
        minute: note.minute,
        player_id: note.player_id,
        player_name: note.player_name,
        label: note.label,
        text: note.text,
    })
    .collect();

    LiveMatchView {
        fixture_id: setup.fixture_id,
        league_name: setup.league_name.clone(),
        matchday: setup.matchday,
        date_iso: setup.date.to_iso(),
        venue: setup.venue_name.clone(),
        rivalry_kind: setup.rivalry_kind.map(|kind| kind.code().to_string()),
        milestone_notes,
        minute: report.minute,
        max_minute: session.max_minute(),
        extra_time: report.extra_time,
        shootout_home: report
            .shootout
            .as_ref()
            .map(|shootout| shootout.home_penalties),
        shootout_away: report
            .shootout
            .as_ref()
            .map(|shootout| shootout.away_penalties),
        shootout_detail: report
            .shootout
            .as_ref()
            .and_then(|shootout| shootout.detail.as_ref())
            .map(shootout_view),
        finished: report.finished,
        paused,
        committed,
        user_side: side_code(user_side).to_string(),
        max_substitutions: session.max_substitutions(user_side),
        substitutions_left: session.substitutions_left(user_side),
        home: LiveTeamView {
            club_id: setup.home_club_id,
            name: setup.home_name.clone(),
            short_name: setup.home_short.clone(),
            primary_color: setup.home_primary.clone(),
            secondary_color: setup.home_secondary.clone(),
            badge_shape: setup.home_visual.badge_shape.into(),
            badge_pattern: setup.home_visual.badge_pattern.into(),
            badge_motif: setup.home_visual.badge_motif.into(),
            home_kit_pattern: setup.home_visual.home_kit_pattern.into(),
            away_primary_color: setup.home_visual.away_primary_color.to_hex(),
            away_secondary_color: setup.home_visual.away_secondary_color.to_hex(),
            away_kit_pattern: setup.home_visual.away_kit_pattern.into(),
            badge_established: setup.home_visual.badge_established,
            badge_text: setup.home_visual.badge_text.clone(),
            score: report.home_goals,
            is_user: user_side == TeamSide::Home,
            players: player_views(home_states, &home_ratings),
        },
        away: LiveTeamView {
            club_id: setup.away_club_id,
            name: setup.away_name.clone(),
            short_name: setup.away_short.clone(),
            primary_color: setup.away_primary.clone(),
            secondary_color: setup.away_secondary.clone(),
            badge_shape: setup.away_visual.badge_shape.into(),
            badge_pattern: setup.away_visual.badge_pattern.into(),
            badge_motif: setup.away_visual.badge_motif.into(),
            home_kit_pattern: setup.away_visual.home_kit_pattern.into(),
            away_primary_color: setup.away_visual.away_primary_color.to_hex(),
            away_secondary_color: setup.away_visual.away_secondary_color.to_hex(),
            away_kit_pattern: setup.away_visual.away_kit_pattern.into(),
            badge_established: setup.away_visual.badge_established,
            badge_text: setup.away_visual.badge_text.clone(),
            score: report.away_goals,
            is_user: user_side == TeamSide::Away,
            players: player_views(away_states, &away_ratings),
        },
        stats: stats_view(report),
        ball: LiveBallView {
            zone_length: session.ball_zone().length,
            zone_lane: session.ball_zone().lane,
            possession: side_code(session.possession()).to_string(),
        },
        events: report
            .events
            .iter()
            .enumerate()
            .map(|(index, event)| event_view(index as u32, event, &names))
            .collect(),
        user_tactics: tactics_view(session.tactics(user_side)),
        pitch_problems: session
            .analyze_pitch_problems(user_side)
            .into_iter()
            .map(pitch_problem_view)
            .collect(),
        casino,
    }
}

fn pitch_problem_view(problem: PitchProblem) -> PitchProblemView {
    PitchProblemView {
        kind: problem.kind.code().to_string(),
        severity: problem.severity.code().to_string(),
        headline: problem.headline,
        detail: problem.detail,
        involved_player_ids: problem.involved_player_ids,
        suggested_lever: problem.suggested_lever,
    }
}

fn player_views(states: Vec<MatchPlayerState>, ratings: &HashMap<u32, f64>) -> Vec<LivePlayerView> {
    let mut views: Vec<LivePlayerView> = states
        .into_iter()
        .map(|state| LivePlayerView {
            id: state.player_id,
            name: state.name,
            position: state.position.code().to_string(),
            slot_position: state.slot_position.code().to_string(),
            position_label: state.position.label().to_string(),
            position_group: position_group(state.position).to_string(),
            on_pitch: state.on_pitch,
            on_bench: state.on_bench,
            stamina: (state.stamina * 10.0).round() / 10.0,
            rating: ratings.get(&state.player_id).copied(),
            yellow_cards: state.yellow_cards,
            sent_off: state.sent_off,
            injured: state.injured,
            pressure_state: state.pressure_state.code().to_string(),
            overall: None,
            chaos_class: None,
            chaos_wound: None,
            chaos_stress: None,
            chaos_trinket: None,
        })
        .collect();
    views.sort_by(|first, second| {
        second
            .on_pitch
            .cmp(&first.on_pitch)
            .then_with(|| first.name.cmp(&second.name))
    });
    views
}

/// Join the partial match report's ratings to one side. `rate_match` already
/// handles substitutions; unused substitutes simply have no rating yet.
fn ratings_by_player(
    report: &MatchReport,
    home: &MatchTeam,
    away: &MatchTeam,
    home_side: bool,
) -> HashMap<u32, f64> {
    let club_id = if home_side {
        report.home_club_id
    } else {
        report.away_club_id
    };
    rate_match(report, home, away)
        .into_iter()
        .filter(|line| line.club_id == club_id)
        .map(|line| (line.player_id, line.rating))
        .collect()
}

fn stats_view(report: &MatchReport) -> LiveStatsView {
    let home = &report.stats.home;
    let away = &report.stats.away;
    LiveStatsView {
        possession_home: (report.stats.home_possession_percent() * 10.0).round() / 10.0,
        possession_away: ((100.0 - report.stats.home_possession_percent()) * 10.0).round() / 10.0,
        home: LiveTeamStatsView {
            shots: home.shots,
            shots_on_target: home.shots_on_target,
            fouls: home.fouls,
            xg: round_two(home.xg),
            saves: home.saves,
            yellow_cards: home.yellow_cards,
            red_cards: home.red_cards,
            passes: home.passes,
            pass_completion: round_two(home.pass_completion_percent()),
        },
        away: LiveTeamStatsView {
            shots: away.shots,
            shots_on_target: away.shots_on_target,
            fouls: away.fouls,
            xg: round_two(away.xg),
            saves: away.saves,
            yellow_cards: away.yellow_cards,
            red_cards: away.red_cards,
            passes: away.passes,
            pass_completion: round_two(away.pass_completion_percent()),
        },
    }
}

fn event_view(id: u32, event: &MatchEvent, names: &HashMap<u32, String>) -> LiveEventView {
    let mut view = LiveEventView {
        id,
        minute: event.minute(),
        kind: event.kind().to_string(),
        side: event.side().map(|side| side_code(side).to_string()),
        zone_length: event.zone().length,
        zone_lane: event.zone().lane,
        tags: event
            .tags()
            .iter()
            .map(|tag| tag_code(*tag).to_string())
            .collect(),
        actor_id: event.actor(),
        actor_name: event.actor().and_then(|player| names.get(&player).cloned()),
        partner_id: None,
        partner_name: None,
        opponent_id: None,
        opponent_name: None,
        completed: None,
        score_home: None,
        score_away: None,
        xg: None,
        reason: None,
        severity: None,
        pressure_state: None,
        pressure_trigger: None,
    };

    match event {
        MatchEvent::Pass {
            to,
            completed,
            interceptor,
            ..
        } => {
            view.partner_id = Some(*to);
            view.partner_name = names.get(to).cloned();
            view.completed = Some(*completed);
            if let Some(interceptor) = interceptor {
                view.opponent_id = Some(*interceptor);
                view.opponent_name = names.get(interceptor).cloned();
            }
        }
        MatchEvent::Dribble {
            completed, tackler, ..
        } => {
            view.completed = Some(*completed);
            if let Some(tackler) = tackler {
                view.opponent_id = Some(*tackler);
                view.opponent_name = names.get(tackler).cloned();
            }
        }
        MatchEvent::ShotOnTarget { xg, .. }
        | MatchEvent::ShotOffTarget { xg, .. }
        | MatchEvent::Woodwork { xg, .. } => {
            view.xg = Some(round_two(*xg));
        }
        MatchEvent::Save { shooter, xg, .. } => {
            view.partner_id = Some(*shooter);
            view.partner_name = names.get(shooter).cloned();
            view.xg = Some(round_two(*xg));
        }
        MatchEvent::Goal {
            assist, score, xg, ..
        } => {
            if let Some(assist) = assist {
                view.partner_id = Some(*assist);
                view.partner_name = names.get(assist).cloned();
            }
            view.score_home = Some(score.0);
            view.score_away = Some(score.1);
            view.xg = Some(round_two(*xg));
        }
        MatchEvent::YellowCard { reason, .. } | MatchEvent::RedCard { reason, .. } => {
            view.reason = Some(reason.label().to_string());
        }
        MatchEvent::Injury { severity, .. } => {
            view.severity = Some(severity.label().to_string());
        }
        MatchEvent::Substitution { player_on, .. } => {
            view.partner_id = Some(*player_on);
            view.partner_name = names.get(player_on).cloned();
        }
        MatchEvent::FullTime {
            home_goals,
            away_goals,
            ..
        } => {
            view.score_home = Some(*home_goals);
            view.score_away = Some(*away_goals);
        }
        MatchEvent::PressureShift { state, trigger, .. } => {
            view.pressure_state = Some(state.code().to_string());
            view.pressure_trigger = Some(trigger.code().to_string());
        }
        MatchEvent::KickOff { .. } | MatchEvent::HighlightStart { .. } => {}
    }
    view
}

fn player_names(home: &MatchTeam, away: &MatchTeam) -> HashMap<u32, String> {
    home.players
        .iter()
        .chain(away.players.iter())
        .map(|player| (player.id, player.name.clone()))
        .collect()
}

pub fn side_code(side: TeamSide) -> &'static str {
    match side {
        TeamSide::Home => "home",
        TeamSide::Away => "away",
    }
}

fn tag_code(tag: sim_core::StatTag) -> &'static str {
    use sim_core::StatTag;
    match tag {
        StatTag::KeyPass => "key_pass",
        StatTag::BigChance => "big_chance",
        StatTag::CounterAttack => "counter_attack",
        StatTag::ThroughBall => "through_ball",
        StatTag::LongBall => "long_ball",
        StatTag::SoloRun => "solo_run",
        StatTag::Header => "header",
        StatTag::SetPiece => "set_piece",
        StatTag::LongRange => "long_range",
        StatTag::Interception => "interception",
        StatTag::TackleWon => "tackle_won",
        StatTag::Error => "error",
        StatTag::Foul => "foul",
    }
}

fn position_group(position: Position) -> &'static str {
    match position.group() {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    }
}

pub(crate) fn tactics_view(tactics: Tactics) -> LiveTacticsView {
    LiveTacticsView {
        formation: tactics.formation.code().to_string(),
        mentality: mentality_code(tactics.mentality).to_string(),
        passing: passing_code(tactics.passing).to_string(),
        pressing: pressing_code(tactics.pressing).to_string(),
        marking: marking_code(tactics.marking).to_string(),
    }
}

pub fn parse_live_tactics(request: &LiveTacticsRequest) -> Result<Tactics, String> {
    let formation = match request.formation.as_str() {
        "4-4-2" => Formation::FourFourTwo,
        "4-3-3" => Formation::FourThreeThree,
        "3-5-2" => Formation::ThreeFiveTwo,
        "4-2-3-1" => Formation::FourTwoThreeOne,
        other => return Err(format!("unsupported formation {other}")),
    };
    let mentality = match request.mentality.as_str() {
        "defensive" => Mentality::Defensive,
        "balanced" => Mentality::Balanced,
        "attacking" => Mentality::Attacking,
        "overload" => Mentality::Overload,
        other => return Err(format!("unsupported mentality {other}")),
    };
    let passing = match request.passing.as_str() {
        "short" => PassingStyle::Short,
        "mixed" => PassingStyle::Mixed,
        "direct" => PassingStyle::Direct,
        other => return Err(format!("unsupported passing style {other}")),
    };
    let pressing = match request.pressing.as_str() {
        "low" => Pressing::Low,
        "normal" => Pressing::Normal,
        "high" => Pressing::High,
        other => return Err(format!("unsupported pressing style {other}")),
    };
    let marking = parse_marking_code(&request.marking)?;
    Ok(Tactics::new(formation, mentality, passing, pressing).marking(marking))
}

fn default_marking_code() -> String {
    "mixed".to_string()
}

fn parse_marking_code(value: &str) -> Result<Marking, String> {
    match value {
        "zonal" => Ok(Marking::Zonal),
        "mixed" => Ok(Marking::Mixed),
        "man_marking" | "man-marking" | "manmarking" => Ok(Marking::ManMarking),
        other => Err(format!("unsupported marking style {other}")),
    }
}

fn marking_code(value: Marking) -> &'static str {
    match value {
        Marking::Zonal => "zonal",
        Marking::Mixed => "mixed",
        Marking::ManMarking => "man_marking",
    }
}

fn mentality_code(value: Mentality) -> &'static str {
    match value {
        Mentality::Defensive => "defensive",
        Mentality::Balanced => "balanced",
        Mentality::Attacking => "attacking",
        Mentality::Overload => "overload",
    }
}

fn passing_code(value: PassingStyle) -> &'static str {
    match value {
        PassingStyle::Short => "short",
        PassingStyle::Mixed => "mixed",
        PassingStyle::Direct => "direct",
    }
}

fn pressing_code(value: Pressing) -> &'static str {
    match value {
        Pressing::Low => "low",
        Pressing::Normal => "normal",
        Pressing::High => "high",
    }
}

fn round_two(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{simulate_match, MatchConfig, MatchTeam};

    #[test]
    fn live_tactics_request_parses_formation_and_instructions() {
        let tactics = parse_live_tactics(&LiveTacticsRequest {
            formation: "3-5-2".to_string(),
            mentality: "attacking".to_string(),
            passing: "direct".to_string(),
            pressing: "high".to_string(),
            marking: "man_marking".to_string(),
        })
        .expect("tactics parse");
        assert_eq!(tactics.formation.code(), "3-5-2");
        assert_eq!(tactics.mentality, Mentality::Attacking);
        assert_eq!(tactics.passing, PassingStyle::Direct);
        assert_eq!(tactics.pressing, Pressing::High);
        assert_eq!(tactics.marking, Marking::ManMarking);
        let fallback = parse_live_tactics(&LiveTacticsRequest {
            formation: "4-4-2".to_string(),
            mentality: "balanced".to_string(),
            passing: "mixed".to_string(),
            pressing: "normal".to_string(),
            marking: "mixed".to_string(),
        })
        .expect("neutral tactics parse");
        assert_eq!(fallback.marking, Marking::Mixed);
    }

    #[test]
    fn live_view_has_names_stats_and_player_ratings() {
        let home = MatchTeam::uniform(1, "Ashford", 14, Tactics::default());
        let away = MatchTeam::uniform(2, "Bramley", 12, Tactics::default());
        let config = MatchConfig::new(42, home.clone(), away.clone());
        let report = simulate_match(config.clone()).expect("match");
        let session = MatchSession::new(config).expect("session");

        // Reuse the finished report through a fresh session advanced to full time.
        let mut session = session;
        session.advance_to(90).expect("full match");
        let setup = LiveMatchSetup {
            fixture_id: 10,
            league_id: 1,
            league_name: "Albion Premier Division".to_string(),
            matchday: 1,
            season_start_year: 2025,
            date: sim_core::GameDate::new(2025, 8, 9).expect("date"),
            venue_name: "Ashford Park".to_string(),
            home_club_id: 1,
            away_club_id: 2,
            home_name: "Ashford".to_string(),
            away_name: "Bramley".to_string(),
            home_short: "ASH".to_string(),
            away_short: "BRA".to_string(),
            home_primary: "#112233".to_string(),
            home_secondary: "#FFFFFF".to_string(),
            away_primary: "#AA0000".to_string(),
            away_secondary: "#000000".to_string(),
            home_visual: sim_core::derive_club_visual_identity(
                1,
                sim_core::ClubColors {
                    primary: sim_core::Color::rgb(17, 34, 51),
                    secondary: sim_core::Color::rgb(255, 255, 255),
                },
            ),
            away_visual: sim_core::derive_club_visual_identity(
                2,
                sim_core::ClubColors {
                    primary: sim_core::Color::rgb(170, 0, 0),
                    secondary: sim_core::Color::rgb(0, 0, 0),
                },
            ),
            user_side: TeamSide::Home,
            config: MatchConfig::new(42, home, away),
            rivalry_kind: None,
            user_goal_totals: std::collections::BTreeMap::new(),
        };
        let view = live_match_view(&setup, &session, false, true);
        assert_eq!(view.home.name, "Ashford");
        assert_eq!(
            view.home.score, report.home_goals,
            "view score matches report"
        );
        assert_eq!(
            view.home
                .players
                .iter()
                .filter(|player| player.on_pitch)
                .count(),
            11
        );
        assert!(view
            .home
            .players
            .iter()
            .filter(|player| player.on_pitch)
            .all(|player| player
                .rating
                .is_some_and(|rating| (1.0..=10.0).contains(&rating))));
        assert!(!view.events.is_empty());
        assert!((view.stats.possession_home + view.stats.possession_away - 100.0).abs() < 0.1);
        assert_eq!(view.max_substitutions, 5);
        assert!(view.finished);
    }
}
