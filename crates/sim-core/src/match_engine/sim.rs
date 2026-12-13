//! The minute-by-minute simulation core.
//!
//! One tick is one minute. Within a tick the team in possession either shoots,
//! dribbles, or passes. Everything that is worth showing to a human becomes a
//! [`MatchEvent`]; the maths itself never builds a sentence.

use std::collections::HashMap;

use crate::attributes::{Position, PositionGroup};
use crate::rng::SplitMix64;
use crate::{ClubId, PlayerId};

use super::event::{
    CardReason, EventContext, InjurySeverity, MatchEvent, MatchReport, MatchStats, Score, StatTag,
    TeamMatchStats, TeamSide,
};
use super::tactics::{Mentality, PassingStyle, Tactics};
use super::team::{MatchPlayer, MatchTeam};
use super::zone::Zone;
use super::MatchError;

const MATCH_MINUTES: u8 = 90;
const SECOND_HALF: u8 = 46;
const SUBSTITUTIONS_ALLOWED: u8 = 3;

/// Everything the engine needs to kick off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchConfig {
    pub seed: u64,
    pub home: MatchTeam,
    pub away: MatchTeam,
}

impl MatchConfig {
    pub fn new(seed: u64, home: MatchTeam, away: MatchTeam) -> Self {
        Self { seed, home, away }
    }
}

/// Simulate a complete match in one call.
pub fn simulate_match(config: MatchConfig) -> Result<MatchReport, MatchError> {
    let mut session = MatchSession::new(config)?;
    while !session.core.finished {
        session.core.step_minute();
    }
    Ok(session.into_report())
}

/// A resumable match.
///
/// The session owns the only RNG in the match. Stopping after any minute and
/// resuming later therefore produces exactly the same event stream as one long
/// run. Pausing only freezes the session; it never reseeds it.
#[derive(Debug, Clone)]
pub struct MatchSession {
    core: MatchCore,
    paused: bool,
}

impl MatchSession {
    pub fn new(config: MatchConfig) -> Result<Self, MatchError> {
        let home = TeamRuntime::from_team(&config.home)?;
        let away = TeamRuntime::from_team(&config.away)?;
        let mut rng = SplitMix64::new(config.seed);
        // Football is played by humans, not spreadsheets. A small "form of the
        // day" swing keeps favourites honest and makes giant-killings possible
        // without turning a 20-vs-10 mismatch into a coin flip.
        let home_day = 0.87 + rng.next_f32() * 0.26;
        let away_day = 0.87 + rng.next_f32() * 0.26;
        let mut core = MatchCore {
            seed: config.seed,
            rng,
            home_day,
            away_day,
            minute: 0,
            possession: TeamSide::Home,
            ball_zone: Zone::KICKOFF,
            carrier: None,
            score: (0, 0),
            finished: false,
            highlight_open: false,
            assist_candidate: None,
            direct_focus: None,
            home,
            away,
            events: Vec::with_capacity(256),
        };
        core.emit(MatchEvent::KickOff {
            ctx: EventContext::new(0, Zone::KICKOFF, Some(TeamSide::Home)),
        });
        Ok(Self {
            core,
            paused: false,
        })
    }

    pub fn minute(&self) -> u8 {
        self.core.minute
    }

    pub fn score(&self) -> Score {
        self.core.score
    }

    pub fn is_finished(&self) -> bool {
        self.core.finished
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn pause(&mut self) {
        self.paused = true;
    }

    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Advance exactly one minute and return the events it produced.
    pub fn advance_minute(&mut self) -> Result<Vec<MatchEvent>, MatchError> {
        self.advance_to(self.core.minute.saturating_add(1))
    }

    /// Advance up to and including `target_minute`.
    pub fn advance_to(&mut self, target_minute: u8) -> Result<Vec<MatchEvent>, MatchError> {
        if self.paused {
            return Err(MatchError::Paused);
        }
        let target = target_minute.min(MATCH_MINUTES);
        let start = self.core.events.len();
        while self.core.minute < target && !self.core.finished {
            self.core.step_minute();
        }
        Ok(self.core.events[start..].to_vec())
    }

    /// Change a team's tactical plan. The new instructions take effect from the
    /// next simulated minute.
    pub fn apply_tactics(&mut self, side: TeamSide, tactics: Tactics) -> Result<(), MatchError> {
        if self.core.finished {
            return Err(MatchError::MatchFinished);
        }
        let team = self.core.team_mut(side);
        team.tactics = tactics;
        team.recompute_ratings();
        Ok(())
    }

    /// Bring a bench player on for one of the eleven. The event is appended to
    /// the session's event stream and can be read through [`MatchSession::report`].
    pub fn substitute(
        &mut self,
        side: TeamSide,
        player_off: PlayerId,
        player_on: PlayerId,
    ) -> Result<(), MatchError> {
        if self.core.finished {
            return Err(MatchError::MatchFinished);
        }

        let minute = self.core.minute;
        let zone = self.core.ball_zone;
        let carrier_was_subbed =
            self.core.possession == side && self.core.carrier == Some(player_off);
        {
            let team = self.core.team_mut(side);
            if team.substitutions_left == 0 {
                return Err(MatchError::NoSubstitutionsRemaining);
            }
            let Some(lineup_index) = team
                .lineup
                .iter()
                .position(|index| team.players[*index].id == player_off)
            else {
                return Err(MatchError::PlayerNotInLineup(player_off));
            };
            let Some(bench_index) = team
                .bench
                .iter()
                .position(|index| team.players[*index].id == player_on)
            else {
                return Err(MatchError::PlayerNotOnBench(player_on));
            };

            let incoming = team.bench.remove(bench_index);
            team.lineup[lineup_index] = incoming;
            team.players[incoming].stamina = f32::from(team.players[incoming].fitness);
            team.substitutions_left -= 1;
            team.stats.substitutions += 1;
            team.recompute_ratings();
        }
        if carrier_was_subbed {
            self.core.carrier = Some(player_on);
        }

        self.core.emit(MatchEvent::Substitution {
            ctx: EventContext::new(minute, zone, Some(side)),
            player_off,
            player_on,
        });
        Ok(())
    }

    /// Snapshot the match so far. Clones the event stream so the session can
    /// continue afterwards.
    pub fn report(&self) -> MatchReport {
        self.core.snapshot()
    }

    /// Consume the session and return its report.
    pub fn into_report(self) -> MatchReport {
        self.core.into_report()
    }
}

#[derive(Debug, Clone)]
struct MatchCore {
    seed: u64,
    rng: SplitMix64,
    home_day: f32,
    away_day: f32,
    minute: u8,
    possession: TeamSide,
    ball_zone: Zone,
    carrier: Option<PlayerId>,
    score: Score,
    finished: bool,
    highlight_open: bool,
    assist_candidate: Option<(TeamSide, PlayerId)>,
    direct_focus: Option<TeamSide>,
    home: TeamRuntime,
    away: TeamRuntime,
    events: Vec<MatchEvent>,
}

impl MatchCore {
    fn step_minute(&mut self) {
        if self.finished {
            return;
        }
        self.minute += 1;

        if self.minute == SECOND_HALF {
            self.possession = TeamSide::Away;
            self.ball_zone = Zone::KICKOFF;
            self.carrier = None;
            self.highlight_open = false;
            self.assist_candidate = None;
            self.direct_focus = None;
            self.emit(MatchEvent::KickOff {
                ctx: EventContext::new(SECOND_HALF, Zone::KICKOFF, Some(TeamSide::Away)),
            });
        }

        self.drain_stamina(TeamSide::Home);
        self.drain_stamina(TeamSide::Away);
        self.maybe_injury(TeamSide::Home);
        self.maybe_injury(TeamSide::Away);

        // A minute contains two possession beats. Keeping the clock at one
        // minute per tick means a UI can pause on any minute boundary, while the
        // extra beat gives the event stream enough passing and shooting volume.
        self.team_mut(self.possession).stats.possession_ticks += 1;
        for _ in 0..2 {
            if self.finished {
                break;
            }
            self.resolve_possession();
        }

        if self.minute >= MATCH_MINUTES {
            self.finished = true;
            self.highlight_open = false;
            self.emit(MatchEvent::FullTime {
                ctx: EventContext::new(self.minute, self.ball_zone, None),
                home_goals: self.score.0,
                away_goals: self.score.1,
            });
        }
    }

    fn resolve_possession(&mut self) {
        let side = self.possession;
        let progress = self.team_progress(side);

        if progress >= 1 {
            let chance = self.shot_chance(side, progress);
            if self.rng.chance_f32(chance) {
                self.take_shot(side, progress);
                return;
            }
        }

        if self.rng.chance_f32(self.dribble_chance(side, progress)) {
            self.take_dribble(side, progress);
        } else {
            self.take_pass(side, progress);
        }
    }

    fn take_pass(&mut self, side: TeamSide, progress: u8) {
        let minute = self.minute;
        let zone = self.ball_zone;
        let other = side.other();
        let lane = self.team_lane(side, zone.lane);
        let carrier = self.carrier;
        let highlight_open = self.highlight_open;

        let result = match side {
            TeamSide::Home => resolve_pass(
                &mut self.rng,
                &mut self.home,
                &mut self.away,
                progress,
                lane,
                carrier,
                highlight_open,
            ),
            TeamSide::Away => resolve_pass(
                &mut self.rng,
                &mut self.away,
                &mut self.home,
                progress,
                lane,
                carrier,
                highlight_open,
            ),
        };

        if result.start_highlight {
            self.events.push(MatchEvent::HighlightStart {
                ctx: EventContext::new(minute, zone, Some(side)),
            });
            self.highlight_open = true;
        }

        self.events.push(MatchEvent::Pass {
            ctx: EventContext::new(minute, zone, Some(side)).with_tags(result.tags.clone()),
            from: result.from,
            to: result.to,
            completed: result.completed,
            interceptor: result.interceptor,
        });

        if let Some(card) = result.card {
            self.apply_card(other, card, minute, zone);
        }

        if result.completed {
            let new_zone = zone_for_team(side, result.new_progress, result.new_lane);
            self.ball_zone = new_zone;
            self.carrier = Some(result.to);
            self.assist_candidate = Some((side, result.from));
            self.direct_focus = if result.direct { Some(side) } else { None };
        } else if result.foul {
            self.carrier = Some(result.from);
            self.assist_candidate = None;
            self.direct_focus = None;
        } else {
            self.possession = other;
            self.carrier = result.interceptor;
            self.highlight_open = false;
            self.assist_candidate = None;
            self.direct_focus = None;
        }
    }

    fn take_dribble(&mut self, side: TeamSide, progress: u8) {
        let minute = self.minute;
        let zone = self.ball_zone;
        let other = side.other();
        let lane = self.team_lane(side, zone.lane);
        let carrier = self.carrier;
        let highlight_open = self.highlight_open;

        let result = match side {
            TeamSide::Home => resolve_dribble(
                &mut self.rng,
                &mut self.home,
                &mut self.away,
                progress,
                lane,
                carrier,
                highlight_open,
            ),
            TeamSide::Away => resolve_dribble(
                &mut self.rng,
                &mut self.away,
                &mut self.home,
                progress,
                lane,
                carrier,
                highlight_open,
            ),
        };

        if result.start_highlight {
            self.events.push(MatchEvent::HighlightStart {
                ctx: EventContext::new(minute, zone, Some(side)),
            });
            self.highlight_open = true;
        }

        self.events.push(MatchEvent::Dribble {
            ctx: EventContext::new(minute, zone, Some(side)).with_tags(result.tags.clone()),
            player: result.player,
            completed: result.completed,
            tackler: result.tackler,
        });

        if let Some(card) = result.card {
            self.apply_card(other, card, minute, zone);
        }

        if result.completed {
            let new_zone = zone_for_team(side, result.new_progress, result.new_lane);
            self.ball_zone = new_zone;
            self.carrier = Some(result.player);
            self.assist_candidate = None;
            self.direct_focus = None;
        } else if result.foul {
            self.carrier = Some(result.player);
            self.assist_candidate = None;
            self.direct_focus = None;
        } else {
            self.possession = other;
            self.carrier = result.tackler;
            self.highlight_open = false;
            self.assist_candidate = None;
            self.direct_focus = None;
        }
    }

    fn take_shot(&mut self, side: TeamSide, progress: u8) {
        let minute = self.minute;
        let zone = self.ball_zone;
        let other = side.other();
        let lane = self.team_lane(side, zone.lane);
        let carrier = self.carrier;
        let highlight_open = self.highlight_open;
        let direct_focus = self.direct_focus;
        let assist_candidate = self.assist_candidate;

        let result = match side {
            TeamSide::Home => resolve_shot(
                &mut self.rng,
                &mut self.home,
                &mut self.away,
                side,
                progress,
                lane,
                carrier,
                direct_focus,
                highlight_open,
                self.home_day,
                self.away_day,
            ),
            TeamSide::Away => resolve_shot(
                &mut self.rng,
                &mut self.away,
                &mut self.home,
                side,
                progress,
                lane,
                carrier,
                direct_focus,
                highlight_open,
                self.away_day,
                self.home_day,
            ),
        };

        if result.start_highlight {
            self.events.push(MatchEvent::HighlightStart {
                ctx: EventContext::new(minute, zone, Some(side)),
            });
            self.highlight_open = true;
        }

        let ctx = EventContext::new(minute, zone, Some(side)).with_tags(result.tags.clone());
        match result.outcome {
            ShotOutcome::Goal => {
                self.score = match side {
                    TeamSide::Home => (self.score.0 + 1, self.score.1),
                    TeamSide::Away => (self.score.0, self.score.1 + 1),
                };
                self.events.push(MatchEvent::ShotOnTarget {
                    ctx: ctx.clone(),
                    shooter: result.shooter,
                    xg: result.xg,
                });
                let assist = match assist_candidate {
                    Some((passer_side, passer))
                        if passer_side == side && passer != result.shooter =>
                    {
                        Some(passer)
                    }
                    _ => None,
                };
                self.events.push(MatchEvent::Goal {
                    ctx,
                    scorer: result.shooter,
                    assist,
                    score: self.score,
                    xg: result.xg,
                });
                self.possession = other;
                self.ball_zone = Zone::KICKOFF;
                self.carrier = None;
                self.highlight_open = false;
                self.assist_candidate = None;
                self.direct_focus = None;
            }
            ShotOutcome::Saved => {
                self.events.push(MatchEvent::ShotOnTarget {
                    ctx: ctx.clone(),
                    shooter: result.shooter,
                    xg: result.xg,
                });
                self.events.push(MatchEvent::Save {
                    ctx,
                    keeper: result.keeper,
                    shooter: result.shooter,
                    xg: result.xg,
                });
                self.possession = other;
                self.ball_zone = zone_for_team(other, 0, 1);
                self.carrier = Some(result.keeper);
                self.highlight_open = false;
                self.assist_candidate = None;
                self.direct_focus = None;
            }
            ShotOutcome::OffTarget => {
                self.events.push(MatchEvent::ShotOffTarget {
                    ctx,
                    shooter: result.shooter,
                    xg: result.xg,
                });
                self.possession = other;
                self.ball_zone = zone_for_team(other, 1, 1);
                self.carrier = None;
                self.highlight_open = false;
                self.assist_candidate = None;
                self.direct_focus = None;
            }
            ShotOutcome::Woodwork => {
                self.events.push(MatchEvent::Woodwork {
                    ctx,
                    shooter: result.shooter,
                    xg: result.xg,
                });
                self.possession = other;
                self.ball_zone = zone_for_team(other, 1, 1);
                self.carrier = None;
                self.highlight_open = false;
                self.assist_candidate = None;
                self.direct_focus = None;
            }
        }
    }

    fn apply_card(&mut self, side: TeamSide, card: CardDecision, minute: u8, zone: Zone) {
        let player_index = card.player_index;
        let carrier_is_carded = self.possession == side
            && self
                .carrier
                .is_some_and(|id| id == self.team(side).players[player_index].id);
        let (player_id, was_sent_off) = {
            let team = self.team_mut(side);
            if team.players[player_index].sent_off {
                return;
            }
            let player_id = team.players[player_index].id;
            if card.red {
                team.players[player_index].sent_off = true;
                team.stats.red_cards += 1;
                team.lineup.retain(|index| *index != player_index);
                team.recompute_ratings();
            } else {
                team.players[player_index].yellow =
                    team.players[player_index].yellow.saturating_add(1).min(2);
                team.stats.yellow_cards += 1;
            }
            (player_id, card.red)
        };
        if carrier_is_carded && was_sent_off {
            self.carrier = None;
        }

        let reason = if card.second_yellow {
            CardReason::SecondYellow
        } else if card.red {
            CardReason::SeriousFoul
        } else {
            CardReason::Foul
        };
        let ctx = EventContext::new(minute, zone, Some(side));
        if card.red {
            self.events.push(MatchEvent::RedCard {
                ctx,
                player: player_id,
                reason,
            });
        } else {
            self.events.push(MatchEvent::YellowCard {
                ctx,
                player: player_id,
                reason,
            });
        }
    }

    fn maybe_injury(&mut self, side: TeamSide) {
        let minute = self.minute;
        let zone = self.ball_zone;
        let severity = {
            let (team, rng) = match side {
                TeamSide::Home => (&mut self.home, &mut self.rng),
                TeamSide::Away => (&mut self.away, &mut self.rng),
            };
            let count = team.lineup.len();
            if count == 0 {
                return;
            }
            let avg_proneness = team
                .lineup
                .iter()
                .map(|index| f32::from(team.players[*index].injury_proneness))
                .sum::<f32>()
                / count as f32;
            let fatigue = 1.0 + (1.0 - team.stamina_factor()) * 0.8;
            let chance = 0.0011 * (0.55 + avg_proneness / 20.0) * fatigue;
            if !rng.chance_f32(chance) {
                return;
            }

            let weights: Vec<(usize, f32)> = team
                .lineup
                .iter()
                .copied()
                .filter(|index| !team.players[*index].injured)
                .map(|index| {
                    let player = &team.players[index];
                    let weight = f32::from(player.injury_proneness).max(1.0)
                        * (1.4 - player.stamina / 100.0).max(0.2);
                    (index, weight)
                })
                .collect();
            let Some(index) = pick_index(rng, &weights) else {
                return;
            };

            let severity = if rng.chance_f32(0.06) {
                InjurySeverity::Serious
            } else if rng.chance_f32(0.45) {
                InjurySeverity::Minor
            } else {
                InjurySeverity::Knock
            };
            let damage = match severity {
                InjurySeverity::Knock => 7.0,
                InjurySeverity::Minor => 18.0,
                InjurySeverity::Serious => 35.0,
            };
            let player = &mut team.players[index];
            player.injured = true;
            player.stamina = (player.stamina - damage).max(0.0);
            team.stats.injuries += 1;
            (player.id, severity)
        };

        self.events.push(MatchEvent::Injury {
            ctx: EventContext::new(minute, zone, Some(side)),
            player: severity.0,
            severity: severity.1,
        });
    }

    fn drain_stamina(&mut self, side: TeamSide) {
        let possession = self.possession == side;
        match side {
            TeamSide::Home => self.home.drain_stamina(&mut self.rng, possession),
            TeamSide::Away => self.away.drain_stamina(&mut self.rng, possession),
        }
    }

    fn shot_chance(&self, side: TeamSide, progress: u8) -> f32 {
        let other = side.other();
        let base = match progress {
            1 => 0.011,
            2 => 0.046,
            3 => 0.155,
            4 => 0.590,
            _ => 0.0,
        };
        let attack = self.effective_attack(side);
        let defence = self.effective_defence(other);
        let ratio = ((attack + 0.22) / (defence + 0.22)).powf(0.42);
        let team = self.team(side);
        let opponent = self.team(other);
        let style = team.tactics.passing;
        let mentality = team.tactics.mentality;
        let block = opponent.tactics.pressing.chance_quality();
        let fatigue = 0.80 + 0.20 * team.stamina_factor();
        (base
            * ratio
            * mentality.shot_bias()
            * style.shot_bias()
            * block
            * fatigue
            * if style.is_direct() { 1.05 } else { 1.0 })
        .clamp(0.0, 0.90)
    }

    fn dribble_chance(&self, side: TeamSide, progress: u8) -> f32 {
        let team = self.team(side);
        let style = team.tactics.passing;
        let mentality = team.tactics.mentality;
        let base = match style {
            PassingStyle::Short => 0.13,
            PassingStyle::Mixed => 0.18,
            PassingStyle::Direct => 0.22,
        };
        let pace_bonus = team.ratings.pace * 0.06;
        let chaos = if mentality == Mentality::Overload {
            0.045
        } else {
            0.0
        };
        let own_half = if progress == 0 { -0.06 } else { 0.0 };
        (base + pace_bonus + chaos + own_half).clamp(0.03, 0.38)
    }

    fn effective_attack(&self, side: TeamSide) -> f32 {
        let base = self.team(side).ratings.attack;
        let day = match side {
            TeamSide::Home => self.home_day,
            TeamSide::Away => self.away_day,
        };
        if side == TeamSide::Home {
            base * 1.30 * day
        } else {
            base * day
        }
    }

    fn effective_defence(&self, side: TeamSide) -> f32 {
        let base = self.team(side).ratings.defence;
        let day = match side {
            TeamSide::Home => self.home_day,
            TeamSide::Away => self.away_day,
        };
        if side == TeamSide::Home {
            base * 1.10 * day
        } else {
            base * day
        }
    }

    fn team_progress(&self, side: TeamSide) -> u8 {
        match side {
            TeamSide::Home => self.ball_zone.length,
            TeamSide::Away => 4 - self.ball_zone.length,
        }
    }

    fn team_lane(&self, side: TeamSide, lane: u8) -> u8 {
        match side {
            TeamSide::Home => lane,
            TeamSide::Away => 2 - lane,
        }
    }

    fn team(&self, side: TeamSide) -> &TeamRuntime {
        match side {
            TeamSide::Home => &self.home,
            TeamSide::Away => &self.away,
        }
    }

    fn team_mut(&mut self, side: TeamSide) -> &mut TeamRuntime {
        match side {
            TeamSide::Home => &mut self.home,
            TeamSide::Away => &mut self.away,
        }
    }

    fn emit(&mut self, event: MatchEvent) {
        self.events.push(event);
    }

    fn snapshot_stats(&self) -> MatchStats {
        let mut stats = MatchStats {
            home: self.home.stats.clone(),
            away: self.away.stats.clone(),
        };
        stats.home.goals = self.score.0;
        stats.away.goals = self.score.1;
        stats.home.average_stamina_end = self.home.average_stamina();
        stats.away.average_stamina_end = self.away.average_stamina();
        stats
    }

    fn snapshot(&self) -> MatchReport {
        MatchReport {
            seed: self.seed,
            home_club_id: self.home.club_id,
            away_club_id: self.away.club_id,
            home_name: self.home.name.clone(),
            away_name: self.away.name.clone(),
            home_goals: self.score.0,
            away_goals: self.score.1,
            minute: self.minute,
            finished: self.finished,
            events: self.events.clone(),
            stats: self.snapshot_stats(),
        }
    }

    fn into_report(self) -> MatchReport {
        let stats = {
            let mut stats = MatchStats {
                home: self.home.stats.clone(),
                away: self.away.stats.clone(),
            };
            stats.home.goals = self.score.0;
            stats.away.goals = self.score.1;
            stats.home.average_stamina_end = self.home.average_stamina();
            stats.away.average_stamina_end = self.away.average_stamina();
            stats
        };
        MatchReport {
            seed: self.seed,
            home_club_id: self.home.club_id,
            away_club_id: self.away.club_id,
            home_name: self.home.name,
            away_name: self.away.name,
            home_goals: self.score.0,
            away_goals: self.score.1,
            minute: self.minute,
            finished: self.finished,
            events: self.events,
            stats,
        }
    }
}

fn zone_for_team(side: TeamSide, progress: u8, team_lane: u8) -> Zone {
    match side {
        TeamSide::Home => Zone::clamped(progress as i16, team_lane as i16),
        TeamSide::Away => Zone::clamped((4 - progress) as i16, (2 - team_lane) as i16),
    }
}

fn position_lane(position: Position) -> u8 {
    match position {
        Position::LeftBack | Position::LeftWing => 0,
        Position::RightBack | Position::RightWing => 2,
        _ => 1,
    }
}

fn lane_fit(player_lane: u8, target_lane: u8) -> f32 {
    let distance = u8::abs_diff(player_lane, target_lane);
    match distance {
        0 => 1.0,
        1 => 0.75,
        _ => 0.50,
    }
}

fn progress_fit(position: Position, progress: u8) -> f32 {
    match position.group() {
        PositionGroup::Goalkeeper => match progress {
            0 => 4.0,
            1 => 0.15,
            _ => 0.01,
        },
        PositionGroup::Defence => match progress {
            0 => 2.0,
            1 => 2.2,
            2 => 1.2,
            3 => 0.30,
            _ => 0.12,
        },
        PositionGroup::Midfield => match progress {
            0 => 0.8,
            1 => 1.4,
            2 => 2.2,
            3 => 1.8,
            _ => 1.0,
        },
        PositionGroup::Attack => match progress {
            0 => 0.05,
            1 => 0.15,
            2 => 1.0,
            3 => 2.0,
            _ => 2.8,
        },
    }
}

fn pick_index(rng: &mut SplitMix64, weights: &[(usize, f32)]) -> Option<usize> {
    if weights.is_empty() {
        return None;
    }
    let total: f32 = weights.iter().map(|(_, weight)| weight.max(0.0)).sum();
    if !total.is_finite() || total <= f32::EPSILON {
        return weights.first().map(|(index, _)| *index);
    }
    let mut roll = rng.next_f32() * total;
    for (index, weight) in weights {
        let weight = weight.max(0.0);
        if roll < weight {
            return Some(*index);
        }
        roll -= weight;
    }
    weights.last().map(|(index, _)| *index)
}

fn carrier_index(team: &TeamRuntime, carrier: Option<PlayerId>) -> Option<usize> {
    let carrier = carrier?;
    team.lineup
        .iter()
        .copied()
        .find(|index| team.players[*index].id == carrier)
}

fn select_actor(rng: &mut SplitMix64, team: &TeamRuntime, progress: u8, lane: u8) -> usize {
    let weights: Vec<(usize, f32)> = team
        .lineup
        .iter()
        .copied()
        .map(|index| {
            let player = &team.players[index];
            let weight = progress_fit(player.position, progress)
                * lane_fit(position_lane(player.position), lane)
                * (0.30 + player.engine_quality())
                * player.effectiveness()
                + 0.001;
            (index, weight)
        })
        .collect();
    pick_index(rng, &weights).unwrap_or(team.lineup[0])
}

fn select_pass_target(
    rng: &mut SplitMix64,
    team: &TeamRuntime,
    passer_index: usize,
    new_progress: u8,
    lane: u8,
) -> Option<usize> {
    let style = team.tactics.passing;
    let weights: Vec<(usize, f32)> = team
        .lineup
        .iter()
        .copied()
        .filter(|index| *index != passer_index)
        .map(|index| {
            let player = &team.players[index];
            let mut weight = progress_fit(player.position, new_progress)
                * lane_fit(position_lane(player.position), lane)
                * (0.35 + player.engine_quality());
            if style.is_direct() && player.position.group() == PositionGroup::Attack {
                let pace = (f32::from(player.attributes.pace) / 20.0 - 0.5).max(0.0);
                let strength = (f32::from(player.attributes.strength) / 20.0 - 0.5).max(0.0);
                weight *= 1.0 + 0.80 * pace + 0.65 * strength;
            }
            if style == PassingStyle::Short && player.position.group() == PositionGroup::Midfield {
                weight *= 1.08;
            }
            (index, weight.max(0.001))
        })
        .collect();
    pick_index(rng, &weights)
}

fn select_defender(
    rng: &mut SplitMix64,
    team: &TeamRuntime,
    attacking_progress: u8,
    lane: u8,
) -> usize {
    let defending_progress = 4 - attacking_progress.min(4);
    let weights: Vec<(usize, f32)> = team
        .lineup
        .iter()
        .copied()
        .map(|index| {
            let player = &team.players[index];
            let role_fit = progress_fit(player.position, defending_progress);
            let keeper_note = if player.position == Position::Goalkeeper {
                if attacking_progress >= 4 {
                    0.8
                } else {
                    0.02
                }
            } else {
                1.0
            };
            let ability = 0.50 * f32::from(player.attributes.tackling) / 20.0
                + 0.28 * f32::from(player.attributes.marking) / 20.0
                + 0.22 * f32::from(player.attributes.work_rate) / 20.0;
            let weight = role_fit
                * lane_fit(position_lane(player.position), lane)
                * (0.35 + ability)
                * player.effectiveness()
                * keeper_note
                + 0.001;
            (index, weight)
        })
        .collect();
    pick_index(rng, &weights).unwrap_or(team.lineup[0])
}

fn best_keeper(team: &TeamRuntime) -> Option<usize> {
    team.lineup
        .iter()
        .copied()
        .filter(|index| team.players[*index].position == Position::Goalkeeper)
        .max_by(|first, second| {
            keeper_quality(&team.players[*first])
                .partial_cmp(&keeper_quality(&team.players[*second]))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .or_else(|| {
            team.lineup.iter().copied().max_by(|first, second| {
                f32::from(team.players[*first].attributes.goalkeeping)
                    .partial_cmp(&f32::from(team.players[*second].attributes.goalkeeping))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        })
}

fn keeper_quality(player: &RuntimePlayer) -> f32 {
    (0.80 * f32::from(player.attributes.goalkeeping) / 20.0
        + 0.20 * f32::from(player.attributes.decisions) / 20.0)
        * player.effectiveness()
}

fn plan_pass_progress(
    rng: &mut SplitMix64,
    progress: u8,
    style: PassingStyle,
    mentality: Mentality,
) -> u8 {
    if progress >= 4 {
        return if rng.chance_f32(0.35) { 4 } else { 3 };
    }
    let (forward, backward) = match style {
        PassingStyle::Short => (0.34, 0.20),
        PassingStyle::Mixed => (0.48, 0.15),
        PassingStyle::Direct => (0.62, 0.11),
    };
    let forward = (forward * mentality.progression_bias()).min(0.90);
    let roll = rng.next_f32();
    if roll < forward {
        let extra = style.is_direct() && rng.chance_f32(0.22);
        (progress + if extra { 2 } else { 1 }).min(4)
    } else if roll < forward + backward && progress > 0 {
        progress - 1
    } else {
        progress
    }
}

struct PassResult {
    from: PlayerId,
    to: PlayerId,
    completed: bool,
    interceptor: Option<PlayerId>,
    foul: bool,
    card: Option<CardDecision>,
    new_progress: u8,
    new_lane: u8,
    start_highlight: bool,
    tags: Vec<StatTag>,
    direct: bool,
}

#[allow(clippy::too_many_arguments)]
fn resolve_pass(
    rng: &mut SplitMix64,
    team: &mut TeamRuntime,
    opponent: &mut TeamRuntime,
    progress: u8,
    lane: u8,
    carrier: Option<PlayerId>,
    highlight_open: bool,
) -> PassResult {
    let style = team.tactics.passing;
    let mentality = team.tactics.mentality;
    let passer_index =
        carrier_index(team, carrier).unwrap_or_else(|| select_actor(rng, team, progress, lane));
    let passer_id = team.players[passer_index].id;
    let passer_passing = f32::from(team.players[passer_index].attributes.passing) / 20.0;
    let passer_vision = f32::from(team.players[passer_index].attributes.vision) / 20.0;

    let new_progress = plan_pass_progress(rng, progress, style, mentality);
    let formation_width = team.tactics.formation.width();
    let new_lane = if rng.chance_f32(0.58 + 0.12 * formation_width) {
        lane
    } else if rng.chance_f32(0.5) {
        0
    } else {
        2
    };

    let Some(target_index) = select_pass_target(rng, team, passer_index, new_progress, new_lane)
    else {
        // There is always a teammate in a valid XI, but stay defensive if a
        // hand-built team somehow has nobody.
        return PassResult {
            from: passer_id,
            to: passer_id,
            completed: false,
            interceptor: None,
            foul: false,
            card: None,
            new_progress: progress,
            new_lane: lane,
            start_highlight: false,
            tags: vec![StatTag::Error],
            direct: style.is_direct(),
        };
    };

    let target_id = team.players[target_index].id;
    let target_is_forward = team.players[target_index].position.group() == PositionGroup::Attack;
    let target_control = (f32::from(team.players[target_index].attributes.composure)
        + f32::from(team.players[target_index].attributes.dribbling))
        / 40.0;
    let target_strength = f32::from(team.players[target_index].attributes.strength) / 20.0;

    let opponent_pressing = opponent.tactics.pressing;
    let opponent_defence = opponent.ratings.defence;
    let own_stamina = team.stamina_factor();
    let midfield_edge = team.ratings.midfield - opponent.ratings.midfield;
    let extra_midfielder = f32::from(team.tactics.formation.midfielders()) - 4.0;

    let mut completion = 0.855
        + (passer_passing - 0.5) * 0.11
        + (passer_vision - 0.5) * 0.04
        + (target_control - 0.5) * 0.03
        - (opponent_defence - 0.5) * 0.13
        - (opponent_pressing.pass_pressure() - 1.0) * 0.35
        + style.completion_bonus()
        + mentality.completion_bias()
        + midfield_edge * 0.06
        + extra_midfielder * 0.015
        + (own_stamina - 0.80) * 0.08;
    if style.is_direct() && target_is_forward {
        completion += 0.020 + 0.030 * target_strength;
    }
    let completed = rng.chance_f32(completion.clamp(0.40, 0.96));

    let mut tags = Vec::new();
    if style.is_direct() && new_progress >= progress {
        tags.push(StatTag::LongBall);
    }
    if new_progress >= progress + 2 {
        tags.push(StatTag::ThroughBall);
    }
    if completed && new_progress >= 3 {
        tags.push(StatTag::KeyPass);
    }

    team.stats.passes += 1;
    if completed {
        team.stats.passes_completed += 1;
    }

    let mut interceptor = None;
    let mut card = None;
    let mut foul = false;

    if !completed {
        let defender_index = select_defender(rng, opponent, progress, lane);
        let defender_id = opponent.players[defender_index].id;
        let defender_decisions =
            f32::from(opponent.players[defender_index].attributes.decisions) / 20.0;
        let foul_chance = 0.14 * opponent_pressing.foul_bias() * (1.20 - defender_decisions * 0.40);
        if rng.chance_f32(foul_chance) {
            foul = true;
            tags.push(StatTag::Foul);
            opponent.stats.fouls += 1;
            card = roll_card(rng, opponent, defender_index);
            interceptor = Some(defender_id);
        } else {
            opponent.stats.interceptions += 1;
            tags.push(StatTag::Interception);
            interceptor = Some(defender_id);
        }
    }

    PassResult {
        from: passer_id,
        to: target_id,
        completed,
        interceptor,
        foul,
        card,
        new_progress: if completed { new_progress } else { progress },
        new_lane: if completed { new_lane } else { lane },
        start_highlight: completed && new_progress >= 3 && !highlight_open,
        tags,
        direct: style.is_direct() && completed,
    }
}

struct DribbleResult {
    player: PlayerId,
    completed: bool,
    tackler: Option<PlayerId>,
    foul: bool,
    card: Option<CardDecision>,
    new_progress: u8,
    new_lane: u8,
    start_highlight: bool,
    tags: Vec<StatTag>,
}

#[allow(clippy::too_many_arguments)]
fn resolve_dribble(
    rng: &mut SplitMix64,
    team: &mut TeamRuntime,
    opponent: &mut TeamRuntime,
    progress: u8,
    lane: u8,
    carrier: Option<PlayerId>,
    highlight_open: bool,
) -> DribbleResult {
    let dribbler_index =
        carrier_index(team, carrier).unwrap_or_else(|| select_actor(rng, team, progress, lane));
    let dribbler_id = team.players[dribbler_index].id;
    let dribbler_dribbling = f32::from(team.players[dribbler_index].attributes.dribbling) / 20.0;
    let dribbler_pace = f32::from(team.players[dribbler_index].attributes.pace) / 20.0;
    let dribbler_composure = f32::from(team.players[dribbler_index].attributes.composure) / 20.0;

    let defender_index = select_defender(rng, opponent, progress, lane);
    let defender_tackling = f32::from(opponent.players[defender_index].attributes.tackling) / 20.0;
    let defender_marking = f32::from(opponent.players[defender_index].attributes.marking) / 20.0;
    let defender_work_rate =
        f32::from(opponent.players[defender_index].attributes.work_rate) / 20.0;
    let defender_decisions =
        f32::from(opponent.players[defender_index].attributes.decisions) / 20.0;
    let opponent_pressing = opponent.tactics.pressing;

    let attack = 0.55 * dribbler_dribbling
        + 0.25 * dribbler_pace
        + 0.10 * dribbler_composure
        + 0.10 * team.stamina_factor();
    let defence = 0.50 * defender_tackling + 0.30 * defender_marking + 0.20 * defender_work_rate;
    let mut success = 0.52 + (attack - defence) * 0.40
        - (opponent_pressing.pass_pressure() - 1.0) * 0.40
        + (team.stamina_factor() - 0.80) * 0.10
        + if team.tactics.mentality == Mentality::Overload {
            0.03
        } else {
            0.0
        };
    success = success.clamp(0.22, 0.88);
    let completed = rng.chance_f32(success);

    let new_progress = if completed && progress < 4 {
        let extra = rng.chance_f32(0.12 + 0.22 * dribbler_pace);
        (progress + if extra { 2 } else { 1 }).min(4)
    } else {
        progress
    };
    let new_lane = if completed && rng.chance_f32(0.25) {
        if lane == 1 {
            if rng.chance_f32(0.5) {
                0
            } else {
                2
            }
        } else {
            1
        }
    } else {
        lane
    };

    let mut tags = Vec::new();
    if completed && new_progress >= progress + 2 {
        tags.push(StatTag::SoloRun);
    }

    team.stats.dribbles += 1;
    if completed {
        team.stats.dribbles_completed += 1;
    }

    let mut tackler = None;
    let mut card = None;
    let mut foul = false;
    if !completed {
        let defender_id = opponent.players[defender_index].id;
        let foul_chance = 0.16 * opponent_pressing.foul_bias() * (1.20 - defender_decisions * 0.40);
        if rng.chance_f32(foul_chance) {
            foul = true;
            tags.push(StatTag::Foul);
            opponent.stats.fouls += 1;
            card = roll_card(rng, opponent, defender_index);
            tackler = Some(defender_id);
        } else {
            opponent.stats.tackles_won += 1;
            tags.push(StatTag::TackleWon);
            tackler = Some(defender_id);
        }
    }

    DribbleResult {
        player: dribbler_id,
        completed,
        tackler,
        foul,
        card,
        new_progress,
        new_lane,
        start_highlight: completed && new_progress >= 3 && !highlight_open,
        tags,
    }
}

#[derive(Debug, Clone, Copy)]
struct CardDecision {
    player_index: usize,
    red: bool,
    second_yellow: bool,
}

fn roll_card(
    rng: &mut SplitMix64,
    team: &TeamRuntime,
    player_index: usize,
) -> Option<CardDecision> {
    let already_booked = team.players[player_index].yellow > 0;
    let direct_red = rng.chance_f32(0.010);
    let yellow = rng.chance_f32(0.17);
    if direct_red {
        Some(CardDecision {
            player_index,
            red: true,
            second_yellow: false,
        })
    } else if yellow {
        if already_booked {
            Some(CardDecision {
                player_index,
                red: true,
                second_yellow: true,
            })
        } else {
            Some(CardDecision {
                player_index,
                red: false,
                second_yellow: false,
            })
        }
    } else {
        None
    }
}

enum ShotOutcome {
    Goal,
    Saved,
    OffTarget,
    Woodwork,
}

struct ShotResult {
    shooter: PlayerId,
    keeper: PlayerId,
    xg: f32,
    outcome: ShotOutcome,
    start_highlight: bool,
    tags: Vec<StatTag>,
}

#[allow(clippy::too_many_arguments)]
fn resolve_shot(
    rng: &mut SplitMix64,
    team: &mut TeamRuntime,
    opponent: &mut TeamRuntime,
    side: TeamSide,
    progress: u8,
    lane: u8,
    carrier: Option<PlayerId>,
    direct_focus: Option<TeamSide>,
    highlight_open: bool,
    own_day: f32,
    opponent_day: f32,
) -> ShotResult {
    let shooter_index = select_shooter(rng, team, carrier, lane);
    let shooter = &team.players[shooter_index];
    let shooter_id = shooter.id;
    let finishing = f32::from(shooter.attributes.finishing) / 20.0;
    let composure = f32::from(shooter.attributes.composure) / 20.0;
    let strength = f32::from(shooter.attributes.strength) / 20.0;
    let pace = f32::from(shooter.attributes.pace) / 20.0;

    let keeper_index = best_keeper(opponent).unwrap_or(0);
    let keeper = &opponent.players[keeper_index];
    let keeper_id = keeper.id;
    let keeper_skill = keeper_quality(keeper);

    let base_xg = match progress {
        4 if lane == 1 => 0.263,
        4 => 0.179,
        3 if lane == 1 => 0.074,
        3 => 0.052,
        2 => 0.0215,
        1 => 0.0067,
        _ => 0.003,
    };
    let quality = 0.68 + 0.34 * finishing + 0.06 * composure;
    let keeper_factor = 1.02 - 0.18 * keeper_skill;
    let defence_factor = 1.02 - 0.11 * opponent.ratings.defence;
    let stamina_factor = 0.78 + 0.22 * shooter.effectiveness();
    let block_factor = opponent.tactics.pressing.chance_quality();
    let exposure = opponent.tactics.mentality.exposure();
    let home_factor = if side == TeamSide::Home { 1.10 } else { 1.0 };
    let day_factor = (own_day / opponent_day).clamp(0.75, 1.35);
    let direct_bonus =
        if team.tactics.passing.is_direct() && shooter.position.group() == PositionGroup::Attack {
            1.0 + 0.10 * (strength - 0.5).max(0.0) + 0.10 * (pace - 0.5).max(0.0)
        } else {
            1.0
        };
    let xg = (base_xg
        * quality
        * keeper_factor
        * defence_factor
        * stamina_factor
        * block_factor
        * exposure
        * home_factor
        * day_factor
        * team.tactics.formation.attack_factor()
        * direct_bonus)
        .clamp(0.003, 0.80);

    let mut tags = Vec::new();
    if xg >= 0.16 {
        tags.push(StatTag::BigChance);
    }
    if progress <= 2 {
        tags.push(StatTag::LongRange);
    }
    if team.tactics.passing.is_direct() && strength >= 0.70 {
        tags.push(StatTag::Header);
    }
    if direct_focus == Some(side) {
        tags.push(StatTag::CounterAttack);
    }

    team.stats.shots += 1;
    team.stats.xg += xg;

    let outcome = if rng.chance_f32(xg) {
        ShotOutcome::Goal
    } else if rng.chance_f32(0.035) {
        ShotOutcome::Woodwork
    } else {
        let on_target =
            (0.20 + 0.18 * finishing + 0.10 * composure - 0.10 * keeper_skill).clamp(0.18, 0.55);
        if rng.chance_f32(on_target) {
            ShotOutcome::Saved
        } else {
            ShotOutcome::OffTarget
        }
    };

    match outcome {
        ShotOutcome::Goal => {
            team.stats.shots_on_target += 1;
        }
        ShotOutcome::Saved => {
            team.stats.shots_on_target += 1;
            opponent.stats.saves += 1;
        }
        ShotOutcome::Woodwork => {
            team.stats.woodwork += 1;
        }
        ShotOutcome::OffTarget => {}
    }

    ShotResult {
        shooter: shooter_id,
        keeper: keeper_id,
        xg,
        outcome,
        start_highlight: !highlight_open,
        tags,
    }
}

fn select_shooter(
    rng: &mut SplitMix64,
    team: &TeamRuntime,
    carrier: Option<PlayerId>,
    lane: u8,
) -> usize {
    if let Some(index) = carrier_index(team, carrier) {
        let player = &team.players[index];
        if player.position != Position::Goalkeeper && rng.chance_f32(0.62) {
            return index;
        }
    }

    let weights: Vec<(usize, f32)> = team
        .lineup
        .iter()
        .copied()
        .filter(|index| team.players[*index].position != Position::Goalkeeper)
        .map(|index| {
            let player = &team.players[index];
            let weight = progress_fit(player.position, 4)
                * lane_fit(position_lane(player.position), lane)
                * (0.30
                    + 0.55 * f32::from(player.attributes.finishing) / 20.0
                    + 0.20 * f32::from(player.attributes.composure) / 20.0
                    + 0.15 * f32::from(player.attributes.pace) / 20.0)
                * player.effectiveness()
                + 0.001;
            (index, weight)
        })
        .collect();
    pick_index(rng, &weights).unwrap_or(team.lineup[0])
}

#[derive(Debug, Clone)]
struct RuntimePlayer {
    id: PlayerId,
    position: Position,
    attributes: crate::attributes::Attributes,
    form: u8,
    morale: u8,
    fitness: u8,
    injury_proneness: u8,
    stamina: f32,
    yellow: u8,
    injured: bool,
    sent_off: bool,
}

impl RuntimePlayer {
    fn from_match_player(player: &MatchPlayer) -> Self {
        Self {
            id: player.id,
            position: player.position,
            attributes: player.attributes,
            form: player.form,
            morale: player.morale,
            fitness: player.fitness,
            injury_proneness: player.injury_proneness,
            stamina: f32::from(player.fitness),
            yellow: 0,
            injured: false,
            sent_off: false,
        }
    }

    fn engine_quality(&self) -> f32 {
        let ability = f32::from(self.attributes.position_ability(self.position)) / 200.0;
        let form = 0.90 + f32::from(self.form) / 100.0 + (f32::from(self.morale) - 10.0) / 200.0;
        let fitness = 0.85 + f32::from(self.fitness) / 100.0 * 0.15;
        (ability * form * fitness).clamp(0.02, 1.15)
    }

    fn effectiveness(&self) -> f32 {
        let mut value = 0.65 + 0.35 * (self.stamina.max(0.0) / 100.0);
        if self.injured {
            value *= 0.85;
        }
        value
    }
}

#[derive(Debug, Clone)]
struct TeamRuntime {
    club_id: ClubId,
    name: String,
    tactics: Tactics,
    players: Vec<RuntimePlayer>,
    lineup: Vec<usize>,
    bench: Vec<usize>,
    stats: TeamMatchStats,
    substitutions_left: u8,
    ratings: Ratings,
}

impl TeamRuntime {
    fn from_team(team: &MatchTeam) -> Result<Self, MatchError> {
        if team.players.len() < 11 {
            return Err(MatchError::NotEnoughPlayers {
                club_id: team.club_id,
                found: team.players.len(),
            });
        }
        if team.starters.len() != 11 {
            return Err(MatchError::InvalidLineup(format!(
                "{} must start with 11 players, found {}",
                team.name,
                team.starters.len()
            )));
        }

        let players: Vec<RuntimePlayer> = team
            .players
            .iter()
            .map(RuntimePlayer::from_match_player)
            .collect();
        let by_id: HashMap<PlayerId, usize> = players
            .iter()
            .enumerate()
            .map(|(index, player)| (player.id, index))
            .collect();
        if by_id.len() != players.len() {
            return Err(MatchError::InvalidLineup(format!(
                "{} has duplicate player ids",
                team.name
            )));
        }

        let mut lineup = Vec::with_capacity(11);
        for starter in &team.starters {
            let Some(index) = by_id.get(starter).copied() else {
                return Err(MatchError::UnknownPlayer {
                    player_id: *starter,
                });
            };
            if lineup.contains(&index) {
                return Err(MatchError::InvalidLineup(
                    "starting XI contains duplicate players".to_string(),
                ));
            }
            lineup.push(index);
        }
        let bench: Vec<usize> = (0..players.len())
            .filter(|index| !lineup.contains(index))
            .collect();

        let mut runtime = Self {
            club_id: team.club_id,
            name: team.name.clone(),
            tactics: team.tactics,
            players,
            lineup,
            bench,
            stats: TeamMatchStats::default(),
            substitutions_left: SUBSTITUTIONS_ALLOWED,
            ratings: Ratings::default(),
        };
        runtime.recompute_ratings();
        Ok(runtime)
    }

    fn drain_stamina(&mut self, rng: &mut SplitMix64, in_possession: bool) {
        let pressing = self.tactics.pressing.stamina_cost();
        let mentality = self.tactics.mentality.stamina_bias();
        let lineup = self.lineup.clone();
        for index in lineup {
            let player = &mut self.players[index];
            if player.sent_off {
                continue;
            }
            let work_rate = 0.55 + f32::from(player.attributes.work_rate) / 20.0 * 0.90;
            let stamina_attr = 0.75 + f32::from(player.attributes.stamina) / 20.0 * 0.50;
            let jitter = rng.next_f32() * 0.05 - 0.025;
            let possession_cost = if in_possession { 0.0 } else { 0.015 };
            let drain =
                0.26 * pressing * work_rate * mentality * stamina_attr + possession_cost + jitter;
            player.stamina = (player.stamina - drain.max(0.0)).max(0.0);
        }
    }

    fn recompute_ratings(&mut self) {
        self.ratings = Ratings::compute(self);
    }

    fn stamina_factor(&self) -> f32 {
        if self.lineup.is_empty() {
            return 0.0;
        }
        let sum: f32 = self
            .lineup
            .iter()
            .map(|index| self.players[*index].stamina)
            .sum();
        (sum / self.lineup.len() as f32 / 100.0).clamp(0.0, 1.0)
    }

    fn average_stamina(&self) -> f32 {
        if self.lineup.is_empty() {
            return 0.0;
        }
        let sum: f32 = self
            .lineup
            .iter()
            .map(|index| self.players[*index].stamina)
            .sum();
        sum / self.lineup.len() as f32
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Ratings {
    attack: f32,
    midfield: f32,
    defence: f32,
    pace: f32,
}

impl Ratings {
    fn compute(team: &TeamRuntime) -> Self {
        let mut all = Vec::with_capacity(team.lineup.len());
        let mut defence = Vec::new();
        let mut midfield = Vec::new();
        let mut attack = Vec::new();

        for index in &team.lineup {
            let player = &team.players[*index];
            let quality = player.engine_quality();
            all.push(quality);
            match player.position.group() {
                PositionGroup::Goalkeeper => {}
                PositionGroup::Defence => defence.push(quality),
                PositionGroup::Midfield => midfield.push(quality),
                PositionGroup::Attack => attack.push(quality),
            }
        }

        let overall = average(&all);
        let average_defence = average(&defence);
        let average_midfield = average(&midfield);
        let average_attack = average(&attack);

        let formation = team.tactics.formation;
        let attack_quality = (0.55 * average_attack + 0.30 * average_midfield + 0.15 * overall)
            .min(1.20)
            * formation.attack_factor();
        let midfield_quality =
            (0.65 * average_midfield + 0.20 * average_attack + 0.15 * average_defence).min(1.20)
                * formation.midfield_factor();
        let defence_quality = (0.55 * average_defence + 0.20 * average_midfield + 0.25 * overall)
            .min(1.20)
            * formation.defence_factor();

        let attackers: Vec<&RuntimePlayer> = team
            .lineup
            .iter()
            .map(|index| &team.players[*index])
            .filter(|player| player.position.group() == PositionGroup::Attack)
            .collect();
        let pace = if attackers.is_empty() {
            average_attribute(&team.players, &team.lineup, |player| player.attributes.pace)
        } else {
            average_attribute_of(&attackers, |player| player.attributes.pace)
        } / 20.0;

        Self {
            attack: attack_quality,
            midfield: midfield_quality,
            defence: defence_quality,
            pace,
        }
    }
}

fn average(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.35;
    }
    values.iter().sum::<f32>() / values.len() as f32
}

fn average_attribute(
    players: &[RuntimePlayer],
    lineup: &[usize],
    value: impl Fn(&RuntimePlayer) -> u8,
) -> f32 {
    if lineup.is_empty() {
        return 10.0;
    }
    let sum: f32 = lineup
        .iter()
        .map(|index| f32::from(value(&players[*index])))
        .sum();
    sum / lineup.len() as f32
}

fn average_attribute_of(players: &[&RuntimePlayer], value: impl Fn(&RuntimePlayer) -> u8) -> f32 {
    if players.is_empty() {
        return 10.0;
    }
    let sum: f32 = players.iter().map(|player| f32::from(value(player))).sum();
    sum / players.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::match_engine::{Formation, Mentality, PassingStyle, Pressing};

    fn team(rating: u8, tactics: Tactics, club_id: ClubId) -> MatchTeam {
        MatchTeam::uniform(club_id, format!("Team {club_id}"), rating, tactics)
    }

    #[test]
    fn same_seed_produces_identical_reports() {
        let tactics = Tactics::default();
        let config = MatchConfig::new(99, team(14, tactics, 1), team(14, tactics, 2));
        let first = simulate_match(config.clone()).expect("match");
        let second = simulate_match(config).expect("match");
        assert_eq!(first.events, second.events);
        assert_eq!(first.stats, second.stats);
        assert_eq!(first.score(), second.score());
    }

    #[test]
    fn pausing_and_resuming_does_not_change_the_stream() {
        let tactics = Tactics::default();
        let config = MatchConfig::new(1234, team(13, tactics, 1), team(15, tactics, 2));

        let mut straight = MatchSession::new(config.clone()).expect("session");
        straight.advance_to(90).expect("full match");

        let mut paused = MatchSession::new(config).expect("session");
        paused.advance_to(37).expect("first part");
        paused.pause();
        assert!(paused.advance_minute().is_err());
        paused.resume();
        paused.advance_to(90).expect("second part");

        assert_eq!(straight.report().events, paused.report().events);
        assert_eq!(straight.report().stats, paused.report().stats);
    }

    #[test]
    fn tactics_can_be_changed_at_a_pause() {
        let base = Tactics::default();
        let mut session =
            MatchSession::new(MatchConfig::new(5, team(13, base, 1), team(13, base, 2)))
                .expect("session");
        session.advance_to(45).expect("first half");
        let events_before = session.report().events.len();
        session.pause();
        session
            .apply_tactics(
                TeamSide::Home,
                Tactics {
                    formation: Formation::FourThreeThree,
                    mentality: Mentality::Attacking,
                    passing: PassingStyle::Direct,
                    pressing: Pressing::High,
                },
            )
            .expect("tactics");
        session.resume();
        session.advance_to(90).expect("second half");
        let report = session.report();
        assert!(report.events.len() > events_before);
        assert!(report.events.iter().any(|event| event.minute() > 45));
        assert!(
            report.stats.home.average_stamina_end < report.stats.away.average_stamina_end,
            "high pressing should leave the home side more tired"
        );
    }

    #[test]
    fn substitution_swaps_the_lineup_and_emits_an_event() {
        let tactics = Tactics::default();
        let home = team(12, tactics, 1);
        let bench = home.bench();
        let player_on = bench[0];
        let player_off = home.starters[5];
        let mut session =
            MatchSession::new(MatchConfig::new(7, home, team(12, tactics, 2))).expect("session");
        session.advance_to(1).expect("minute one");
        session
            .substitute(TeamSide::Home, player_off, player_on)
            .expect("substitution");
        session.advance_to(90).expect("finish");
        let report = session.report();
        assert!(report.events.iter().any(|event| matches!(
            event,
            MatchEvent::Substitution { player_off: off, player_on: on, .. }
                if *off == player_off && *on == player_on
        )));
        assert_eq!(report.stats.home.substitutions, 1);
        assert!(session
            .substitute(TeamSide::Home, player_off, player_on)
            .is_err());
    }

    #[test]
    fn a_20_rated_attacking_team_reliably_beats_a_10_rated_team() {
        let attacking = Tactics {
            formation: Formation::FourThreeThree,
            mentality: Mentality::Attacking,
            passing: PassingStyle::Mixed,
            pressing: Pressing::Normal,
        };
        let mut strong_wins = 0u32;
        let mut strong_goals = 0u32;
        let mut weak_goals = 0u32;

        for match_index in 0..100u32 {
            // Alternate venues so the result is about quality, not home advantage.
            let strong_at_home = match_index.is_multiple_of(2);
            let config = if strong_at_home {
                MatchConfig::new(
                    u64::from(match_index) + 700,
                    team(20, attacking, 1),
                    team(10, attacking, 2),
                )
            } else {
                MatchConfig::new(
                    u64::from(match_index) + 700,
                    team(10, attacking, 1),
                    team(20, attacking, 2),
                )
            };
            let report = simulate_match(config).expect("match");
            let (strong_home, weak_home) = if strong_at_home {
                (true, false)
            } else {
                (false, true)
            };
            let strong_score = if strong_home {
                report.home_goals
            } else {
                report.away_goals
            };
            let weak_score = if weak_home {
                report.home_goals
            } else {
                report.away_goals
            };
            if strong_score > weak_score {
                strong_wins += 1;
            }
            strong_goals += u32::from(strong_score);
            weak_goals += u32::from(weak_score);
        }

        assert!(
            strong_wins >= 80,
            "a 20-rated side should dominate a 10-rated side, won {strong_wins}/100"
        );
        assert!(
            strong_goals > weak_goals * 3,
            "expected a clear goal difference, got {strong_goals}-{weak_goals}"
        );
    }

    #[test]
    fn high_press_drains_significantly_more_stamina_than_low_press() {
        let high = Tactics {
            pressing: Pressing::High,
            ..Tactics::default()
        };
        let low = Tactics {
            pressing: Pressing::Low,
            ..Tactics::default()
        };
        let mut high_stamina = 0.0f32;
        let mut low_stamina = 0.0f32;

        for match_index in 0..40u32 {
            let report = simulate_match(MatchConfig::new(
                u64::from(match_index) + 900,
                team(14, high, 1),
                team(14, low, 2),
            ))
            .expect("match");
            high_stamina += report.stats.home.average_stamina_end;
            low_stamina += report.stats.away.average_stamina_end;
        }

        let high_average = high_stamina / 40.0;
        let low_average = low_stamina / 40.0;
        assert!(
            low_average - high_average > 20.0,
            "high press should cost far more stamina: high {high_average:.1}, low {low_average:.1}"
        );
    }

    #[test]
    fn a_lower_table_home_side_can_pull_off_giant_killings() {
        let tactics = Tactics::default();
        let matches = 1_000u32;
        let mut home_wins = 0u32;

        for match_index in 0..matches {
            let report = simulate_match(MatchConfig::new(
                u64::from(match_index) + 12_000,
                team(12, tactics, 1),
                team(16, tactics, 2),
            ))
            .expect("match");
            if report.winner() == Some(TeamSide::Home) {
                home_wins += 1;
            }
        }

        let rate = f64::from(home_wins) / f64::from(matches);
        assert!(
            (0.12..=0.22).contains(&rate),
            "giant-killing rate should sit near 15-20%, got {:.1}%",
            rate * 100.0
        );
    }

    #[test]
    fn home_advantage_is_real_but_not_overwhelming() {
        let tactics = Tactics::default();
        let mut home_wins = 0u32;
        let mut away_wins = 0u32;
        let mut home_goals = 0u32;
        let mut away_goals = 0u32;

        for match_index in 0..2_000u32 {
            let report = simulate_match(MatchConfig::new(
                u64::from(match_index) + 20_000,
                team(14, tactics, 1),
                team(14, tactics, 2),
            ))
            .expect("match");
            match report.winner() {
                Some(TeamSide::Home) => home_wins += 1,
                Some(TeamSide::Away) => away_wins += 1,
                None => {}
            }
            home_goals += u32::from(report.home_goals);
            away_goals += u32::from(report.away_goals);
        }

        assert!(
            home_wins > away_wins + 40,
            "home advantage is too weak: {home_wins} home wins vs {away_wins} away wins"
        );
        assert!(
            home_goals > away_goals,
            "home side should score more: {home_goals}-{away_goals}"
        );
    }

    #[test]
    fn playing_shape_is_valid_for_every_formation() {
        for formation in Formation::ALL {
            let tactics = Tactics::with_formation(formation);
            let config = MatchConfig::new(1, team(12, tactics, 1), team(12, tactics, 2));
            let report = simulate_match(config).expect("match");
            assert_eq!(report.minute, 90);
            assert!(report.finished);
        }
    }
}
