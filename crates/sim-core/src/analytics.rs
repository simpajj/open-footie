//! Club analytics: post-match intent vs outcome history and a squad identity audit.
//!
//! Everything here is derived from persisted career data; it never mutates the
//! match engine or the squad. The club screen uses it to show whether tactics
//! or execution are the problem, and which position group is furthest from the
//! active identity.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{Position, PositionGroup};
use crate::identity::{
    default_formation_for_club, ethos_age_assessment, ethos_alignment,
    evaluate_identity_fit_with_baseline, fit_attribute_value, identity_fit_profile,
    identity_fit_score_with_baseline, identity_fit_tactical_score, ClubIdentity, IdentityAxis,
    IdentityFitBaseline, IdentityFitTier, IdentityPreset, IdentityVerdict, SquadEthos,
    TacticalAxes,
};
use crate::match_engine::{MatchTeam, Tactics};
use crate::{ClubId, FixtureId, Game, GameDate, Player, PlayerId};

/// One played league match in the managed club's identity log.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentityMatchLogEntry {
    pub fixture_id: FixtureId,
    pub matchday: u16,
    pub date: GameDate,
    pub opponent_club_id: ClubId,
    pub opponent_name: String,
    pub home: bool,
    pub goals_for: u8,
    pub goals_against: u8,
    pub tactics: Tactics,
    pub intent_score: u8,
    pub outcome_score: u8,
    pub alignment_score: u8,
    pub verdict: IdentityVerdict,
    pub verdict_detail: String,
}

/// Quick summary of the biggest recurring tactical or execution gap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentityGapSummary {
    pub matches: u32,
    pub average_intent: u8,
    pub average_outcome: u8,
    pub intent_outcome_gap: i16,
    pub recurring_axis: Option<IdentityAxis>,
    pub recurring_axis_target: u8,
    pub recurring_axis_actual: u8,
    pub headline: String,
    pub detail: String,
}

/// One key attribute measured against the identity's expectation for a unit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitAttributeExpectation {
    pub code: String,
    pub label: String,
    pub average: f32,
    pub expected: f32,
}

/// Readiness of one position group (GK/DEF/MID/ATT) against the club identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitReadiness {
    pub group: String,
    pub label: String,
    pub player_count: u16,
    pub starter_count: u16,
    pub fit_rating: u8,
    pub strong_fit: u16,
    pub good_fit: u16,
    pub misaligned: u16,
    pub key_attributes: Vec<UnitAttributeExpectation>,
}

/// A concrete recruitment priority with a position-group shortcut.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecruitmentPriority {
    pub group: String,
    pub unit_label: String,
    pub headline: String,
    pub detail: String,
    pub fit_rating: u8,
    pub misaligned_count: u16,
}

/// One first-team player's fit against the active identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerIdentityAudit {
    pub player_id: PlayerId,
    pub name: String,
    pub position: Position,
    pub position_group: String,
    pub age: u8,
    pub squad_number: Option<u8>,
    pub starter: bool,
    pub tier: IdentityFitTier,
    pub fit_score: u8,
    pub tactical_alignment: u8,
    pub ethos_alignment: u8,
    pub reasons: Vec<String>,
}

/// One player option in a positional depth chart slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DepthChartCandidate {
    pub player_id: PlayerId,
    pub name: String,
    pub age: u8,
    pub position: Position,
    pub identity_tier: IdentityFitTier,
    pub fit_score: u8,
    pub contract_expiry: GameDate,
    pub is_academy: bool,
    pub is_natural: bool,
    pub is_secondary: bool,
    pub out_of_position: bool,
    /// True when this player is also listed as cover in another depth slot.
    pub shared_cover: bool,
    /// Active retraining target and progress, when this player is converting.
    pub retraining_position: Option<Position>,
    pub retraining_progress: u8,
    /// Set when a fallback option is already the first-choice starter elsewhere.
    pub starter_elsewhere: Option<Position>,
    /// Senior/league appearances this season, for the card quality signal.
    pub apps: u16,
    /// Season average rating, or zero before the first rated appearance.
    pub average_rating: f64,
    /// Current form (1-20) used when a senior player has no rating yet.
    pub form: u8,
    /// Potential ability (1-200), shown as the academy scout tier.
    pub potential: u8,
}

/// US-sports-style depth row for one formation slot (paired positions split).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DepthChartSlot {
    pub position: Position,
    /// How many starting slots ask for this position (e.g. two centre-backs).
    pub slot_count: u8,
    /// 1-based index of this row among slots asking for the same position.
    pub slot_number: u8,
    /// Senior natural/accomplished options available at this position.
    pub options_count: u16,
    pub thin: bool,
    pub first: Option<DepthChartCandidate>,
    pub second: Option<DepthChartCandidate>,
    pub third: Option<DepthChartCandidate>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractHorizonPlayer {
    pub player_id: PlayerId,
    pub name: String,
    pub position: Position,
    pub age: u8,
    pub starter: bool,
    pub wage: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractHorizonGroup {
    pub year: u16,
    pub total: u16,
    pub starters: u16,
    pub players: Vec<ContractHorizonPlayer>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SquadAgeProfile {
    pub le_21: u16,
    pub age_22_29: u16,
    pub age_30_plus: u16,
    pub total: u16,
    pub average_age: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WageEfficiencyPlayer {
    pub player_id: PlayerId,
    pub name: String,
    pub position: Position,
    pub age: u8,
    pub wage: u32,
    pub apps: u16,
    pub average_rating: f64,
    pub identity_tier: IdentityFitTier,
    pub identity_fit_score: u8,
    pub value_score: f64,
    pub flags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WageEfficiencySummary {
    pub top_value: Vec<WageEfficiencyPlayer>,
    pub concerns: Vec<WageEfficiencyPlayer>,
    pub squad_average_rating: f32,
    pub median_wage: u32,
}

/// Complete payload for the Club → Analytics tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClubAnalytics {
    pub club_id: ClubId,
    pub preset: IdentityPreset,
    pub squad_ethos: SquadEthos,
    pub starting_xi_average_age: f32,
    pub u23_starter_percent: f32,
    pub ethos_alignment: u8,
    /// Average fit score across the whole senior squad.
    pub overall_fit_rating: u8,
    /// Average fit score across the active starting XI.
    pub starting_xi_fit_rating: u8,
    pub match_log: Vec<IdentityMatchLogEntry>,
    pub gap_summary: Option<IdentityGapSummary>,
    pub units: Vec<UnitReadiness>,
    pub priorities: Vec<RecruitmentPriority>,
    pub players: Vec<PlayerIdentityAudit>,
    pub depth_formation: String,
    pub depth_chart: Vec<DepthChartSlot>,
    pub contract_horizon: Vec<ContractHorizonGroup>,
    pub age_profile: SquadAgeProfile,
    pub wage_efficiency: WageEfficiencySummary,
}

fn unit_meta(group: PositionGroup) -> (&'static str, &'static str, &'static str) {
    match group {
        PositionGroup::Goalkeeper => ("GK", "Goalkeepers", "Goalkeeping"),
        PositionGroup::Defence => ("DEF", "Defence", "Defence"),
        PositionGroup::Midfield => ("MID", "Midfield", "Midfield"),
        PositionGroup::Attack => ("ATT", "Attack", "Attack"),
    }
}

fn group_code(group: PositionGroup) -> &'static str {
    unit_meta(group).0
}

fn position_group(player: &Player) -> PositionGroup {
    player.position.group()
}

fn build_match_log(
    game: &Game,
    club_id: ClubId,
    league_id: u32,
) -> (
    Vec<IdentityMatchLogEntry>,
    Option<IdentityGapSummary>,
    ClubIdentity,
) {
    let identity = game.club_identity(club_id);
    let mut entries = Vec::new();
    let mut intent_sum = 0u32;
    let mut outcome_sum = 0u32;
    let mut axis_sums = [0u32; 4];
    let mut matches = 0u32;

    for (fixture_id, pair) in &game.match_identity_pulses {
        let Some(fixture) = game
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.id == *fixture_id)
        else {
            continue;
        };
        if fixture.league_id != league_id || fixture.season_start_year != game.season_start_year {
            continue;
        }
        let Some(result) = fixture.result else {
            continue;
        };
        let pulse = if pair.home.club_id == club_id {
            Some(&pair.home)
        } else if pair.away.club_id == club_id {
            Some(&pair.away)
        } else {
            None
        };
        let Some(pulse) = pulse else {
            continue;
        };
        let home = fixture.home_club_id == club_id;
        let opponent_club_id = if home {
            fixture.away_club_id
        } else {
            fixture.home_club_id
        };
        let opponent_name = game
            .world
            .club(opponent_club_id)
            .map_or_else(|| "Opponent".to_string(), |club| club.name.clone());
        let (goals_for, goals_against) = if home {
            (result.home_goals, result.away_goals)
        } else {
            (result.away_goals, result.home_goals)
        };
        let legacy = pulse.is_legacy();
        entries.push(IdentityMatchLogEntry {
            fixture_id: *fixture_id,
            matchday: fixture.matchday,
            date: fixture.date,
            opponent_club_id,
            opponent_name,
            home,
            goals_for,
            goals_against,
            tactics: pulse.tactics,
            intent_score: pulse.intent_score,
            outcome_score: pulse.outcome_score,
            alignment_score: pulse.alignment_score,
            verdict: if legacy {
                IdentityVerdict::Legacy
            } else {
                pulse.verdict
            },
            verdict_detail: if legacy && pulse.verdict_detail.is_empty() {
                "Legacy pulse — recorded before intent/outcome tracking.".to_string()
            } else {
                pulse.verdict_detail.clone()
            },
        });
        if legacy {
            continue;
        }
        intent_sum += u32::from(pulse.intent_score);
        outcome_sum += u32::from(pulse.outcome_score);
        axis_sums[0] += u32::from(pulse.axes.possession);
        axis_sums[1] += u32::from(pulse.axes.pressing);
        axis_sums[2] += u32::from(pulse.axes.tempo);
        axis_sums[3] += u32::from(pulse.axes.attacking_risk);
        matches += 1;
    }
    entries.sort_by(|first, second| {
        second
            .date
            .cmp(&first.date)
            .then_with(|| second.fixture_id.cmp(&first.fixture_id))
    });

    let gap_summary = (matches > 0).then(|| {
        let average_intent = ((intent_sum + matches / 2) / matches) as u8;
        let average_outcome = ((outcome_sum + matches / 2) / matches) as u8;
        let average_axes = TacticalAxes::new(
            ((axis_sums[0] + matches / 2) / matches) as u8,
            ((axis_sums[1] + matches / 2) / matches) as u8,
            ((axis_sums[2] + matches / 2) / matches) as u8,
            ((axis_sums[3] + matches / 2) / matches) as u8,
        );
        let mut gaps: Vec<(IdentityAxis, u8)> = IdentityAxis::ALL
            .into_iter()
            .map(|axis| {
                (
                    axis,
                    axis.value(average_axes).abs_diff(axis.value(identity.axes)),
                )
            })
            .collect();
        gaps.sort_by(|first, second| {
            second
                .1
                .cmp(&first.1)
                .then_with(|| first.0.index().cmp(&second.0.index()))
        });
        let (axis, axis_gap) = gaps[0];
        let axis_target = axis.value(identity.axes);
        let axis_actual = axis.value(average_axes);
        let intent_gap = i16::from(average_intent) - i16::from(average_outcome);
        let headline = if intent_gap >= 6 {
            format!("Execution gap: {average_intent}% intent vs {average_outcome}% outcome")
        } else if intent_gap <= -6 {
            format!("Overperforming setup: {average_outcome}% outcome vs {average_intent}% intent")
        } else {
            format!("Intent and execution aligned: {average_intent}% / {average_outcome}%")
        };
        let detail = if axis_gap >= 3 {
            let direction = if axis_actual < axis_target {
                "Recurring shortfall"
            } else {
                "Recurring overshoot"
            };
            format!(
                "{direction}: {} averages {} against a target of {} across {} league matches.",
                axis.label().to_lowercase(),
                axis_actual,
                axis_target,
                matches
            )
        } else {
            "No single axis is consistently off target.".to_string()
        };
        IdentityGapSummary {
            matches,
            average_intent,
            average_outcome,
            intent_outcome_gap: intent_gap,
            recurring_axis: Some(axis),
            recurring_axis_target: axis_target,
            recurring_axis_actual: axis_actual,
            headline,
            detail,
        }
    });

    (entries, gap_summary, identity)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotMatch {
    Natural,
    Secondary,
    Out,
}

fn slot_match(player: &Player, slot_position: Position) -> SlotMatch {
    match crate::positional_familiarity_for(
        player.position,
        &player.secondary_positions,
        slot_position,
    )
    .tier
    {
        crate::PositionalFamiliarityTier::Natural => SlotMatch::Natural,
        crate::PositionalFamiliarityTier::Secondary => SlotMatch::Secondary,
        _ => SlotMatch::Out,
    }
}

fn depth_match_rank(value: SlotMatch) -> u8 {
    match value {
        SlotMatch::Natural => 0,
        SlotMatch::Secondary => 1,
        SlotMatch::Out => 2,
    }
}

fn required_depth_options(slot_count: u8) -> u16 {
    if slot_count > 1 {
        3
    } else {
        2
    }
}

#[allow(clippy::too_many_arguments)]
fn depth_candidate(
    game: &Game,
    player: &Player,
    _slot_position: Position,
    identity: &ClubIdentity,
    baseline: &IdentityFitBaseline,
    is_academy: bool,
    match_kind: SlotMatch,
    starter_elsewhere: Option<Position>,
    shared_cover: bool,
) -> DepthChartCandidate {
    let fit = evaluate_identity_fit_with_baseline(player, identity, baseline);
    let stats = if is_academy {
        game.academy_stats
            .get(&player.id)
            .or_else(|| game.player_stats.get(&player.id))
    } else {
        game.player_stats.get(&player.id)
    };
    let (apps, average_rating) = stats.map_or((0, 0.0), |line| (line.apps, line.average_rating()));
    DepthChartCandidate {
        player_id: player.id,
        name: player.name.clone(),
        age: player.age,
        position: player.position,
        identity_tier: fit.tier,
        fit_score: identity_fit_score_with_baseline(player, identity, baseline),
        contract_expiry: player.contract_expires,
        is_academy,
        is_natural: match_kind == SlotMatch::Natural,
        is_secondary: match_kind == SlotMatch::Secondary,
        out_of_position: match_kind == SlotMatch::Out,
        shared_cover,
        retraining_position: player.retraining_position,
        retraining_progress: player.retraining_progress,
        starter_elsewhere,
        apps,
        average_rating,
        form: player.form,
        potential: player.hidden.potential,
    }
}

fn sort_depth_candidates(
    candidates: &mut [&Player],
    slot_position: Position,
    position_starters: &[PlayerId],
) {
    candidates.sort_by(|first, second| {
        let first_starter = position_starters.contains(&first.id);
        let second_starter = position_starters.contains(&second.id);
        depth_match_rank(slot_match(first, slot_position))
            .cmp(&depth_match_rank(slot_match(second, slot_position)))
            .then_with(|| second_starter.cmp(&first_starter))
            .then_with(|| {
                second
                    .hidden
                    .current_ability
                    .cmp(&first.hidden.current_ability)
            })
            .then_with(|| first.age.cmp(&second.age))
            .then_with(|| first.name.cmp(&second.name))
    });
}

fn pick_unused_depth_normal<'a>(
    senior_players: &[&'a Player],
    slot_position: Position,
    position_starters: &[PlayerId],
    selected_ids: &HashSet<PlayerId>,
    row_ids: &HashSet<PlayerId>,
) -> Option<&'a Player> {
    let mut candidates: Vec<&'a Player> = senior_players
        .iter()
        .copied()
        .filter(|player| {
            !row_ids.contains(&player.id)
                && !selected_ids.contains(&player.id)
                && slot_match(player, slot_position) != SlotMatch::Out
        })
        .collect();
    sort_depth_candidates(&mut candidates, slot_position, position_starters);
    candidates.first().copied()
}

/// Reuse a previously selected natural/secondary backup only when no unused
/// cover remains. Starters are left to the fallback path so a paired slot does
/// not silently repeat the same backup pair on both rows.
fn pick_reused_depth_normal<'a>(
    senior_players: &[&'a Player],
    slot_position: Position,
    position_starters: &[PlayerId],
    selected_ids: &HashSet<PlayerId>,
    row_ids: &HashSet<PlayerId>,
    first_positions: &BTreeMap<PlayerId, Position>,
    position_used: &HashSet<PlayerId>,
) -> Option<&'a Player> {
    let mut candidates: Vec<&'a Player> = senior_players
        .iter()
        .copied()
        .filter(|player| {
            !row_ids.contains(&player.id)
                && selected_ids.contains(&player.id)
                && !first_positions.contains_key(&player.id)
                && slot_match(player, slot_position) != SlotMatch::Out
        })
        .collect();
    sort_depth_candidates(&mut candidates, slot_position, position_starters);
    // Stable partition keeps the best already-used cover last, preferring a
    // fresh shared option for the paired slot when one exists.
    candidates.sort_by_key(|player| position_used.contains(&player.id));
    candidates.first().copied()
}

fn pick_depth_fallback<'a>(
    senior_players: &[&'a Player],
    slot_position: Position,
    position_starters: &[PlayerId],
    row_ids: &HashSet<PlayerId>,
    selected_ids: &HashSet<PlayerId>,
    first_positions: &BTreeMap<PlayerId, Position>,
) -> Option<(&'a Player, Option<Position>)> {
    let allowed = |player: &Player| {
        !row_ids.contains(&player.id)
            && (first_positions.contains_key(&player.id) || !selected_ids.contains(&player.id))
    };
    let mut matching: Vec<&'a Player> = senior_players
        .iter()
        .copied()
        .filter(|player| allowed(player) && slot_match(player, slot_position) != SlotMatch::Out)
        .collect();
    sort_depth_candidates(&mut matching, slot_position, position_starters);
    if let Some(player) = matching.first().copied() {
        return Some((player, first_positions.get(&player.id).copied()));
    }
    let mut others: Vec<&'a Player> = senior_players
        .iter()
        .copied()
        .filter(|player| allowed(player))
        .collect();
    others.sort_by(|first, second| {
        second
            .hidden
            .current_ability
            .cmp(&first.hidden.current_ability)
            .then_with(|| first.age.cmp(&second.age))
            .then_with(|| first.name.cmp(&second.name))
    });
    others
        .first()
        .copied()
        .map(|player| (player, first_positions.get(&player.id).copied()))
}

/// Build the analytics payload for one club.
pub fn build_club_analytics(game: &Game, club_id: ClubId) -> Result<ClubAnalytics, String> {
    let club = game
        .world
        .club(club_id)
        .ok_or_else(|| format!("club {club_id} does not exist"))?;

    let (match_log, gap_summary, identity) = build_match_log(game, club_id, club.league_id);
    let fit_baseline = IdentityFitBaseline::for_league(&game.world, club.league_id);
    let starters: HashSet<PlayerId> = if club_id == game.user_club_id {
        game.user_starting_xi().into_iter().collect()
    } else {
        let tactics = Tactics::with_formation(default_formation_for_club(club_id));
        MatchTeam::from_world(&game.world, club_id, tactics)
            .map(|team| team.starters.into_iter().collect())
            .unwrap_or_default()
    };

    let mut senior_players: Vec<&Player> = game.world.senior_players_of_club(club_id).collect();
    senior_players.sort_by(|first, second| {
        second
            .hidden
            .current_ability
            .cmp(&first.hidden.current_ability)
            .then_with(|| first.name.cmp(&second.name))
    });

    let mut player_audit: Vec<PlayerIdentityAudit> = senior_players
        .iter()
        .map(|player| {
            let fit = evaluate_identity_fit_with_baseline(player, &identity, &fit_baseline);
            let tactical_alignment = identity_fit_tactical_score(player, &identity, &fit_baseline);
            let (ethos_rank, _) = ethos_age_assessment(identity.squad_ethos, player.age);
            let ethos_score = match ethos_rank {
                2 => 100,
                1 => 65,
                _ => 25,
            };
            let fit_score = identity_fit_score_with_baseline(player, &identity, &fit_baseline);
            PlayerIdentityAudit {
                player_id: player.id,
                name: player.name.clone(),
                position: player.position,
                position_group: group_code(player.position.group()).to_string(),
                age: player.age,
                squad_number: player.squad_number,
                starter: starters.contains(&player.id),
                tier: fit.tier,
                fit_score,
                tactical_alignment,
                ethos_alignment: ethos_score,
                reasons: fit.reasons,
            }
        })
        .collect();

    player_audit.sort_by(|first, second| {
        second
            .fit_score
            .cmp(&first.fit_score)
            .then_with(|| second.starter.cmp(&first.starter))
            .then_with(|| first.name.cmp(&second.name))
            .then_with(|| first.player_id.cmp(&second.player_id))
    });

    let starter_players: Vec<&Player> = senior_players
        .iter()
        .copied()
        .filter(|player| starters.contains(&player.id))
        .collect();
    let starting_xi_average_age = if starter_players.is_empty() {
        0.0
    } else {
        starter_players
            .iter()
            .map(|player| f32::from(player.age))
            .sum::<f32>()
            / starter_players.len() as f32
    };
    let u23_starters = starter_players
        .iter()
        .filter(|player| player.age <= 23)
        .count();
    let u23_starter_percent = if starter_players.is_empty() {
        0.0
    } else {
        100.0 * u23_starters as f32 / starter_players.len() as f32
    };
    let ethos_score = ethos_alignment(
        identity.squad_ethos,
        starting_xi_average_age,
        u23_starter_percent,
    );
    let overall_fit_rating = if player_audit.is_empty() {
        0
    } else {
        (player_audit
            .iter()
            .map(|player| u32::from(player.fit_score))
            .sum::<u32>() as f32
            / player_audit.len() as f32)
            .round() as u8
    };
    let starting_xi_fit_rating = {
        let starters_in_audit: Vec<&PlayerIdentityAudit> = player_audit
            .iter()
            .filter(|player| player.starter)
            .collect();
        if starters_in_audit.is_empty() {
            0
        } else {
            (starters_in_audit
                .iter()
                .map(|player| u32::from(player.fit_score))
                .sum::<u32>() as f32
                / starters_in_audit.len() as f32)
                .round() as u8
        }
    };

    let mut units = Vec::with_capacity(4);
    let mut priority_inputs = Vec::new();
    for group in [
        PositionGroup::Goalkeeper,
        PositionGroup::Defence,
        PositionGroup::Midfield,
        PositionGroup::Attack,
    ] {
        let (code, label, noun) = unit_meta(group);
        let group_players: Vec<&Player> = senior_players
            .iter()
            .copied()
            .filter(|player| position_group(player) == group)
            .collect();
        let group_audits: Vec<&PlayerIdentityAudit> = player_audit
            .iter()
            .filter(|player| player.position_group == code)
            .collect();
        let player_count = group_audits.len() as u16;
        let starter_count = group_audits.iter().filter(|player| player.starter).count() as u16;
        let fit_rating = if group_audits.is_empty() {
            0
        } else {
            (group_audits
                .iter()
                .map(|player| u32::from(player.fit_score))
                .sum::<u32>() as f32
                / group_audits.len() as f32)
                .round() as u8
        };
        let strong_fit = group_audits
            .iter()
            .filter(|player| player.tier == IdentityFitTier::StrongFit)
            .count() as u16;
        let good_fit = group_audits
            .iter()
            .filter(|player| player.tier == IdentityFitTier::GoodFit)
            .count() as u16;
        let misaligned = group_audits
            .iter()
            .filter(|player| player.tier == IdentityFitTier::Neutral)
            .count() as u16;
        let mut specs: Vec<_> = identity_fit_profile(&identity, group)
            .iter()
            .copied()
            .collect();
        specs.sort_by(|first, second| {
            second
                .weight
                .partial_cmp(&first.weight)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| first.label.cmp(second.label))
        });
        let key_attributes: Vec<UnitAttributeExpectation> = specs
            .into_iter()
            .take(2)
            .map(|spec| {
                let average = if group_players.is_empty() {
                    0.0
                } else {
                    let sum: f32 = group_players
                        .iter()
                        .map(|player| fit_attribute_value(player.attributes, spec.code))
                        .sum();
                    ((sum / group_players.len() as f32) * 10.0).round() / 10.0
                };
                let expected = ((fit_baseline.attribute(group, spec.code) + spec.expected_offset)
                    * 10.0)
                    .round()
                    / 10.0;
                UnitAttributeExpectation {
                    code: spec.code.to_string(),
                    label: spec.label.to_string(),
                    average,
                    expected,
                }
            })
            .collect();
        if player_count > 0 {
            priority_inputs.push((code, noun, fit_rating, misaligned, key_attributes.clone()));
        }
        units.push(UnitReadiness {
            group: code.to_string(),
            label: label.to_string(),
            player_count,
            starter_count,
            fit_rating,
            strong_fit,
            good_fit,
            misaligned,
            key_attributes,
        });
    }

    let mut priorities: Vec<(f32, RecruitmentPriority)> = priority_inputs
        .into_iter()
        .map(|(code, noun, fit_rating, misaligned, key_attributes)| {
            let mut deficits: Vec<(&UnitAttributeExpectation, f32)> = key_attributes
                .iter()
                .map(|attribute| (attribute, attribute.expected - attribute.average))
                .collect();
            deficits.sort_by(|first, second| {
                second
                    .1
                    .partial_cmp(&first.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| first.0.label.cmp(&second.0.label))
            });
            let positive_deficit: f32 = deficits.iter().map(|(_, deficit)| deficit.max(0.0)).sum();
            let score = positive_deficit * 12.0
                + f32::from(100u8.saturating_sub(fit_rating)) * 0.35
                + f32::from(misaligned) * 2.5;
            let first = deficits[0];
            let second = deficits[1];
            let headline = if first.1 > 0.3 || second.1 > 0.3 {
                let lacking = if second.1 > 0.3 {
                    format!("{} & {}", first.0.label, second.0.label)
                } else {
                    first.0.label.clone()
                };
                format!(
                    "{noun} need stronger {lacking} ({:.1} vs {:.1}) for {}",
                    first.0.average,
                    first.0.expected,
                    identity.preset.label()
                )
            } else {
                format!(
                    "{noun} can still sharpen {} & {} for {}",
                    first.0.label,
                    second.0.label,
                    identity.preset.label()
                )
            };
            let detail = format!(
                "{} {:.1} vs {:.1} expected · {} {:.1} vs {:.1} · unit fit {}% · {} misaligned",
                first.0.label,
                first.0.average,
                first.0.expected,
                second.0.label,
                second.0.average,
                second.0.expected,
                fit_rating,
                misaligned
            );
            (
                score,
                RecruitmentPriority {
                    group: code.to_string(),
                    unit_label: noun.to_string(),
                    headline,
                    detail,
                    fit_rating,
                    misaligned_count: misaligned,
                },
            )
        })
        .collect();
    priorities.sort_by(|first, second| {
        second
            .0
            .partial_cmp(&first.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| first.1.group.cmp(&second.1.group))
    });
    let priorities: Vec<RecruitmentPriority> = priorities
        .into_iter()
        .take(3)
        .map(|(_, priority)| priority)
        .collect();

    // Positional depth chart mapped to the club's active formation. Every
    // formation slot gets its own row so paired positions (DC x2, MC x2, ST x2)
    // expose both actual starters instead of pushing one into the backup column.
    let active_formation = if club_id == game.user_club_id {
        game.user_tactics.formation
    } else {
        default_formation_for_club(club_id)
    };
    let ordered_starters: Vec<PlayerId> = if club_id == game.user_club_id {
        game.user_starting_xi()
    } else {
        MatchTeam::from_world(
            &game.world,
            club_id,
            Tactics::with_formation(active_formation),
        )
        .map(|team| team.starters)
        .unwrap_or_default()
    };
    let formation_slots = active_formation.slots();
    let mut position_starters: BTreeMap<Position, Vec<PlayerId>> = BTreeMap::new();
    for (index, slot) in formation_slots.iter().enumerate() {
        if let Some(player_id) = ordered_starters.get(index) {
            position_starters
                .entry(slot.position)
                .or_default()
                .push(*player_id);
        }
    }
    let mut slot_counts: BTreeMap<Position, u8> = BTreeMap::new();
    for slot in formation_slots {
        *slot_counts.entry(slot.position).or_default() += 1;
    }
    let academy_players: Vec<&Player> = game
        .world
        .academy_players_of_club(club_id)
        .filter(|player| player.age <= 19)
        .collect();

    // Lock every active starter into their own formation slot first, before
    // choosing backups. That keeps 1ST · STARTER aligned with the real XI.
    let mut first_by_slot: Vec<Option<&Player>> = Vec::with_capacity(formation_slots.len());
    let mut first_positions: BTreeMap<PlayerId, Position> = BTreeMap::new();
    let mut reserved_first: HashSet<PlayerId> = HashSet::new();
    for (index, slot) in formation_slots.iter().enumerate() {
        let position = slot.position;
        let starters_for_position = position_starters
            .get(&position)
            .cloned()
            .unwrap_or_default();
        let actual_starter = ordered_starters
            .get(index)
            .copied()
            .filter(|player_id| !reserved_first.contains(player_id))
            .and_then(|player_id| {
                senior_players
                    .iter()
                    .copied()
                    .find(|player| player.id == player_id)
            });
        let chosen = actual_starter
            .or_else(|| {
                let mut candidates: Vec<&Player> = senior_players
                    .iter()
                    .copied()
                    .filter(|player| {
                        !reserved_first.contains(&player.id)
                            && slot_match(player, position) != SlotMatch::Out
                    })
                    .collect();
                sort_depth_candidates(&mut candidates, position, &starters_for_position);
                candidates.first().copied()
            })
            .or_else(|| {
                let mut candidates: Vec<&Player> = senior_players
                    .iter()
                    .copied()
                    .filter(|player| !reserved_first.contains(&player.id))
                    .collect();
                sort_depth_candidates(&mut candidates, position, &starters_for_position);
                candidates.first().copied()
            });
        if let Some(player) = chosen {
            first_positions.insert(player.id, position);
            reserved_first.insert(player.id);
        }
        first_by_slot.push(chosen);
    }
    let mut selected_ids: HashSet<PlayerId> = reserved_first.clone();
    let mut used_in_slots: HashMap<PlayerId, usize> =
        first_by_slot
            .iter()
            .flatten()
            .fold(HashMap::new(), |mut counts, player| {
                *counts.entry(player.id).or_insert(0) += 1;
                counts
            });
    let mut position_used: BTreeMap<Position, HashSet<PlayerId>> = BTreeMap::new();
    let mut slot_occurrences: BTreeMap<Position, u8> = BTreeMap::new();

    let mut depth_chart = Vec::with_capacity(formation_slots.len());
    for (index, slot) in formation_slots.iter().enumerate() {
        let position = slot.position;
        let slot_count = slot_counts.get(&position).copied().unwrap_or(1);
        let slot_number = {
            let entry = slot_occurrences.entry(position).or_insert(0);
            *entry = entry.saturating_add(1);
            *entry
        };
        let starters_for_position = position_starters
            .get(&position)
            .cloned()
            .unwrap_or_default();
        let matching_senior: Vec<&Player> = senior_players
            .iter()
            .copied()
            .filter(|player| slot_match(player, position) != SlotMatch::Out)
            .collect();
        let options_count = matching_senior.len() as u16;
        let required_options = required_depth_options(slot_count);
        let Some(first_player) = first_by_slot.get(index).copied().flatten() else {
            depth_chart.push(DepthChartSlot {
                position,
                slot_count,
                slot_number,
                options_count,
                thin: options_count < required_options,
                first: None,
                second: None,
                third: None,
            });
            continue;
        };
        let first = depth_candidate(
            game,
            first_player,
            position,
            &identity,
            &fit_baseline,
            false,
            slot_match(first_player, position),
            None,
            false,
        );
        let mut row_ids: HashSet<PlayerId> = HashSet::new();
        row_ids.insert(first_player.id);

        let second = if let Some(player) = pick_unused_depth_normal(
            &senior_players,
            position,
            &starters_for_position,
            &selected_ids,
            &row_ids,
        ) {
            let shared_cover = used_in_slots.get(&player.id).copied().unwrap_or(0) > 0;
            selected_ids.insert(player.id);
            row_ids.insert(player.id);
            position_used.entry(position).or_default().insert(player.id);
            *used_in_slots.entry(player.id).or_insert(0) += 1;
            Some(depth_candidate(
                game,
                player,
                position,
                &identity,
                &fit_baseline,
                false,
                slot_match(player, position),
                None,
                shared_cover,
            ))
        } else if let Some(player) = pick_reused_depth_normal(
            &senior_players,
            position,
            &starters_for_position,
            &selected_ids,
            &row_ids,
            &first_positions,
            &position_used.get(&position).cloned().unwrap_or_default(),
        ) {
            let shared_cover = used_in_slots.get(&player.id).copied().unwrap_or(0) > 0;
            selected_ids.insert(player.id);
            row_ids.insert(player.id);
            position_used.entry(position).or_default().insert(player.id);
            *used_in_slots.entry(player.id).or_insert(0) += 1;
            Some(depth_candidate(
                game,
                player,
                position,
                &identity,
                &fit_baseline,
                false,
                slot_match(player, position),
                None,
                shared_cover,
            ))
        } else if let Some((player, starter_elsewhere)) = pick_depth_fallback(
            &senior_players,
            position,
            &starters_for_position,
            &row_ids,
            &selected_ids,
            &first_positions,
        ) {
            let shared_cover = used_in_slots.get(&player.id).copied().unwrap_or(0) > 0;
            selected_ids.insert(player.id);
            row_ids.insert(player.id);
            position_used.entry(position).or_default().insert(player.id);
            *used_in_slots.entry(player.id).or_insert(0) += 1;
            Some(depth_candidate(
                game,
                player,
                position,
                &identity,
                &fit_baseline,
                false,
                slot_match(player, position),
                starter_elsewhere,
                shared_cover,
            ))
        } else {
            None
        };

        let third = if let Some(player) = pick_unused_depth_normal(
            &senior_players,
            position,
            &starters_for_position,
            &selected_ids,
            &row_ids,
        ) {
            let shared_cover = used_in_slots.get(&player.id).copied().unwrap_or(0) > 0;
            selected_ids.insert(player.id);
            row_ids.insert(player.id);
            position_used.entry(position).or_default().insert(player.id);
            *used_in_slots.entry(player.id).or_insert(0) += 1;
            Some(depth_candidate(
                game,
                player,
                position,
                &identity,
                &fit_baseline,
                false,
                slot_match(player, position),
                None,
                shared_cover,
            ))
        } else {
            let mut academy: Vec<&Player> = academy_players
                .iter()
                .copied()
                .filter(|player| {
                    slot_match(player, position) != SlotMatch::Out
                        && !row_ids.contains(&player.id)
                        && !selected_ids.contains(&player.id)
                })
                .collect();
            academy.sort_by(|first, second| {
                depth_match_rank(slot_match(first, position))
                    .cmp(&depth_match_rank(slot_match(second, position)))
                    .then_with(|| second.hidden.potential.cmp(&first.hidden.potential))
                    .then_with(|| {
                        second
                            .hidden
                            .current_ability
                            .cmp(&first.hidden.current_ability)
                    })
                    .then_with(|| first.age.cmp(&second.age))
                    .then_with(|| first.name.cmp(&second.name))
            });
            if let Some(player) = academy.first().copied() {
                let shared_cover = used_in_slots.get(&player.id).copied().unwrap_or(0) > 0;
                selected_ids.insert(player.id);
                row_ids.insert(player.id);
                position_used.entry(position).or_default().insert(player.id);
                *used_in_slots.entry(player.id).or_insert(0) += 1;
                Some(depth_candidate(
                    game,
                    player,
                    position,
                    &identity,
                    &fit_baseline,
                    true,
                    slot_match(player, position),
                    None,
                    shared_cover,
                ))
            } else if let Some(player) = pick_reused_depth_normal(
                &senior_players,
                position,
                &starters_for_position,
                &selected_ids,
                &row_ids,
                &first_positions,
                &position_used.get(&position).cloned().unwrap_or_default(),
            ) {
                let shared_cover = used_in_slots.get(&player.id).copied().unwrap_or(0) > 0;
                selected_ids.insert(player.id);
                row_ids.insert(player.id);
                position_used.entry(position).or_default().insert(player.id);
                *used_in_slots.entry(player.id).or_insert(0) += 1;
                Some(depth_candidate(
                    game,
                    player,
                    position,
                    &identity,
                    &fit_baseline,
                    false,
                    slot_match(player, position),
                    None,
                    shared_cover,
                ))
            } else if let Some((player, starter_elsewhere)) = pick_depth_fallback(
                &senior_players,
                position,
                &starters_for_position,
                &row_ids,
                &selected_ids,
                &first_positions,
            ) {
                let shared_cover = used_in_slots.get(&player.id).copied().unwrap_or(0) > 0;
                selected_ids.insert(player.id);
                row_ids.insert(player.id);
                position_used.entry(position).or_default().insert(player.id);
                *used_in_slots.entry(player.id).or_insert(0) += 1;
                Some(depth_candidate(
                    game,
                    player,
                    position,
                    &identity,
                    &fit_baseline,
                    false,
                    slot_match(player, position),
                    starter_elsewhere,
                    shared_cover,
                ))
            } else {
                None
            }
        };

        depth_chart.push(DepthChartSlot {
            position,
            slot_count,
            slot_number,
            options_count,
            thin: options_count < required_options,
            first: Some(first),
            second,
            third,
        });
    }

    let mut horizon_map: BTreeMap<u16, Vec<ContractHorizonPlayer>> = BTreeMap::new();
    for player in &senior_players {
        horizon_map
            .entry(player.contract_expires.year())
            .or_default()
            .push(ContractHorizonPlayer {
                player_id: player.id,
                name: player.name.clone(),
                position: player.position,
                age: player.age,
                starter: starters.contains(&player.id),
                wage: player.wage,
            });
    }
    let contract_horizon: Vec<ContractHorizonGroup> = horizon_map
        .into_iter()
        .map(|(year, mut players)| {
            players.sort_by(|first, second| {
                second
                    .starter
                    .cmp(&first.starter)
                    .then_with(|| second.wage.cmp(&first.wage))
                    .then_with(|| first.name.cmp(&second.name))
            });
            let total = players.len() as u16;
            let starter_count = players.iter().filter(|player| player.starter).count() as u16;
            ContractHorizonGroup {
                year,
                total,
                starters: starter_count,
                players,
            }
        })
        .collect();
    let total_squad = senior_players.len() as u16;
    let le_21 = senior_players
        .iter()
        .filter(|player| player.age <= 21)
        .count() as u16;
    let age_22_29 = senior_players
        .iter()
        .filter(|player| (22..=29).contains(&player.age))
        .count() as u16;
    let age_30_plus = senior_players
        .iter()
        .filter(|player| player.age >= 30)
        .count() as u16;
    let age_profile = SquadAgeProfile {
        le_21,
        age_22_29,
        age_30_plus,
        total: total_squad,
        average_age: if total_squad == 0 {
            0.0
        } else {
            senior_players
                .iter()
                .map(|player| f32::from(player.age))
                .sum::<f32>()
                / f32::from(total_squad)
        },
    };

    let audit_by_player: BTreeMap<PlayerId, (IdentityFitTier, u8)> = player_audit
        .iter()
        .map(|audit| (audit.player_id, (audit.tier, audit.fit_score)))
        .collect();
    let rated_players: Vec<f64> = senior_players
        .iter()
        .filter_map(|player| game.player_stats.get(&player.id))
        .filter(|stats| stats.rating_count > 0)
        .map(|stats| stats.average_rating())
        .collect();
    let squad_average_rating = if rated_players.is_empty() {
        0.0
    } else {
        (rated_players.iter().sum::<f64>() / rated_players.len() as f64) as f32
    };
    let mut wages: Vec<u32> = senior_players.iter().map(|player| player.wage).collect();
    wages.sort_unstable();
    let median_wage = wages.get(wages.len() / 2).copied().unwrap_or(0);
    let mut value_candidates: Vec<WageEfficiencyPlayer> = Vec::new();
    let mut concern_candidates: Vec<(f64, WageEfficiencyPlayer)> = Vec::new();
    for player in &senior_players {
        let stats = game.player_stats.get(&player.id);
        let apps = stats.map_or(0, |line| line.apps);
        let rating = stats.map_or(0.0, |line| line.average_rating());
        let (identity_tier, identity_fit_score) = audit_by_player
            .get(&player.id)
            .copied()
            .unwrap_or((IdentityFitTier::Neutral, 0));
        let wage = player.wage.max(500);
        let value_score = if apps > 0 && rating > 0.0 {
            ((rating - 5.0).max(0.1) * 10_000.0) / f64::from(wage)
        } else {
            0.0
        };
        let base = WageEfficiencyPlayer {
            player_id: player.id,
            name: player.name.clone(),
            position: player.position,
            age: player.age,
            wage,
            apps,
            average_rating: rating,
            identity_tier,
            identity_fit_score,
            value_score,
            flags: Vec::new(),
        };
        if apps >= 3 && rating > 0.0 {
            value_candidates.push(base.clone());
        }
        let mut flags = Vec::new();
        if identity_tier == IdentityFitTier::Neutral {
            flags.push("Misaligned with identity".to_string());
        }
        if apps >= 3
            && rating > 0.0
            && squad_average_rating > 0.0
            && rating < f64::from(squad_average_rating) - 0.15
        {
            flags.push("Below squad average rating".to_string());
        }
        if wage >= median_wage && !flags.is_empty() {
            let mut entry = base;
            entry.flags = flags.clone();
            let mut score = f64::from(wage) / 10_000.0 * (1.0 + flags.len() as f64 * 0.5);
            if apps >= 3 && rating > 0.0 && squad_average_rating > 0.0 {
                score += (f64::from(squad_average_rating) - rating).max(0.0) * 2.5;
            }
            concern_candidates.push((score, entry));
        }
    }
    value_candidates.sort_by(|first, second| {
        second
            .value_score
            .partial_cmp(&first.value_score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| {
                second
                    .average_rating
                    .partial_cmp(&first.average_rating)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| first.wage.cmp(&second.wage))
            .then_with(|| first.name.cmp(&second.name))
    });
    value_candidates.truncate(3);
    concern_candidates.sort_by(|first, second| {
        second
            .0
            .partial_cmp(&first.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| second.1.wage.cmp(&first.1.wage))
            .then_with(|| first.1.name.cmp(&second.1.name))
    });
    let concerns: Vec<WageEfficiencyPlayer> = concern_candidates
        .into_iter()
        .take(3)
        .map(|(_, entry)| entry)
        .collect();
    let wage_efficiency = WageEfficiencySummary {
        top_value: value_candidates,
        concerns,
        squad_average_rating,
        median_wage,
    };

    Ok(ClubAnalytics {
        club_id,
        preset: identity.preset,
        squad_ethos: identity.squad_ethos,
        starting_xi_average_age: ((starting_xi_average_age * 10.0).round() / 10.0),
        u23_starter_percent: ((u23_starter_percent * 10.0).round() / 10.0),
        ethos_alignment: ethos_score,
        overall_fit_rating,
        starting_xi_fit_rating,
        match_log,
        gap_summary,
        units,
        priorities,
        players: player_audit,
        depth_formation: active_formation.code().to_string(),
        depth_chart,
        contract_horizon,
        age_profile,
        wage_efficiency,
    })
}

/// Human-readable tactic summary used by the analytics match log.
pub fn tactic_label(tactics: Tactics) -> String {
    format!(
        "{} · {} · {} · {} · {}",
        tactics.formation.code(),
        tactics.mentality.label(),
        tactics.passing.label(),
        tactics.pressing.label(),
        tactics.marking.label()
    )
}

/// Compact short tactic label, e.g. `Overload / Mixed / High / Man-Marking`.
pub fn tactic_short_label(tactics: Tactics) -> String {
    format!(
        "{} / {} / {} / {}",
        tactics.mentality.label(),
        tactics.passing.label(),
        tactics.pressing.label(),
        tactics.marking.label()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewGameConfig, StopReason};

    fn advance_until_user_match(game: &mut Game) {
        for _ in 0..20 {
            let report = game.advance_day().expect("advance");
            if report.stop == Some(StopReason::UserMatch) && report.user_match.is_some() {
                return;
            }
        }
        panic!("no user match reached");
    }

    #[test]
    fn analytics_builder_returns_match_log_and_squad_audit() {
        let mut game = Game::new(NewGameConfig::default()).expect("game");
        let club_id = game.user_club_id;
        let identity = game.club_identity(club_id);
        game.set_user_identity(
            IdentityPreset::RelentlessAttack,
            None,
            SquadEthos::BalancedCore,
        )
        .expect("identity");
        advance_until_user_match(&mut game);
        let analytics = build_club_analytics(&game, club_id).expect("analytics");
        assert_eq!(analytics.club_id, club_id);
        assert_eq!(analytics.preset, IdentityPreset::RelentlessAttack);
        assert_eq!(analytics.match_log.len(), 1);
        let entry = &analytics.match_log[0];
        assert!(entry.intent_score <= 100);
        assert!(entry.outcome_score <= 100);
        assert!(entry.alignment_score <= 100);
        assert!(!entry.verdict_detail.is_empty());
        assert_eq!(analytics.units.len(), 4);
        assert!(!analytics.priorities.is_empty());
        assert!(analytics.priorities.len() <= 3);
        assert!(analytics
            .priorities
            .iter()
            .any(|priority| !priority.headline.is_empty() && !priority.detail.is_empty()));
        assert!(!analytics.players.is_empty());
        assert!(analytics
            .players
            .windows(2)
            .all(|pair| pair[0].fit_score >= pair[1].fit_score));
        assert!(
            analytics
                .players
                .iter()
                .filter(|player| player.starter)
                .count()
                <= 11
        );
        assert!(analytics.gap_summary.is_some());
        assert!(analytics.ethos_alignment <= 100);
        let _ = identity;

        let active_formation = game.user_tactics.formation;
        assert_eq!(analytics.depth_chart.len(), active_formation.slots().len());
        let mut paired_slots: BTreeMap<Position, Vec<u8>> = BTreeMap::new();
        for slot in &analytics.depth_chart {
            paired_slots
                .entry(slot.position)
                .or_default()
                .push(slot.slot_number);
        }
        for (position, numbers) in &paired_slots {
            let expected: Vec<u8> = (1..=numbers.len() as u8).collect();
            assert_eq!(numbers, &expected, "slot numbers for {position:?} split");
        }
        let first_ids: HashSet<PlayerId> = analytics
            .depth_chart
            .iter()
            .filter_map(|slot| slot.first.as_ref().map(|candidate| candidate.player_id))
            .collect();
        assert_eq!(first_ids.len(), analytics.depth_chart.len());
        for slot in &analytics.depth_chart {
            let expected_options = game
                .world
                .senior_players_of_club(club_id)
                .filter(|player| slot_match(player, slot.position) != SlotMatch::Out)
                .count() as u16;
            assert_eq!(slot.options_count, expected_options);
            assert_eq!(
                slot.thin,
                slot.options_count < required_depth_options(slot.slot_count)
            );
            let is_formation_slot = active_formation
                .slots()
                .iter()
                .any(|formation_slot| formation_slot.position == slot.position);
            assert!(is_formation_slot);
            for candidate in [&slot.first, &slot.second, &slot.third]
                .into_iter()
                .flatten()
            {
                if first_ids.contains(&candidate.player_id)
                    && slot.first.as_ref().map(|first| first.player_id) != Some(candidate.player_id)
                {
                    assert!(candidate.starter_elsewhere.is_some());
                }
                if candidate.out_of_position {
                    assert!(!candidate.is_natural && !candidate.is_secondary);
                }
            }
        }
    }

    #[test]
    fn depth_chart_only_counts_real_primary_and_secondary_positions() {
        assert_eq!(required_depth_options(1), 2);
        assert_eq!(required_depth_options(2), 3);
        assert!(
            crate::default_secondary_positions(Position::LeftBack).contains(&Position::LeftWing)
        );
        assert!(
            !crate::default_secondary_positions(Position::CentreBack).contains(&Position::LeftBack)
        );
        assert!(!crate::default_secondary_positions(Position::CentreBack)
            .contains(&Position::CentreMidfielder));
        assert!(
            crate::default_secondary_positions(Position::CentreMidfielder)
                .contains(&Position::DefensiveMidfielder)
        );
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        let centre_back = world
            .players
            .iter()
            .find(|player| player.position == Position::CentreBack)
            .expect("generated centre-back");
        assert_eq!(slot_match(centre_back, Position::LeftBack), SlotMatch::Out);
        let left_back = world
            .players
            .iter()
            .find(|player| player.position == Position::LeftBack)
            .expect("generated left-back");
        assert_eq!(
            slot_match(left_back, Position::CentreMidfielder),
            SlotMatch::Secondary
        );
    }

    #[test]
    fn depth_chart_reuses_cover_only_when_needed_and_splits_paired_backups() {
        let game = Game::new(NewGameConfig::default()).expect("game");
        let club_id = game.user_club_id;
        let analytics = build_club_analytics(&game, club_id).expect("analytics");
        assert!(analytics.starting_xi_fit_rating <= 100);
        assert!(analytics.overall_fit_rating <= 100);
        assert!(analytics.priorities.iter().all(|priority| {
            !priority.headline.contains("lacks") && priority.headline.contains("for")
        }));

        let mut occurrences: HashMap<PlayerId, usize> = HashMap::new();
        for slot in &analytics.depth_chart {
            for candidate in [&slot.first, &slot.second, &slot.third]
                .into_iter()
                .flatten()
            {
                let seen = occurrences.entry(candidate.player_id).or_insert(0);
                assert_eq!(
                    candidate.shared_cover,
                    *seen > 0,
                    "shared cover flag must mark repeated depth slots"
                );
                *seen += 1;
            }
        }

        let mut by_position: BTreeMap<Position, Vec<&DepthChartSlot>> = BTreeMap::new();
        for slot in &analytics.depth_chart {
            by_position.entry(slot.position).or_default().push(slot);
        }
        for (position, slots) in &by_position {
            if slots.len() != 2 {
                continue;
            }
            let first_pair = (
                slots[0]
                    .second
                    .as_ref()
                    .map(|candidate| candidate.player_id),
                slots[0].third.as_ref().map(|candidate| candidate.player_id),
            );
            let second_pair = (
                slots[1]
                    .second
                    .as_ref()
                    .map(|candidate| candidate.player_id),
                slots[1].third.as_ref().map(|candidate| candidate.player_id),
            );
            if first_pair == second_pair && first_pair.0.is_some() {
                for slot in slots {
                    for candidate in [slot.second.as_ref(), slot.third.as_ref()]
                        .into_iter()
                        .flatten()
                    {
                        assert!(
                            candidate.shared_cover,
                            "identical paired backups for {position:?} must be tagged shared cover"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn tactic_labels_are_readable() {
        use crate::match_engine::{Formation, Mentality, PassingStyle, Pressing};
        let tactics = Tactics::new(
            Formation::FourThreeThree,
            Mentality::Overload,
            PassingStyle::Mixed,
            Pressing::High,
        );
        assert!(tactic_label(tactics).contains("4-3-3"));
        assert!(tactic_short_label(tactics).contains("Overload"));
    }
}
