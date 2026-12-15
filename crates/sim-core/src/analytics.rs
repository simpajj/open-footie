//! Club analytics: post-match intent vs outcome history and a squad identity audit.
//!
//! Everything here is derived from persisted career data; it never mutates the
//! match engine or the squad. The club screen uses it to show whether tactics
//! or execution are the problem, and which position group is furthest from the
//! active identity.

use std::collections::HashSet;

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

/// Complete payload for the Club → Analytics tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClubAnalytics {
    pub club_id: ClubId,
    pub preset: IdentityPreset,
    pub squad_ethos: SquadEthos,
    pub starting_xi_average_age: f32,
    pub u23_starter_percent: f32,
    pub ethos_alignment: u8,
    pub overall_fit_rating: u8,
    pub match_log: Vec<IdentityMatchLogEntry>,
    pub gap_summary: Option<IdentityGapSummary>,
    pub units: Vec<UnitReadiness>,
    pub priorities: Vec<RecruitmentPriority>,
    pub players: Vec<PlayerIdentityAudit>,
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
                format!("{noun} lacks {lacking} for {}", identity.preset.label())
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

    Ok(ClubAnalytics {
        club_id,
        preset: identity.preset,
        squad_ethos: identity.squad_ethos,
        starting_xi_average_age: ((starting_xi_average_age * 10.0).round() / 10.0),
        u23_starter_percent: ((u23_starter_percent * 10.0).round() / 10.0),
        ethos_alignment: ethos_score,
        overall_fit_rating,
        match_log,
        gap_summary,
        units,
        priorities,
        players: player_audit,
    })
}

/// Human-readable tactic summary used by the analytics match log.
pub fn tactic_label(tactics: Tactics) -> String {
    format!(
        "{} · {} · {} · {}",
        tactics.formation.code(),
        tactics.mentality.label(),
        tactics.passing.label(),
        tactics.pressing.label()
    )
}

/// Compact short tactic label, e.g. `Overload / Mixed / High`.
pub fn tactic_short_label(tactics: Tactics) -> String {
    format!(
        "{} / {} / {}",
        tactics.mentality.label(),
        tactics.passing.label(),
        tactics.pressing.label()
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
