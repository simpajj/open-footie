//! The minute-by-minute simulation core.
//!
//! One tick is one minute. Within a tick the team in possession either shoots,
//! dribbles, or passes. Everything that is worth showing to a human becomes a
//! [`MatchEvent`]; the maths itself never builds a sentence.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position, PositionGroup};
use crate::casino::archetypes::archetype_def;
use crate::casino::engine::{CalloutIntensity, CalloutKind, CasinoRuntime};
use crate::casino::modifiers::RunModifier;
use crate::casino::rpg::{
    bump_attribute, position_core_attributes, trinket_effects, AfflictionKind, BloodBondKind,
    PlayerClass, QuirkId, ResolveState, VirtueKind, WoundState,
};
use crate::casino::{CasinoLiveState, CasinoMatchCallout, CasinoMatchModifiers};
use crate::federation::FederationDirectiveKind;
use crate::personality::{hot_head_active, PlayerTrait};
use crate::rng::SplitMix64;
use crate::synergy::{
    best_synergy_multiplier, evaluate_lineup_synergies, LineupSynergy, PairKey, SynergyKind,
};
use crate::{ClubId, PlayerId};

use super::event::{
    CardReason, EventContext, InjurySeverity, MatchEvent, MatchReport, MatchStats,
    PenaltyKickEvent, PenaltyKickOutcome, PenaltyShootoutDetail, Score, ShootoutKick,
    ShootoutResult, StatTag, TeamMatchStats, TeamSide,
};
use super::pressure::{
    captain_dampen_factor, clamp_pressure, scale_delta, PressureState, PressureTrigger,
    BIG_GAME_POSITIVE_MULTIPLIER, CAPTAIN_LEADERSHIP_THRESHOLD, CAPTAIN_RECOVERY_DECAY,
    HOT_HEAD_NEGATIVE_MULTIPLIER, PRESSURE_DECAY_PER_MINUTE,
};
use super::problems::{PitchProblem, PitchProblemKind, PitchProblemSeverity};
use super::tactics::{FormationLine, Marking, Mentality, PassingStyle, Pressing, Tactics};
use super::team::{MatchPlayer, MatchTeam};
use super::zone::Zone;
use super::MatchError;

const MATCH_MINUTES: u8 = 90;
const EXTRA_TIME_END: u8 = 120;
const SECOND_HALF: u8 = 46;
const SUBSTITUTIONS_ALLOWED: u8 = 5;

/// Symmetric steepness for the team-level attribute differentials on pass
/// retention and 1v1 duels. Every curve is anchored at zero difference, so
/// equal-rated squads reproduce their pre-existing probabilities exactly.
const PASS_ATTR_DIFF_SCALE: f32 = 0.40;
const DUEL_ATTR_DIFF_SCALE: f32 = 0.40;
/// Stronger sides are a little more selective with shots while weaker sides are
/// more direct. The adjustment is bounded symmetrically around neutral so
/// mismatches stay legible without turning underdogs into shot-volume outliers.
const SHOT_ATTR_DIFF_SCALE: f32 = 1.10;
const SHOT_ATTR_DIFF_LIMIT: f32 = 0.20;
/// Chance-quality balance: bounded damping of the stronger side's xG and a
/// matching lift for the weaker side, plus a bounded even openness lift that
/// scales chance conversion in mismatched games. Everything is neutral at zero
/// edge, keeping equal-rated calibration and the league goal environment intact
/// without giving heavily outmatched underdogs an unbounded xG spike.
const XG_ATTR_DIFF_SCALE: f32 = 1.00;
const XG_ATTR_DIFF_LIMIT: f32 = 0.18;
const XG_OPENNESS_SCALE: f32 = 0.80;
const XG_BALANCE_LIMIT: f32 = 0.35;

/// Everything the engine needs to kick off.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchConfig {
    pub seed: u64,
    pub home: MatchTeam,
    pub away: MatchTeam,
    /// Knockout ties play extra time and penalties instead of finishing level.
    pub knockout: bool,
    /// Derby, six-pointer, or cup knockout: activates Big Game Player and
    /// Hot Head context modifiers.
    pub high_stakes: bool,
    /// Optional federation directive applied symmetrically to both sides.
    /// `None` preserves the standard rule set and single-match determinism.
    pub directive: Option<FederationDirectiveKind>,
    /// Optional Casino Mode chaos modifiers. `None` keeps standard Career Mode
    /// and soak behavior bit-for-bit identical.
    pub casino: Option<CasinoMatchModifiers>,
}

impl MatchConfig {
    pub fn new(seed: u64, home: MatchTeam, away: MatchTeam) -> Self {
        Self {
            seed,
            home,
            away,
            knockout: false,
            high_stakes: false,
            directive: None,
            casino: None,
        }
    }

    pub fn with_knockout(mut self, knockout: bool) -> Self {
        self.knockout = knockout;
        self
    }

    pub fn with_high_stakes(mut self, high_stakes: bool) -> Self {
        self.high_stakes = high_stakes;
        self
    }

    pub fn with_directive(mut self, directive: Option<FederationDirectiveKind>) -> Self {
        self.directive = directive;
        self
    }

    pub fn with_casino(mut self, casino: Option<CasinoMatchModifiers>) -> Self {
        self.casino = casino;
        self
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

/// Simulate a complete match with assistant-manager substitutions enabled for
/// both sides. Used by headless career instant results and AI club fixtures so
/// tired, injured, or booked starters rotate using the matchday bench.
///
/// `assistant_ratings` is indexed by side: `[home, away]`. Each side can make at
/// most one substitution every five minutes while the engine ticks.
pub fn simulate_match_with_auto_subs(
    config: MatchConfig,
    assistant_ratings: [u8; 2],
) -> Result<MatchReport, MatchError> {
    let mut session = MatchSession::new(config)?;
    let mut next_sub_minute = [0u8; 2];
    while !session.core.finished {
        session.core.step_minute();
        let minute = session.core.minute;
        for side in [TeamSide::Home, TeamSide::Away] {
            let index = match side {
                TeamSide::Home => 0,
                TeamSide::Away => 1,
            };
            if minute < next_sub_minute[index] {
                continue;
            }
            if session.smart_auto_substitute(side, assistant_ratings[index]) {
                next_sub_minute[index] = minute.saturating_add(5);
            }
        }
    }
    Ok(session.into_report())
}

/// One player's live state as the match ticker and touchline need it.
///
/// This is deliberately a read-only snapshot. It never feeds back into the
/// simulation, so polling it cannot change the seeded event stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MatchPlayerState {
    pub player_id: PlayerId,
    pub name: String,
    pub position: Position,
    /// The formation slot this player currently occupies (read-only snapshot).
    pub slot_position: Position,
    /// `true` for the eleven currently on the pitch; substitutes are included
    /// with `false` so a UI can offer them without a second data source.
    pub on_pitch: bool,
    /// `true` only while the player is still available on the bench. A player
    /// who has already come off is neither on the pitch nor selectable again.
    pub on_bench: bool,
    /// Remaining stamina, 0–100.
    pub stamina: f32,
    /// Minutes completed on the pitch this match.
    #[serde(default)]
    pub minutes_played: u8,
    pub yellow_cards: u8,
    pub sent_off: bool,
    pub injured: bool,
    /// Derived live emotional state from the player's internal pressure ledger.
    pub pressure_state: PressureState,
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
        let mut home = TeamRuntime::from_team(&config.home, config.high_stakes)?;
        let mut away = TeamRuntime::from_team(&config.away, config.high_stakes)?;
        let mut rng = SplitMix64::new(config.seed);
        // Football is played by humans, not spreadsheets. A small "form of the
        // day" swing keeps favourites honest and makes giant-killings possible
        // without turning a 20-vs-10 mismatch into a coin flip.
        let home_day = 0.87 + rng.next_f32() * 0.26;
        let away_day = 0.87 + rng.next_f32() * 0.26;
        let mut casino = config.casino.clone().map(CasinoRuntime::new);
        let mut initial_score = (0u8, 0u8);
        if let Some(runtime) = casino.as_mut() {
            apply_casino_prematch(&mut home, &mut away, runtime);
            let advantage = runtime.modifiers.boss_start_goal_advantage;
            if advantage > 0 {
                match runtime.modifiers.user_side {
                    TeamSide::Home => {
                        initial_score.1 = initial_score.1.saturating_add(advantage);
                    }
                    TeamSide::Away => {
                        initial_score.0 = initial_score.0.saturating_add(advantage);
                    }
                }
            }
        }
        let mut core = MatchCore {
            seed: config.seed,
            rng,
            home_day,
            away_day,
            minute: 0,
            possession: TeamSide::Home,
            ball_zone: Zone::KICKOFF,
            carrier: None,
            score: initial_score,
            finished: false,
            knockout: config.knockout,
            high_stakes: config.high_stakes,
            directive: config.directive,
            casino,
            extra_time: false,
            shootout: None,
            highlight_open: false,
            assist_candidate: None,
            direct_focus: None,
            counter_side: None,
            broken_marking: None,
            last_conceded_goal_minute: [None, None],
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

    pub fn max_minute(&self) -> u8 {
        if self.core.knockout && self.core.casino.is_none() {
            EXTRA_TIME_END
        } else {
            MATCH_MINUTES
        }
    }

    pub fn is_knockout(&self) -> bool {
        self.core.knockout
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Where the ball currently is, expressed from the home team's point of view.
    pub fn ball_zone(&self) -> Zone {
        self.core.ball_zone
    }

    /// Which side currently has the ball.
    pub fn possession(&self) -> TeamSide {
        self.core.possession
    }

    /// A team's instructions after any in-match changes.
    pub fn tactics(&self, side: TeamSide) -> Tactics {
        self.core.team(side).tactics
    }

    /// How many substitutions a side still has. Phase 6 raises the old three
    /// to the modern five; the engine itself is unchanged apart from the limit.
    pub fn substitutions_left(&self, side: TeamSide) -> u8 {
        self.core.team(side).substitutions_left
    }

    pub fn max_substitutions(&self, side: TeamSide) -> u8 {
        self.core.team(side).substitutions_allowed
    }

    /// Casino live state, or `None` for standard Career Mode matches.
    pub fn casino_live(&self) -> Option<&CasinoLiveState> {
        self.core.casino.as_ref().map(|runtime| &runtime.live)
    }

    /// Structured Casino callouts emitted so far. Empty in standard matches.
    pub fn casino_callouts(&self) -> &[CasinoMatchCallout] {
        self.core
            .casino
            .as_ref()
            .map_or(&[][..], |runtime| runtime.live.callouts.as_slice())
    }

    /// The full squad with live stamina, cards, and pitch status. Safe to poll
    /// between ticks; this only clones state.
    pub fn player_states(&self, side: TeamSide) -> Vec<MatchPlayerState> {
        let team = self.core.team(side);
        team.players
            .iter()
            .enumerate()
            .map(|(index, player)| MatchPlayerState {
                player_id: player.id,
                name: player.name.clone(),
                position: player.position,
                slot_position: player.slot_position,
                on_pitch: team.lineup.contains(&index),
                on_bench: team.bench.contains(&index),
                stamina: player.stamina.clamp(0.0, 100.0),
                minutes_played: player.minutes_played,
                yellow_cards: player.yellow,
                sent_off: player.sent_off,
                injured: player.injured,
                pressure_state: player.pressure_state(),
            })
            .collect()
    }

    /// Diagnose at most two active pitch problems for `side`.
    ///
    /// Pure and read-only: it never touches the RNG or the session state, so
    /// polling it from the touchline cannot alter the seeded match stream.
    pub fn analyze_pitch_problems(&self, side: TeamSide) -> Vec<PitchProblem> {
        analyze_pitch_problems(&self.core, side)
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
        let max_minute = if self.core.knockout && self.core.casino.is_none() {
            EXTRA_TIME_END
        } else {
            MATCH_MINUTES
        };
        let target = target_minute.min(max_minute);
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
        team.reassign_slots();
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

            let slot_position = team.players[team.lineup[lineup_index]].slot_position;
            let incoming = team.bench.remove(bench_index);
            team.lineup[lineup_index] = incoming;
            team.players[incoming].slot_position = slot_position;
            team.players[incoming].stamina = f32::from(team.players[incoming].fitness);
            team.players[incoming].pressure = 0;
            team.players[incoming].last_duel_loss_minute = None;
            team.players[incoming].duel_loss_streak = 0;
            team.players[incoming].last_duel_win_minute = None;
            team.players[incoming].duel_win_streak = 0;
            team.players[incoming].big_saves = 0;
            team.players[incoming].casino_keeper_boost = 0.0;
            if minute >= 60
                && team.players[incoming]
                    .traits
                    .contains(&PlayerTrait::SuperSub)
            {
                team.players[incoming].super_sub_active = true;
            }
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

    /// Apply one deterministic assistant-manager substitution for `side`.
    ///
    /// Injured starters are replaced immediately. From the second half,
    /// exhausted outfielders (at or below the assistant's stamina threshold) and
    /// booked outfielders are also rotated. The incoming player is the best
    /// available bench cover for the vacated slot, preferring an exact
    /// position match and then engine quality.
    pub fn smart_auto_substitute(&mut self, side: TeamSide, assistant_rating: u8) -> bool {
        if self.core.finished {
            return false;
        }
        let minute = self.core.minute;
        let stamina_threshold = 56.0 + f32::from(assistant_rating) * 0.20;
        let (player_off, player_on) = {
            let team = self.core.team(side);
            if team.substitutions_left == 0 {
                return false;
            }
            let mut candidates: Vec<(u8, f32, PlayerId, Position)> = Vec::new();
            for index in &team.lineup {
                let player = &team.players[*index];
                if player.sent_off {
                    continue;
                }
                let priority = if player.injured {
                    0
                } else if player.position != Position::Goalkeeper
                    && minute >= 45
                    && player.stamina <= stamina_threshold
                {
                    1
                } else if player.position != Position::Goalkeeper
                    && minute >= 45
                    && player.yellow > 0
                {
                    2
                } else {
                    continue;
                };
                candidates.push((priority, player.stamina, player.id, player.slot_position));
            }
            candidates.sort_by(|first, second| {
                first
                    .0
                    .cmp(&second.0)
                    .then_with(|| {
                        first
                            .1
                            .partial_cmp(&second.1)
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                    .then_with(|| first.2.cmp(&second.2))
            });
            let mut selection = None;
            for (_, _, outgoing_id, slot) in candidates {
                let slot_group = slot.group();
                let incoming = team
                    .bench
                    .iter()
                    .map(|index| &team.players[*index])
                    .filter(|player| {
                        !player.sent_off && !player.injured && player.position.group() == slot_group
                    })
                    .max_by(|first, second| {
                        let first_exact = first.position == slot;
                        let second_exact = second.position == slot;
                        first_exact.cmp(&second_exact).then_with(|| {
                            first
                                .engine_quality()
                                .partial_cmp(&second.engine_quality())
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                    });
                if let Some(incoming) = incoming {
                    selection = Some((outgoing_id, incoming.id));
                    break;
                }
            }
            match selection {
                Some(pair) => pair,
                None => return false,
            }
        };
        self.substitute(side, player_off, player_on).is_ok()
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
    knockout: bool,
    high_stakes: bool,
    directive: Option<FederationDirectiveKind>,
    casino: Option<CasinoRuntime>,
    extra_time: bool,
    shootout: Option<ShootoutResult>,
    highlight_open: bool,
    assist_candidate: Option<(TeamSide, PlayerId)>,
    direct_focus: Option<TeamSide>,
    counter_side: Option<TeamSide>,
    /// Set when an attacker has just beaten a man-marker 1v1, leaving space
    /// behind the broken assignment for the next shot in the move.
    broken_marking: Option<TeamSide>,
    /// Last minute each side conceded a goal, used to detect quick collapses.
    last_conceded_goal_minute: [Option<u8>; 2],
    home: TeamRuntime,
    away: TeamRuntime,
    events: Vec<MatchEvent>,
}

impl MatchCore {
    fn step_minute(&mut self) {
        if self.finished {
            return;
        }
        let pressure_start = self.events.len();
        self.minute += 1;
        for side in [TeamSide::Home, TeamSide::Away] {
            let team = self.team_mut(side);
            let lineup = team.lineup.clone();
            for index in lineup {
                if !team.players[index].sent_off {
                    team.players[index].minutes_played =
                        team.players[index].minutes_played.saturating_add(1);
                }
            }
        }
        self.casino_step_start();

        if self.minute == SECOND_HALF {
            self.possession = TeamSide::Away;
            self.ball_zone = Zone::KICKOFF;
            self.carrier = None;
            self.highlight_open = false;
            self.assist_candidate = None;
            self.direct_focus = None;
            self.counter_side = None;
            self.broken_marking = None;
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

        self.update_pressure(pressure_start);
        self.casino_tick_end_minute(pressure_start);

        if self.minute >= MATCH_MINUTES && !self.finished {
            let tied = self.score.0 == self.score.1;
            let casino_match = self.casino.is_some();
            if self.knockout && tied && self.minute < EXTRA_TIME_END && !casino_match {
                if !self.extra_time {
                    self.extra_time = true;
                    self.possession = TeamSide::Home;
                    self.ball_zone = Zone::KICKOFF;
                    self.carrier = None;
                    self.highlight_open = false;
                    self.assist_candidate = None;
                    self.direct_focus = None;
                    self.counter_side = None;
                    self.broken_marking = None;
                }
            } else {
                if tied && (self.knockout || casino_match) {
                    self.shootout = Some(self.simulate_shootout());
                }
                self.finished = true;
                self.highlight_open = false;
                self.emit(MatchEvent::FullTime {
                    ctx: EventContext::new(self.minute, self.ball_zone, None),
                    home_goals: self.score.0,
                    away_goals: self.score.1,
                });
            }
        }
    }

    fn chaos_user_side(&self) -> Option<TeamSide> {
        self.casino
            .as_ref()
            .map(|casino| casino.modifiers.user_side)
    }

    fn chaos_player_class(&self, player_id: PlayerId) -> Option<PlayerClass> {
        self.casino
            .as_ref()
            .and_then(|casino| casino.player(player_id))
            .and_then(|player| player.class)
    }

    fn chaos_active_class(&self, side: TeamSide, class: PlayerClass) -> Option<PlayerId> {
        let casino = self.casino.as_ref()?;
        let team = self.team(side);
        team.lineup.iter().find_map(|index| {
            let player = &team.players[*index];
            if player.sent_off {
                return None;
            }
            casino
                .player(player.id)
                .filter(|runtime| runtime.class == Some(class) && !runtime.claimed)
                .map(|_| player.id)
        })
    }

    fn chaos_active_quirk(&self, side: TeamSide, quirk: QuirkId) -> bool {
        let Some(casino) = self.casino.as_ref() else {
            return false;
        };
        let team = self.team(side);
        team.lineup.iter().any(|index| {
            let player = &team.players[*index];
            !player.sent_off
                && casino
                    .player(player.id)
                    .is_some_and(|runtime| runtime.has_quirk(quirk) && !runtime.claimed)
        })
    }

    fn chaos_active_affliction(&self, side: TeamSide, kind: AfflictionKind) -> bool {
        let Some(casino) = self.casino.as_ref() else {
            return false;
        };
        if kind == AfflictionKind::Selfish && casino.selfish_active {
            return true;
        }
        let team = self.team(side);
        team.lineup.iter().any(|index| {
            let player = &team.players[*index];
            !player.sent_off
                && casino
                    .player(player.id)
                    .is_some_and(|runtime| runtime.affliction() == Some(kind))
        })
    }

    fn chaos_has_bond(&self, kind: BloodBondKind) -> bool {
        self.casino
            .as_ref()
            .is_some_and(|casino| casino.modifiers.bonds.iter().any(|bond| bond.kind == kind))
    }

    fn chaos_opponent_shaken(&self) -> bool {
        let Some(user_side) = self.chaos_user_side() else {
            return false;
        };
        let opponent = self.team(user_side.other());
        opponent.average_stamina() < 60.0 || opponent.fatigue_factor() < 0.85
    }

    fn chaos_active_ids(&self, side: TeamSide) -> Vec<PlayerId> {
        self.team(side)
            .lineup
            .iter()
            .filter_map(|index| {
                let player = &self.team(side).players[*index];
                if player.sent_off {
                    None
                } else {
                    Some(player.id)
                }
            })
            .collect()
    }

    fn chaos_active_defender_ids(&self, side: TeamSide) -> Vec<PlayerId> {
        let team = self.team(side);
        team.lineup
            .iter()
            .filter_map(|index| {
                let player = &team.players[*index];
                if player.sent_off
                    || !matches!(
                        player.position.group(),
                        PositionGroup::Defence | PositionGroup::Goalkeeper
                    )
                {
                    None
                } else {
                    Some(player.id)
                }
            })
            .collect()
    }

    fn chaos_adjacent_wounded(&self, player_id: PlayerId) -> bool {
        let Some(casino) = self.casino.as_ref() else {
            return false;
        };
        let Some(adjacent) = casino.modifiers.adjacency.get(&player_id) else {
            return false;
        };
        adjacent.iter().any(|id| {
            casino
                .player(*id)
                .is_some_and(|player| player.wound == WoundState::Wounded && !player.claimed)
        })
    }

    fn chaos_adjust_stress(&mut self, player_id: PlayerId, raw_delta: i32, minute: u8) {
        if self.casino.is_none() {
            return;
        }
        if let Some(casino) = self.casino.as_mut() {
            casino.adjust_stress(player_id, raw_delta);
        }
        self.chaos_maybe_resolve_test(player_id, minute);
    }

    fn chaos_maybe_resolve_test(&mut self, player_id: PlayerId, minute: u8) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        let Some(casino) = self.casino.as_ref() else {
            return;
        };
        let Some(runtime) = casino.player(player_id) else {
            return;
        };
        if runtime.claimed
            || runtime.resolve_tested
            || runtime.stress < 100
            || runtime.resolve_state.is_some()
        {
            return;
        }
        let on_pitch = self.team(user_side).lineup.iter().any(|index| {
            let player = &self.team(user_side).players[*index];
            player.id == player_id && !player.sent_off
        });
        if !on_pitch {
            return;
        }
        let position = runtime.position;
        let quirks = runtime.quirks.clone();
        let trinket = runtime.trinket;
        let is_captain = casino.modifiers.captain_id == Some(player_id);
        let captain_on_pitch = casino.modifiers.captain_id.is_some_and(|captain| {
            self.team(user_side).lineup.iter().any(|index| {
                let player = &self.team(user_side).players[*index];
                player.id == captain && !player.sent_off
            })
        });
        let adjacent_to_captain = casino
            .modifiers
            .captain_id
            .and_then(|captain| casino.modifiers.adjacency.get(&captain))
            .is_some_and(|adjacent| adjacent.contains(&player_id));
        let guild_virtue = casino
            .modifiers
            .archetype
            .map(|arch| archetype_def(arch).virtue_bonus)
            .unwrap_or(0.0);
        let sworn = casino.modifiers.bonds.iter().any(|bond| {
            bond.kind == BloodBondKind::SwornBrethren && bond.player_ids.contains(&player_id)
        });
        let (composure, leadership) = self
            .team(user_side)
            .players
            .iter()
            .find(|player| player.id == player_id)
            .map(|player| (player.attributes.composure, player.attributes.leadership))
            .unwrap_or((10, 10));
        if let Some(casino) = self.casino.as_mut() {
            if let Some(runtime) = casino.player_mut(player_id) {
                runtime.resolve_tested = true;
            }
        }
        let mut chance = 0.40f32;
        chance += ((f32::from(composure) + f32::from(leadership) - 20.0) * 0.006).clamp(0.0, 0.15);
        if quirks.contains(&QuirkId::Stoic) {
            chance += 0.08;
        }
        if let Some(trinket) = trinket {
            chance += trinket_effects(trinket).virtue_bonus;
        }
        chance += guild_virtue;
        if is_captain || (captain_on_pitch && adjacent_to_captain) {
            chance += 0.05;
        }
        if sworn {
            chance += 0.05;
        }
        if self.chaos_active_quirk(user_side, QuirkId::FieldMarshal) {
            chance += 0.02;
        }
        let virtue_chance = chance.clamp(0.40, 0.65);
        let is_virtue = self.rng.chance_f32(virtue_chance);
        let roll_index = self.rng.range_usize(0, 2);
        if is_virtue {
            let kind = VirtueKind::ALL[roll_index.min(2)];
            if let Some(casino) = self.casino.as_mut() {
                if let Some(runtime) = casino.player_mut(player_id) {
                    runtime.stress = 40;
                    runtime.resolve_state = Some(ResolveState::Virtuous(kind));
                    runtime.virtued_this_match = true;
                }
                casino.sync_update(player_id);
                casino.note_virtue(player_id, kind, minute);
            }
            {
                let team = self.team_mut(user_side);
                if let Some(player) = team
                    .players
                    .iter_mut()
                    .find(|player| player.id == player_id)
                {
                    for attr in position_core_attributes(position) {
                        bump_attribute(&mut player.attributes, attr, 3);
                    }
                }
                team.recompute_ratings();
            }
            let adjacent = self
                .casino
                .as_ref()
                .and_then(|casino| casino.modifiers.adjacency.get(&player_id).cloned())
                .unwrap_or_default();
            let active_ids = self.chaos_active_ids(user_side);
            for mate in adjacent {
                if mate != player_id && active_ids.contains(&mate) {
                    if let Some(casino) = self.casino.as_mut() {
                        casino.adjust_stress(mate, -10);
                    }
                    self.chaos_maybe_resolve_test(mate, minute);
                }
            }
        } else {
            let kind = AfflictionKind::ALL[roll_index.min(2)];
            if let Some(casino) = self.casino.as_mut() {
                if let Some(runtime) = casino.player_mut(player_id) {
                    runtime.resolve_state = Some(ResolveState::Afflicted(kind));
                }
                casino.sync_update(player_id);
                casino.note_affliction(player_id, kind, minute);
                if kind == AfflictionKind::Selfish {
                    casino.selfish_active = true;
                }
                if kind == AfflictionKind::Reckless {
                    casino.reckless_active = true;
                }
            }
            match kind {
                AfflictionKind::Rattled => {
                    let team = self.team_mut(user_side);
                    if let Some(player) = team
                        .players
                        .iter_mut()
                        .find(|player| player.id == player_id)
                    {
                        bump_attribute(&mut player.attributes, 0, -2);
                        bump_attribute(&mut player.attributes, 9, -2);
                    }
                    team.recompute_ratings();
                }
                AfflictionKind::Reckless => {
                    let team = self.team_mut(user_side);
                    team.casino_foul_multiplier *= 1.35;
                    team.casino_yellow_multiplier *= 1.25;
                }
                AfflictionKind::Selfish => {}
            }
        }
    }

    fn chaos_claim_player(&mut self, player_id: PlayerId, minute: u8) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        let claimed = self
            .casino
            .as_mut()
            .is_some_and(|casino| casino.claim_player(player_id));
        if !claimed {
            return;
        }
        if let Some(casino) = self.casino.as_mut() {
            casino.note_claimed(player_id, minute);
            casino.sync_update(player_id);
        }
        {
            let team = self.team_mut(user_side);
            if let Some(index) = team
                .players
                .iter()
                .position(|player| player.id == player_id)
            {
                team.players[index].sent_off = true;
                team.players[index].injured = true;
                team.lineup.retain(|entry| *entry != index);
                team.recompute_ratings();
            }
        }
        if self.carrier == Some(player_id) {
            self.carrier = None;
        }
        let active = self.chaos_active_ids(user_side);
        for mate in active {
            if mate == player_id {
                continue;
            }
            if let Some(casino) = self.casino.as_mut() {
                casino.adjust_stress(mate, 15);
            }
            self.chaos_maybe_resolve_test(mate, minute);
        }
    }

    fn chaos_raise_wound(&mut self, player_id: PlayerId, target: WoundState, minute: u8) {
        let Some(casino) = self.casino.as_mut() else {
            return;
        };
        let mut changed = false;
        while casino
            .player(player_id)
            .is_some_and(|player| player.wound.rank() < target.rank() && !player.claimed)
        {
            if casino.move_wound_up(player_id).is_some() {
                changed = true;
            } else {
                break;
            }
        }
        if changed {
            if let Some(wound) = casino.player(player_id).map(|player| player.wound) {
                casino.note_wound(player_id, wound, minute);
            }
        }
    }

    #[allow(dead_code)]
    fn chaos_take_hit(
        &mut self,
        player_id: PlayerId,
        minute: u8,
        wound_factor: f32,
        force_severe: bool,
    ) {
        let Some(casino) = self.casino.as_ref() else {
            return;
        };
        let Some(runtime) = casino.player(player_id) else {
            return;
        };
        if runtime.claimed {
            return;
        }
        let wound = runtime.wound;
        match wound {
            WoundState::Wounded => {
                let claim_chance = if force_severe {
                    1.0
                } else {
                    (0.55 * wound_factor).clamp(0.25, 1.0)
                };
                if self.rng.chance_f32(claim_chance) {
                    self.chaos_claim_player(player_id, minute);
                }
            }
            WoundState::Battered => {
                let target = WoundState::Wounded;
                let chance = if force_severe {
                    1.0
                } else {
                    (0.60 * wound_factor).clamp(0.2, 1.0)
                };
                if self.rng.chance_f32(chance) {
                    self.chaos_raise_wound(player_id, target, minute);
                }
            }
            WoundState::Healthy => {
                let chance = if force_severe {
                    1.0
                } else {
                    (0.50 * wound_factor).clamp(0.2, 1.0)
                };
                if self.rng.chance_f32(chance) {
                    self.chaos_raise_wound(player_id, WoundState::Battered, minute);
                }
            }
        }
    }

    fn chaos_on_injury(
        &mut self,
        side: TeamSide,
        player_id: PlayerId,
        severity: InjurySeverity,
        minute: u8,
    ) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        if side != user_side {
            return;
        }
        let Some(casino) = self.casino.as_ref() else {
            return;
        };
        let Some(runtime) = casino.player(player_id) else {
            return;
        };
        let wound = runtime.wound;
        let guild_factor = casino
            .modifiers
            .archetype
            .map(|arch| archetype_def(arch).wound_chance_mult)
            .unwrap_or(1.0);
        let trinket_factor = runtime
            .trinket
            .map(|trinket| trinket_effects(trinket).injury_mult)
            .unwrap_or(1.0);
        let glass_bones = if runtime.has_quirk(QuirkId::GlassBones) {
            1.5
        } else {
            1.0
        };
        let factor = (guild_factor * trinket_factor * glass_bones).clamp(0.4, 2.5);
        if let Some(casino) = self.casino.as_mut() {
            casino.knock_this_match(player_id);
        }
        self.chaos_adjust_stress(player_id, 18, minute);
        let severe = matches!(severity, InjurySeverity::Serious);
        if wound == WoundState::Wounded {
            let claim_chance = match severity {
                InjurySeverity::Serious => 1.0,
                InjurySeverity::Minor => (0.65 * factor).clamp(0.35, 1.0),
                InjurySeverity::Knock => (0.22 * factor).clamp(0.08, 0.8),
            };
            if self.rng.chance_f32(claim_chance) {
                self.chaos_claim_player(player_id, minute);
            }
            return;
        }
        match severity {
            InjurySeverity::Serious => {
                if self.rng.chance_f32((0.88 * factor).clamp(0.4, 1.0)) {
                    self.chaos_raise_wound(player_id, WoundState::Wounded, minute);
                } else {
                    self.chaos_raise_wound(player_id, WoundState::Battered, minute);
                }
            }
            InjurySeverity::Minor => {
                if wound == WoundState::Battered {
                    if self.rng.chance_f32((0.62 * factor).clamp(0.2, 1.0)) {
                        self.chaos_raise_wound(player_id, WoundState::Wounded, minute);
                    }
                } else if self.rng.chance_f32((0.82 * factor).clamp(0.25, 1.0)) {
                    self.chaos_raise_wound(player_id, WoundState::Battered, minute);
                }
            }
            InjurySeverity::Knock => {
                if wound == WoundState::Battered {
                    if self.rng.chance_f32((0.28 * factor).clamp(0.1, 0.9)) {
                        self.chaos_raise_wound(player_id, WoundState::Wounded, minute);
                    }
                } else if self.rng.chance_f32((0.48 * factor).clamp(0.15, 0.95)) {
                    self.chaos_raise_wound(player_id, WoundState::Battered, minute);
                }
            }
        }
        let _ = severe;
    }

    fn casino_step_start(&mut self) {
        if self.casino.is_none() {
            return;
        }
        let minute = self.minute;
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        if minute == 1 {
            let bonds = self
                .casino
                .as_ref()
                .map(|casino| casino.modifiers.bonds.clone())
                .unwrap_or_default();
            for bond in bonds {
                if let Some(casino) = self.casino.as_mut() {
                    casino.note_bond_callout(
                        bond.kind,
                        minute,
                        format!(
                            "🔗 {} · {}",
                            bond.kind.name().to_uppercase(),
                            bond.kind.name()
                        ),
                        bond.kind.description(),
                        Some(bond.player_ids.clone()),
                    );
                }
            }
            let vessel_ids: Vec<PlayerId> = self
                .casino
                .as_ref()
                .map(|casino| {
                    let team = self.team(user_side);
                    team.lineup
                        .iter()
                        .filter_map(|index| {
                            let player = &team.players[*index];
                            if player.sent_off {
                                return None;
                            }
                            casino
                                .player(player.id)
                                .filter(|runtime| runtime.class == Some(PlayerClass::Vessel))
                                .map(|_| player.id)
                        })
                        .collect()
                })
                .unwrap_or_default();
            for id in vessel_ids {
                if let Some(casino) = self.casino.as_mut() {
                    casino.note_vessel(id, minute);
                }
            }
            let wounded: Vec<(PlayerId, String)> = self
                .casino
                .as_ref()
                .map(|casino| {
                    let team = self.team(user_side);
                    team.lineup
                        .iter()
                        .filter_map(|index| {
                            let player = &team.players[*index];
                            if player.sent_off {
                                return None;
                            }
                            casino
                                .player(player.id)
                                .filter(|runtime| runtime.wound == WoundState::Wounded)
                                .map(|_| (player.id, player.name.clone()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            for (id, name) in wounded {
                if let Some(casino) = self.casino.as_mut() {
                    casino.push_callout(
                        minute,
                        CalloutKind::Wound,
                        format!("💀 DEATH'S DOOR · {name}"),
                        "Starting while Wounded is a deadly gamble",
                        Some(id),
                        None,
                        None,
                        0,
                        CalloutIntensity::Grim,
                    );
                }
            }
        }
        // Flagellant burns extra personal stamina every tick.
        let flagellants: Vec<PlayerId> = self
            .casino
            .as_ref()
            .map(|casino| {
                let team = self.team(user_side);
                team.lineup
                    .iter()
                    .filter_map(|index| {
                        let player = &team.players[*index];
                        if player.sent_off {
                            return None;
                        }
                        casino
                            .player(player.id)
                            .filter(|runtime| runtime.class == Some(PlayerClass::Flagellant))
                            .map(|_| player.id)
                    })
                    .collect()
            })
            .unwrap_or_default();
        if !flagellants.is_empty() {
            let team = self.team_mut(user_side);
            for id in flagellants {
                if let Some(player) = team.players.iter_mut().find(|player| player.id == id) {
                    player.stamina = (player.stamina - 0.35).max(0.0);
                }
            }
        }
        // Existing high Stress at kick-off can trigger Resolve immediately.
        let test_ids: Vec<PlayerId> = self
            .casino
            .as_ref()
            .map(|casino| {
                let team = self.team(user_side);
                team.lineup
                    .iter()
                    .filter_map(|index| {
                        let player = &team.players[*index];
                        if player.sent_off {
                            return None;
                        }
                        casino
                            .player(player.id)
                            .filter(|runtime| {
                                runtime.stress >= 100
                                    && !runtime.resolve_tested
                                    && runtime.resolve_state.is_none()
                                    && !runtime.claimed
                            })
                            .map(|_| player.id)
                    })
                    .collect()
            })
            .unwrap_or_default();
        for id in test_ids {
            self.chaos_maybe_resolve_test(id, minute);
        }
    }

    fn casino_prepare_shot(
        &mut self,
        side: TeamSide,
        progress: u8,
        counter_active: bool,
    ) -> Option<CasinoShotBias> {
        let user_side = self.chaos_user_side()?;
        let chaos_overdrive = self.casino.as_ref().is_some_and(|casino| {
            casino
                .modifiers
                .run_modifiers
                .contains(&RunModifier::ChaosOverdrive)
        });
        if side != user_side {
            let mut xg_multiplier = 1.0f32;
            if self
                .chaos_active_class(user_side, PlayerClass::HexKeeper)
                .is_some()
            {
                xg_multiplier *= 0.88;
            }
            if self
                .chaos_active_class(user_side, PlayerClass::Sentinel)
                .is_some()
            {
                xg_multiplier *= 0.90;
            }
            let boss_counter = self
                .casino
                .as_ref()
                .map_or(0.0, |casino| casino.modifiers.boss_counter_bonus);
            if counter_active && boss_counter > 0.0 {
                xg_multiplier *= 1.0 + boss_counter;
            }
            return Some(CasinoShotBias {
                xg_multiplier,
                on_target_bonus: 0.0,
                set_piece: false,
                set_piece_xg_mult: 1.0,
                force_big_chance: false,
                chaos_overdrive,
                finishing_bonus: 0.0,
                composure_bonus: 0.0,
            });
        }
        let minute = self.minute;
        let (user_goals, opponent_goals) = match user_side {
            TeamSide::Home => (self.score.0, self.score.1),
            TeamSide::Away => (self.score.1, self.score.0),
        };
        let trailing = opponent_goals > user_goals;
        let tied = opponent_goals == user_goals;
        let opponent_shaken = self.chaos_opponent_shaken();
        let has_executioner = self
            .chaos_active_class(user_side, PlayerClass::Executioner)
            .is_some();
        let has_marauder = self
            .chaos_active_class(user_side, PlayerClass::Marauder)
            .is_some();
        let has_highwayman = self
            .chaos_active_class(user_side, PlayerClass::Highwayman)
            .is_some();
        let has_juggernaut = self
            .chaos_active_class(user_side, PlayerClass::Juggernaut)
            .is_some();
        let guillotine = self.chaos_has_bond(BloodBondKind::Guillotine);
        let gallows_cross = self.chaos_has_bond(BloodBondKind::GallowsCross);
        let dead_ball = self.chaos_active_quirk(user_side, QuirkId::DeadBallSavant);
        let clutch = self.chaos_active_quirk(user_side, QuirkId::Clutch);
        let bloodthirsty = self.chaos_active_quirk(user_side, QuirkId::Bloodthirsty);
        let selfish_quirk = self.chaos_active_quirk(user_side, QuirkId::Selfish);
        let selfish_affliction = self.chaos_active_affliction(user_side, AfflictionKind::Selfish);

        let mut xg_multiplier = 1.0f32;
        let mut on_target_bonus = 0.0f32;
        let mut set_piece_rate = 0.0f32;
        let mut set_piece_xg_mult = 1.0f32;
        let mut force_big_chance = false;
        if guillotine {
            xg_multiplier *= 1.06;
        }
        if has_executioner && opponent_shaken {
            xg_multiplier *= 1.22;
        }
        if has_marauder && (progress >= 3 || counter_active) {
            xg_multiplier *= 1.08;
        }
        if has_highwayman && counter_active {
            xg_multiplier *= 1.18;
            on_target_bonus += 0.08;
            force_big_chance = true;
        }
        if progress >= 3 {
            if has_juggernaut {
                set_piece_rate += 0.18;
                set_piece_xg_mult *= 1.35;
            }
            if dead_ball {
                set_piece_rate += 0.15;
                set_piece_xg_mult *= 1.20;
            }
            if gallows_cross {
                set_piece_rate += 0.08;
                set_piece_xg_mult *= 1.15;
            }
        }
        if clutch && minute >= 75 && (i16::from(user_goals) - i16::from(opponent_goals)).abs() <= 1
        {
            xg_multiplier *= 1.08;
        }
        if bloodthirsty && (trailing || (tied && minute >= 70)) {
            xg_multiplier *= 1.08;
        }
        if selfish_quirk {
            xg_multiplier *= 0.97;
        }
        if selfish_affliction {
            xg_multiplier *= 0.85;
        }
        let mut finishing_bonus = 0.0f32;
        let mut composure_bonus = 0.0f32;
        if let Some((pass_side, passer_id)) = self.assist_candidate {
            if pass_side == user_side
                && self.chaos_player_class(passer_id) == Some(PlayerClass::Puppeteer)
            {
                finishing_bonus = 0.15;
                composure_bonus = 0.15;
            }
        }
        let set_piece =
            progress >= 3 && set_piece_rate > 0.0 && self.rng.chance_f32(set_piece_rate.min(0.9));
        Some(CasinoShotBias {
            xg_multiplier,
            on_target_bonus,
            set_piece,
            set_piece_xg_mult,
            force_big_chance,
            chaos_overdrive,
            finishing_bonus,
            composure_bonus,
        })
    }

    fn casino_convert_shot_outcome(&mut self, side: TeamSide, old: ShotOutcome, new: ShotOutcome) {
        if old == new {
            return;
        }
        let other = side.other();
        match old {
            ShotOutcome::Goal => {
                let stats = &mut self.team_mut(side).stats;
                stats.shots_on_target = stats.shots_on_target.saturating_sub(1);
            }
            ShotOutcome::Saved => {
                let shooter_stats = &mut self.team_mut(side).stats;
                shooter_stats.shots_on_target = shooter_stats.shots_on_target.saturating_sub(1);
                let keeper_stats = &mut self.team_mut(other).stats;
                keeper_stats.saves = keeper_stats.saves.saturating_sub(1);
            }
            ShotOutcome::Woodwork => {
                let stats = &mut self.team_mut(side).stats;
                stats.woodwork = stats.woodwork.saturating_sub(1);
            }
            ShotOutcome::OffTarget => {}
        }
        match new {
            ShotOutcome::Goal => {
                self.team_mut(side).stats.shots_on_target += 1;
            }
            ShotOutcome::Saved => {
                self.team_mut(side).stats.shots_on_target += 1;
                self.team_mut(other).stats.saves += 1;
            }
            ShotOutcome::Woodwork => {
                self.team_mut(side).stats.woodwork += 1;
            }
            ShotOutcome::OffTarget => {}
        }
    }

    fn casino_pre_outcome(
        &mut self,
        side: TeamSide,
        minute: u8,
        _progress: u8,
        counter_active: bool,
        result: &mut ShotResult,
    ) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        let tags = result.tags.clone();
        if side == user_side {
            let shooter = result.shooter;
            let shooter_class = self.chaos_player_class(shooter);
            let opponent_shaken = self.chaos_opponent_shaken();
            let guillotine = self.chaos_has_bond(BloodBondKind::Guillotine);
            let gallows_cross = self.chaos_has_bond(BloodBondKind::GallowsCross);
            if result.outcome != ShotOutcome::Goal
                && (tags.contains(&StatTag::SetPiece) || tags.contains(&StatTag::Header))
                && self
                    .chaos_active_class(user_side, PlayerClass::Juggernaut)
                    .is_some()
                && self.rng.chance_f32(0.16)
            {
                let old = result.outcome;
                result.outcome = ShotOutcome::Goal;
                self.casino_convert_shot_outcome(side, old, ShotOutcome::Goal);
            }
            if let Some(class) = shooter_class {
                match class {
                    PlayerClass::Executioner if opponent_shaken => {
                        if let Some(casino) = self.casino.as_mut() {
                            casino.note_class_proc(
                                minute,
                                PlayerClass::Executioner,
                                shooter,
                                "⚔️ EXECUTIONER",
                                "Fatigued defence is put to the blade",
                                CalloutIntensity::Big,
                            );
                            if guillotine {
                                casino.note_bond_proc(BloodBondKind::Guillotine, minute);
                            }
                        }
                    }
                    PlayerClass::Highwayman
                        if counter_active || tags.contains(&StatTag::CounterAttack) =>
                    {
                        if let Some(casino) = self.casino.as_mut() {
                            casino.note_class_proc(
                                minute,
                                PlayerClass::Highwayman,
                                shooter,
                                "🐎 HIGHWAYMAN",
                                "Lethal counter bursts through",
                                CalloutIntensity::Big,
                            );
                        }
                    }
                    PlayerClass::Juggernaut
                        if tags.contains(&StatTag::SetPiece) || tags.contains(&StatTag::Header) =>
                    {
                        if let Some(casino) = self.casino.as_mut() {
                            casino.note_class_proc(
                                minute,
                                PlayerClass::Juggernaut,
                                shooter,
                                "🦏 JUGGERNAUT",
                                "Aerial dominance crushes the box",
                                CalloutIntensity::Big,
                            );
                            if gallows_cross {
                                casino.note_bond_proc(BloodBondKind::GallowsCross, minute);
                            }
                        }
                    }
                    PlayerClass::Marauder => {
                        let wide = self
                            .casino
                            .as_ref()
                            .and_then(|casino| casino.player(shooter))
                            .is_some_and(|runtime| {
                                matches!(
                                    runtime.position,
                                    Position::LeftWing
                                        | Position::RightWing
                                        | Position::AttackingMidfielder
                                        | Position::LeftBack
                                        | Position::RightBack
                                )
                            });
                        if tags.contains(&StatTag::Header)
                            || tags.contains(&StatTag::CounterAttack)
                            || wide
                        {
                            if let Some(casino) = self.casino.as_mut() {
                                casino.note_class_proc(
                                    minute,
                                    PlayerClass::Marauder,
                                    shooter,
                                    "🐺 MARAUDER",
                                    "Overlapping transition bursts forward",
                                    CalloutIntensity::Normal,
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let Some((pass_side, passer_id)) = self.assist_candidate {
                if pass_side == user_side
                    && self.chaos_player_class(passer_id) == Some(PlayerClass::Puppeteer)
                {
                    if let Some(casino) = self.casino.as_mut() {
                        casino.note_class_proc(
                            minute,
                            PlayerClass::Puppeteer,
                            passer_id,
                            "🪆 PUPPETEER",
                            "Key pass sharpens the shooter",
                            CalloutIntensity::Normal,
                        );
                    }
                }
            }
            if result.outcome != ShotOutcome::Goal && tags.contains(&StatTag::BigChance) {
                let choker = self
                    .casino
                    .as_ref()
                    .and_then(|casino| casino.player(shooter))
                    .is_some_and(|runtime| runtime.has_quirk(QuirkId::Choker));
                let delta = if choker { 20 } else { 12 };
                self.chaos_adjust_stress(shooter, delta, minute);
            }
        } else {
            if let Some(sentinel_id) = self.chaos_active_class(user_side, PlayerClass::Sentinel) {
                let wounded_adjacent = self.chaos_adjacent_wounded(sentinel_id);
                let mut block_chance = if wounded_adjacent { 0.24 } else { 0.10 };
                if self.chaos_has_bond(BloodBondKind::IronAbattoir) {
                    block_chance *= 1.25;
                }
                if result.outcome == ShotOutcome::Goal && self.rng.chance_f32(block_chance) {
                    let old = result.outcome;
                    result.outcome = ShotOutcome::Saved;
                    self.casino_convert_shot_outcome(side, old, ShotOutcome::Saved);
                    if let Some(casino) = self.casino.as_mut() {
                        casino.note_class_proc(
                            minute,
                            PlayerClass::Sentinel,
                            sentinel_id,
                            "🗿 SENTINEL",
                            if wounded_adjacent {
                                "Intercepts a lethal blow aimed at a Wounded ally"
                            } else {
                                "Blocks the shot with grim timing"
                            },
                            CalloutIntensity::Big,
                        );
                        casino.note_bond_proc(BloodBondKind::IronAbattoir, minute);
                    }
                } else if result.outcome != ShotOutcome::Goal && self.rng.chance_f32(0.25) {
                    if let Some(casino) = self.casino.as_mut() {
                        casino.note_class_proc(
                            minute,
                            PlayerClass::Sentinel,
                            sentinel_id,
                            "🗿 SENTINEL",
                            "Closes the lane and blocks the attempt",
                            CalloutIntensity::Normal,
                        );
                        casino.note_bond_proc(BloodBondKind::IronAbattoir, minute);
                    }
                }
            }
            if let Some(hex_id) = self.chaos_active_class(user_side, PlayerClass::HexKeeper) {
                if result.outcome != ShotOutcome::Goal {
                    if let Some(casino) = self.casino.as_mut() {
                        casino.note_class_proc(
                            minute,
                            PlayerClass::HexKeeper,
                            hex_id,
                            "🧿 HEX-KEEPER",
                            "Hexes the miss and feeds on the miss",
                            CalloutIntensity::Normal,
                        );
                    }
                }
            }
        }
    }

    fn chaos_on_user_goal(&mut self, scorer: PlayerId, assist: Option<PlayerId>, minute: u8) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        self.chaos_adjust_stress(scorer, -10, minute);
        if let Some(assist) = assist {
            if assist != scorer {
                self.chaos_adjust_stress(assist, -6, minute);
            }
        }
        let active = self.chaos_active_ids(user_side);
        for id in active {
            if id != scorer && Some(id) != assist {
                if let Some(casino) = self.casino.as_mut() {
                    casino.adjust_stress(id, -1);
                }
            }
        }
    }

    fn chaos_on_conceded_goal(&mut self, minute: u8, keeper_id: PlayerId) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        let active = self.chaos_active_ids(user_side);
        for id in active {
            let delta = if id == keeper_id { 14 } else { 10 };
            self.chaos_adjust_stress(id, delta, minute);
        }
    }

    fn chaos_on_shot_saved(&mut self, side: TeamSide, minute: u8, keeper_id: PlayerId) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        if side == user_side {
            return;
        }
        let keeper_class = self.chaos_player_class(keeper_id);
        match keeper_class {
            Some(PlayerClass::Ironclad) => {
                if let Some(casino) = self.casino.as_mut() {
                    casino.note_class_proc(
                        minute,
                        PlayerClass::Ironclad,
                        keeper_id,
                        "🛡️ IRONCLAD",
                        "Save clears the backline's Stress",
                        CalloutIntensity::Big,
                    );
                    casino.ironclad_until_minute = minute.saturating_add(10);
                }
                let defenders = self.chaos_active_defender_ids(user_side);
                for id in defenders {
                    if let Some(casino) = self.casino.as_mut() {
                        casino.adjust_stress(id, -6);
                    }
                }
            }
            Some(PlayerClass::HexKeeper) => {
                if let Some(casino) = self.casino.as_mut() {
                    casino.note_class_proc(
                        minute,
                        PlayerClass::HexKeeper,
                        keeper_id,
                        "🧿 HEX-KEEPER",
                        "The save rattles the shooter's nerves",
                        CalloutIntensity::Normal,
                    );
                }
            }
            _ => {}
        }
        self.chaos_adjust_stress(keeper_id, -5, minute);
    }

    #[allow(dead_code)]
    fn casino_handle_goal(&mut self, _side: TeamSide, _minute: u8, _tags: &[StatTag]) -> u8 {
        1
    }

    #[allow(dead_code)]
    fn casino_update_after_score(&mut self) {}

    fn casino_on_user_pass_completed(&mut self, minute: u8, passer_id: PlayerId, key_pass: bool) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        if let Some(flag_id) = self.chaos_active_class(user_side, PlayerClass::Flagellant) {
            if let Some(casino) = self.casino.as_mut() {
                casino.note_class_proc(
                    minute,
                    PlayerClass::Flagellant,
                    flag_id,
                    "⛓️ FLAGELLANT",
                    "Burns stamina to dominate the midfield",
                    CalloutIntensity::Normal,
                );
            }
        }
        if key_pass && self.chaos_player_class(passer_id) == Some(PlayerClass::Puppeteer) {
            if let Some(casino) = self.casino.as_mut() {
                casino.note_class_proc(
                    minute,
                    PlayerClass::Puppeteer,
                    passer_id,
                    "🪆 PUPPETEER",
                    "Threads a key pass",
                    CalloutIntensity::Normal,
                );
            }
        }
    }

    fn chaos_on_user_dribble(&mut self, minute: u8, player_id: PlayerId) {
        if let Some(class) = self.chaos_player_class(player_id) {
            if let Some(casino) = self.casino.as_mut() {
                match class {
                    PlayerClass::Highwayman => casino.note_class_proc(
                        minute,
                        class,
                        player_id,
                        "🐎 HIGHWAYMAN",
                        "Lethal pace carries the ball forward",
                        CalloutIntensity::Normal,
                    ),
                    PlayerClass::Marauder => casino.note_class_proc(
                        minute,
                        class,
                        player_id,
                        "🐺 MARAUDER",
                        "Overlapping burst down the flank",
                        CalloutIntensity::Normal,
                    ),
                    _ => {}
                }
            }
        }
    }

    fn chaos_on_user_foul(&mut self, _minute: u8) {
        // User fouls are handled through team foul multipliers and card Stress.
    }

    fn chaos_on_opponent_foul(&mut self, minute: u8) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        if let Some(sab_id) = self.chaos_active_class(user_side, PlayerClass::Saboteur) {
            let inquisition = self.chaos_has_bond(BloodBondKind::Inquisition);
            if let Some(casino) = self.casino.as_mut() {
                casino.note_class_proc(
                    minute,
                    PlayerClass::Saboteur,
                    sab_id,
                    "🗡️ SABOTEUR",
                    "Baited a foul from the rattled rival",
                    CalloutIntensity::Normal,
                );
                if inquisition {
                    casino.note_bond_proc(BloodBondKind::Inquisition, minute);
                }
            }
        }
    }

    fn chaos_on_tackle_won(&mut self, tackler_id: PlayerId, victim_id: PlayerId, minute: u8) {
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        if self.chaos_player_class(tackler_id) != Some(PlayerClass::Butcher) {
            return;
        }
        let iron_abattoir = self.chaos_has_bond(BloodBondKind::IronAbattoir);
        if let Some(casino) = self.casino.as_mut() {
            casino.note_class_proc(
                minute,
                PlayerClass::Butcher,
                tackler_id,
                "🪓 BUTCHER",
                "Bone-crunching tackle shreds the target",
                CalloutIntensity::Big,
            );
            if iron_abattoir {
                casino.note_bond_proc(BloodBondKind::IronAbattoir, minute);
            }
        }
        let damage = 5.0 + self.rng.next_f32() * 4.0 + if iron_abattoir { 3.0 } else { 0.0 };
        let knock_chance = if iron_abattoir { 0.16 } else { 0.10 };
        let knocked = self.rng.chance_f32(knock_chance);
        let opponent_side = user_side.other();
        let team = self.team_mut(opponent_side);
        if let Some(victim) = team
            .players
            .iter_mut()
            .find(|player| player.id == victim_id)
        {
            victim.stamina = (victim.stamina - damage).max(0.0);
            if knocked && !victim.injured {
                victim.injured = true;
                victim.stamina = (victim.stamina - 5.0).max(0.0);
            }
        }
    }

    fn casino_tick_end_minute(&mut self, _pressure_start: usize) {
        if self.casino.is_none() {
            return;
        }
        let Some(user_side) = self.chaos_user_side() else {
            return;
        };
        let minute = self.minute;
        if minute % 3 == 0 {
            let active: Vec<(PlayerId, f32)> = {
                let team = self.team(user_side);
                team.lineup
                    .iter()
                    .filter_map(|index| {
                        let player = &team.players[*index];
                        if player.sent_off {
                            None
                        } else {
                            Some((player.id, player.stamina))
                        }
                    })
                    .collect()
            };
            for (id, stamina) in active {
                if stamina < 55.0 {
                    let delta = if stamina < 35.0 { 7 } else { 4 };
                    self.chaos_adjust_stress(id, delta, minute);
                }
            }
        }
        let exhausted: Vec<(PlayerId, f32)> = {
            let team = self.team(user_side);
            team.lineup
                .iter()
                .filter_map(|index| {
                    let player = &team.players[*index];
                    if player.sent_off || player.stamina >= 20.0 {
                        None
                    } else {
                        Some((player.id, player.stamina))
                    }
                })
                .collect()
        };
        for (id, stamina) in exhausted {
            let chance = if stamina < 10.0 { 0.10 } else { 0.05 };
            if self.rng.chance_f32(chance) {
                let wound = self
                    .casino
                    .as_ref()
                    .and_then(|casino| casino.player(id))
                    .map(|player| player.wound)
                    .unwrap_or(WoundState::Healthy);
                match wound {
                    WoundState::Wounded => self.chaos_claim_player(id, minute),
                    WoundState::Battered => self.chaos_raise_wound(id, WoundState::Wounded, minute),
                    WoundState::Healthy => self.chaos_raise_wound(id, WoundState::Battered, minute),
                }
                let team = self.team_mut(user_side);
                if let Some(player) = team.players.iter_mut().find(|player| player.id == id) {
                    player.stamina = (player.stamina - 4.0).max(0.0);
                }
            }
        }
    }

    /// Update per-player pressure from this minute's events, decay calm players,
    /// and emit state-transition events. Never consumes RNG.
    fn update_pressure(&mut self, minute_start: usize) {
        struct OldState {
            side: TeamSide,
            index: usize,
            id: PlayerId,
            state: PressureState,
        }

        let mut old_states = Vec::with_capacity(self.home.players.len() + self.away.players.len());
        for (side, team) in [(TeamSide::Home, &self.home), (TeamSide::Away, &self.away)] {
            for (index, player) in team.players.iter().enumerate() {
                old_states.push(OldState {
                    side,
                    index,
                    id: player.id,
                    state: player.pressure_state(),
                });
            }
        }

        let minute = self.minute;
        let minute_events = self.events[minute_start..].to_vec();
        let mut touched: HashSet<PlayerId> = HashSet::new();
        let mut triggers: HashMap<PlayerId, (i32, PressureTrigger)> = HashMap::new();

        for event in &minute_events {
            match event {
                MatchEvent::Pass {
                    ctx,
                    from,
                    completed,
                    interceptor,
                    ..
                } => {
                    let Some(side) = ctx.side else {
                        continue;
                    };
                    if *completed || ctx.tags.contains(&StatTag::Foul) {
                        continue;
                    }
                    self.record_duel_loss(side, *from, minute, 5, &mut touched, &mut triggers);
                    if let Some(interceptor) = interceptor {
                        self.record_duel_win(
                            side.other(),
                            *interceptor,
                            minute,
                            &mut touched,
                            &mut triggers,
                        );
                    }
                }
                MatchEvent::Dribble {
                    ctx,
                    player,
                    completed,
                    tackler,
                    ..
                } => {
                    let Some(side) = ctx.side else {
                        continue;
                    };
                    if *completed || ctx.tags.contains(&StatTag::Foul) {
                        continue;
                    }
                    self.record_duel_loss(side, *player, minute, 7, &mut touched, &mut triggers);
                    if let Some(tackler) = tackler {
                        self.record_duel_win(
                            side.other(),
                            *tackler,
                            minute,
                            &mut touched,
                            &mut triggers,
                        );
                    }
                }
                MatchEvent::ShotOffTarget { ctx, shooter, .. } => {
                    if ctx.tags.contains(&StatTag::BigChance) {
                        if let Some(side) = ctx.side {
                            self.adjust_pressure(
                                side,
                                *shooter,
                                -28,
                                PressureTrigger::BigChanceMissed,
                                &mut touched,
                                &mut triggers,
                            );
                        }
                    }
                }
                MatchEvent::Woodwork { ctx, shooter, .. } => {
                    if ctx.tags.contains(&StatTag::BigChance) {
                        if let Some(side) = ctx.side {
                            self.adjust_pressure(
                                side,
                                *shooter,
                                -18,
                                PressureTrigger::BigChanceMissed,
                                &mut touched,
                                &mut triggers,
                            );
                        }
                    }
                }
                MatchEvent::Save {
                    ctx,
                    keeper,
                    shooter,
                    xg,
                } => {
                    let Some(side) = ctx.side else {
                        continue;
                    };
                    let big = ctx.tags.contains(&StatTag::BigChance) || *xg >= 0.16;
                    if big {
                        self.adjust_pressure(
                            side,
                            *shooter,
                            -22,
                            PressureTrigger::BigChanceMissed,
                            &mut touched,
                            &mut triggers,
                        );
                    }
                    let keeper_side = side.other();
                    let delta = if big { 20 } else { 3 };
                    self.adjust_pressure(
                        keeper_side,
                        *keeper,
                        delta,
                        PressureTrigger::BigSave,
                        &mut touched,
                        &mut triggers,
                    );
                    if big {
                        let bonus = {
                            let team = self.team_mut(keeper_side);
                            if let Some(player) =
                                team.players.iter_mut().find(|player| player.id == *keeper)
                            {
                                player.big_saves = player.big_saves.saturating_add(1);
                                if player.big_saves == 2 {
                                    22
                                } else {
                                    0
                                }
                            } else {
                                0
                            }
                        };
                        if bonus > 0 {
                            self.adjust_pressure(
                                keeper_side,
                                *keeper,
                                bonus,
                                PressureTrigger::BigSave,
                                &mut touched,
                                &mut triggers,
                            );
                        }
                    }
                }
                MatchEvent::Goal {
                    ctx,
                    scorer,
                    assist,
                    ..
                } => {
                    let Some(side) = ctx.side else {
                        continue;
                    };
                    let other = side.other();
                    self.adjust_pressure(
                        side,
                        *scorer,
                        44,
                        PressureTrigger::Goal,
                        &mut touched,
                        &mut triggers,
                    );
                    if let Some(assist) = assist {
                        self.adjust_pressure(
                            side,
                            *assist,
                            30,
                            PressureTrigger::Assist,
                            &mut touched,
                            &mut triggers,
                        );
                    }
                    let mut skip = vec![*scorer];
                    if let Some(assist) = assist {
                        skip.push(*assist);
                    }
                    self.adjust_on_pitch(
                        side,
                        &skip,
                        5,
                        PressureTrigger::TeamGoal,
                        &mut touched,
                        &mut triggers,
                    );

                    self.adjust_on_pitch(
                        other,
                        &[],
                        -6,
                        PressureTrigger::ConcededGoal,
                        &mut touched,
                        &mut triggers,
                    );
                    if let Some(keeper) = self.on_pitch_keeper_id(other) {
                        self.adjust_pressure(
                            other,
                            keeper,
                            -5,
                            PressureTrigger::ConcededGoal,
                            &mut touched,
                            &mut triggers,
                        );
                    }
                    let previous = self.last_conceded_goal_minute[other.index()];
                    let quick = previous
                        .is_some_and(|minute| minute <= self.minute && self.minute - minute <= 15);
                    if quick {
                        self.adjust_on_pitch(
                            other,
                            &[],
                            -26,
                            PressureTrigger::QuickGoalsConceded,
                            &mut touched,
                            &mut triggers,
                        );
                        if let Some(keeper) = self.on_pitch_keeper_id(other) {
                            self.adjust_pressure(
                                other,
                                keeper,
                                -4,
                                PressureTrigger::QuickGoalsConceded,
                                &mut touched,
                                &mut triggers,
                            );
                        }
                    }
                    self.last_conceded_goal_minute[other.index()] = Some(minute);
                }
                MatchEvent::YellowCard { ctx, player, .. } => {
                    if let Some(side) = ctx.side {
                        self.adjust_pressure(
                            side,
                            *player,
                            -30,
                            PressureTrigger::YellowCard,
                            &mut touched,
                            &mut triggers,
                        );
                    }
                }
                MatchEvent::KickOff { .. }
                | MatchEvent::HighlightStart { .. }
                | MatchEvent::RedCard { .. }
                | MatchEvent::Injury { .. }
                | MatchEvent::Substitution { .. }
                | MatchEvent::FullTime { .. }
                | MatchEvent::PressureShift { .. }
                | MatchEvent::ShotOnTarget { .. } => {}
            }
        }

        // Calm minutes drift back toward composed. A high-leadership captain on
        // the pitch speeds a rattled teammate's recovery.
        for side in [TeamSide::Home, TeamSide::Away] {
            let leader = self.team(side).active_leader();
            let recovery_leader = leader.and_then(|(id, leadership)| {
                if leadership >= CAPTAIN_LEADERSHIP_THRESHOLD {
                    Some(id)
                } else {
                    None
                }
            });
            let lineup = self.team(side).lineup.clone();
            let team = self.team_mut(side);
            for index in lineup {
                let player = &mut team.players[index];
                if player.sent_off || touched.contains(&player.id) || player.pressure == 0 {
                    continue;
                }
                let mut decay = PRESSURE_DECAY_PER_MINUTE;
                if player.pressure < 0
                    && player.pressure_state() == PressureState::Rattled
                    && recovery_leader.is_some_and(|leader_id| leader_id != player.id)
                {
                    decay = CAPTAIN_RECOVERY_DECAY;
                }
                if player.pressure > 0 {
                    player.pressure = (player.pressure - decay).max(0);
                } else {
                    player.pressure = (player.pressure + decay).min(0);
                }
            }
        }

        for old in old_states {
            let new_state = {
                let team = self.team(old.side);
                team.players[old.index].pressure_state()
            };
            if new_state == old.state || new_state == PressureState::Composed {
                continue;
            }
            let trigger = triggers
                .get(&old.id)
                .map(|(_, trigger)| *trigger)
                .unwrap_or(PressureTrigger::Composure);
            let zone = self.ball_zone;
            self.emit(MatchEvent::PressureShift {
                ctx: EventContext::new(minute, zone, Some(old.side)),
                player: old.id,
                state: new_state,
                trigger,
            });
        }
    }

    fn adjust_pressure(
        &mut self,
        side: TeamSide,
        player_id: PlayerId,
        raw_delta: i32,
        trigger: PressureTrigger,
        touched: &mut HashSet<PlayerId>,
        triggers: &mut HashMap<PlayerId, (i32, PressureTrigger)>,
    ) {
        let (mut delta, big_game_active, hot_head, leader_dampen) = {
            let team = self.team(side);
            let Some(player) = team.players.iter().find(|player| player.id == player_id) else {
                return;
            };
            let leader = team.active_leader();
            let dampen = if raw_delta < 0 {
                leader
                    .filter(|(leader_id, leadership)| {
                        *leader_id != player_id && *leadership >= CAPTAIN_LEADERSHIP_THRESHOLD
                    })
                    .map(|(_, leadership)| captain_dampen_factor(leadership))
                    .unwrap_or(1.0)
            } else {
                1.0
            };
            (
                raw_delta,
                player.big_game_active,
                player.traits.contains(&PlayerTrait::HotHead),
                dampen,
            )
        };
        if delta < 0 {
            if hot_head {
                delta = scale_delta(delta, HOT_HEAD_NEGATIVE_MULTIPLIER);
            }
            delta = scale_delta(delta, leader_dampen);
        } else if delta > 0 {
            if big_game_active {
                delta = scale_delta(delta, BIG_GAME_POSITIVE_MULTIPLIER);
            }
        }
        if delta == 0 {
            return;
        }

        let team = self.team_mut(side);
        let Some(player) = team
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
        else {
            return;
        };
        player.pressure = clamp_pressure(i32::from(player.pressure) + delta);
        touched.insert(player_id);
        let weight = delta.abs();
        let should_replace = triggers
            .get(&player_id)
            .is_none_or(|(current_weight, _)| weight >= *current_weight);
        if should_replace {
            triggers.insert(player_id, (weight, trigger));
        }
    }

    fn adjust_on_pitch(
        &mut self,
        side: TeamSide,
        skip: &[PlayerId],
        delta: i32,
        trigger: PressureTrigger,
        touched: &mut HashSet<PlayerId>,
        triggers: &mut HashMap<PlayerId, (i32, PressureTrigger)>,
    ) {
        let ids: Vec<PlayerId> = {
            let team = self.team(side);
            team.lineup
                .iter()
                .filter_map(|index| {
                    let player = &team.players[*index];
                    if player.sent_off || skip.contains(&player.id) {
                        None
                    } else {
                        Some(player.id)
                    }
                })
                .collect()
        };
        for id in ids {
            self.adjust_pressure(side, id, delta, trigger, touched, triggers);
        }
    }

    fn record_duel_win(
        &mut self,
        side: TeamSide,
        player_id: PlayerId,
        minute: u8,
        touched: &mut HashSet<PlayerId>,
        triggers: &mut HashMap<PlayerId, (i32, PressureTrigger)>,
    ) {
        let bonus = {
            let team = self.team_mut(side);
            let Some(player) = team
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
            else {
                return;
            };
            if player
                .last_duel_win_minute
                .is_some_and(|last| minute >= last && minute - last <= 8)
            {
                player.duel_win_streak = player.duel_win_streak.saturating_add(1);
            } else {
                player.duel_win_streak = 1;
            }
            player.last_duel_win_minute = Some(minute);
            if player.duel_win_streak >= 2 {
                22
            } else {
                0
            }
        };
        self.adjust_pressure(
            side,
            player_id,
            12,
            PressureTrigger::DuelsWon,
            touched,
            triggers,
        );
        if bonus > 0 {
            self.adjust_pressure(
                side,
                player_id,
                bonus,
                PressureTrigger::DuelsWon,
                touched,
                triggers,
            );
        }
    }

    fn record_duel_loss(
        &mut self,
        side: TeamSide,
        player_id: PlayerId,
        minute: u8,
        base_penalty: i32,
        touched: &mut HashSet<PlayerId>,
        triggers: &mut HashMap<PlayerId, (i32, PressureTrigger)>,
    ) {
        let bonus = {
            let team = self.team_mut(side);
            let Some(player) = team
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
            else {
                return;
            };
            if player
                .last_duel_loss_minute
                .is_some_and(|last| minute >= last && minute - last <= 8)
            {
                player.duel_loss_streak = player.duel_loss_streak.saturating_add(1);
            } else {
                player.duel_loss_streak = 1;
            }
            player.last_duel_loss_minute = Some(minute);
            if player.duel_loss_streak >= 2 {
                14
            } else {
                0
            }
        };
        self.adjust_pressure(
            side,
            player_id,
            -base_penalty,
            PressureTrigger::DuelsLost,
            touched,
            triggers,
        );
        if bonus > 0 {
            self.adjust_pressure(
                side,
                player_id,
                -bonus,
                PressureTrigger::DuelsLost,
                touched,
                triggers,
            );
        }
    }

    fn on_pitch_keeper_id(&self, side: TeamSide) -> Option<PlayerId> {
        let team = self.team(side);
        team.lineup
            .iter()
            .map(|index| &team.players[*index])
            .find(|player| player.position == Position::Goalkeeper && !player.sent_off)
            .map(|player| player.id)
    }

    fn simulate_shootout(&mut self) -> ShootoutResult {
        let home_takers = penalty_takers(&self.home);
        let away_takers = penalty_takers(&self.away);
        let home_keeper = penalty_keeper(&self.home);
        let away_keeper = penalty_keeper(&self.away);
        let home_keeper_skill = keeper_penalty_skill(&self.home, home_keeper);
        let away_keeper_skill = keeper_penalty_skill(&self.away, away_keeper);
        let chaos_overdrive = self.casino.as_ref().is_some_and(|casino| {
            casino
                .modifiers
                .run_modifiers
                .contains(&RunModifier::ChaosOverdrive)
        });
        let build_detail = self.casino.is_some();
        let casino_user_side = self.casino.as_ref().map(|c| c.modifiers.user_side);
        let mut home_penalty_bonus = 0.0f32;
        let mut away_penalty_bonus = 0.0f32;
        if chaos_overdrive {
            home_penalty_bonus += 0.03;
            away_penalty_bonus += 0.03;
        }
        let user_keeper_id = casino_user_side.map(|side| match side {
            TeamSide::Home => home_keeper,
            TeamSide::Away => away_keeper,
        });
        let has_hex_keeper = user_keeper_id
            .is_some_and(|id| self.chaos_player_class(id) == Some(PlayerClass::HexKeeper));
        if has_hex_keeper {
            match casino_user_side {
                Some(TeamSide::Home) => away_penalty_bonus -= 0.10,
                Some(TeamSide::Away) => home_penalty_bonus -= 0.10,
                None => {}
            }
        }
        let player_name = |team: &TeamRuntime, id: PlayerId| -> String {
            team.players
                .iter()
                .find(|player| player.id == id)
                .map_or_else(|| "Unknown".to_string(), |player| player.name.clone())
        };
        let home_keeper_name = player_name(&self.home, home_keeper);
        let away_keeper_name = player_name(&self.away, away_keeper);
        let mut home_score = 0u8;
        let mut away_score = 0u8;
        let mut kicks = Vec::new();
        let mut detail_kicks: Vec<PenaltyKickEvent> = Vec::new();
        let mut home_index = 0usize;
        let mut away_index = 0usize;
        let take_kick = |rng: &mut SplitMix64,
                         taker: PlayerId,
                         team: &TeamRuntime,
                         keeper_skill: f32,
                         penalty_bonus: f32|
         -> (bool, f32, f32) {
            let taker_skill = team
                .players
                .iter()
                .find(|player| player.id == taker)
                .map_or(0.55, |player| {
                    (player.effective_finishing() * 20.0 + player.effective_composure() * 20.0)
                        / 40.0
                });
            let base = (0.74 + 0.20 * taker_skill - 0.16 * keeper_skill).clamp(0.45, 0.93);
            let chance = if penalty_bonus == 0.0 {
                base
            } else {
                (base + penalty_bonus).clamp(0.30, 0.97)
            };
            let roll = rng.next_f32();
            let scored = roll < chance.clamp(0.0, 1.0);
            (scored, roll, chance)
        };
        let classify = |scored: bool, roll: f32, chance: f32| -> PenaltyKickOutcome {
            if scored {
                PenaltyKickOutcome::Goal
            } else {
                let span = (1.0 - chance).max(0.0001);
                let position = ((roll - chance) / span).clamp(0.0, 0.999);
                if position < 0.55 {
                    PenaltyKickOutcome::Saved
                } else if position < if chaos_overdrive { 0.82 } else { 0.72 } {
                    PenaltyKickOutcome::Woodwork
                } else {
                    PenaltyKickOutcome::Missed
                }
            }
        };
        let perk_for = |kick_side: TeamSide,
                        outcome: PenaltyKickOutcome,
                        _sudden_death: bool|
         -> Option<String> {
            let user_side = casino_user_side?;
            if kick_side != user_side && has_hex_keeper {
                match outcome {
                    PenaltyKickOutcome::Saved
                    | PenaltyKickOutcome::Woodwork
                    | PenaltyKickOutcome::Missed => Some("🧿 HEX-KEEPER!".to_string()),
                    PenaltyKickOutcome::Goal => None,
                }
            } else {
                None
            }
        };
        for round in 0..5u8 {
            let round_number = round + 1;
            let home_taker = home_takers[home_index % home_takers.len()];
            home_index += 1;
            let (scored, roll, chance) = take_kick(
                &mut self.rng,
                home_taker,
                &self.home,
                away_keeper_skill,
                home_penalty_bonus,
            );
            if scored {
                home_score = home_score.saturating_add(1);
            }
            kicks.push(ShootoutKick {
                side: TeamSide::Home,
                taker: home_taker,
                scored,
            });
            if build_detail {
                let outcome = classify(scored, roll, chance);
                detail_kicks.push(PenaltyKickEvent {
                    round: round_number,
                    side: TeamSide::Home,
                    kicker_name: player_name(&self.home, home_taker),
                    keeper_name: away_keeper_name.clone(),
                    outcome,
                    perk_proc: perk_for(TeamSide::Home, outcome, false),
                    home_score_after: home_score,
                    away_score_after: away_score,
                    is_sudden_death: false,
                });
            }
            let home_remaining = 4 - round;
            if away_score > home_score.saturating_add(home_remaining) {
                break;
            }
            let away_taker = away_takers[away_index % away_takers.len()];
            away_index += 1;
            let (scored, roll, chance) = take_kick(
                &mut self.rng,
                away_taker,
                &self.away,
                home_keeper_skill,
                away_penalty_bonus,
            );
            if scored {
                away_score = away_score.saturating_add(1);
            }
            kicks.push(ShootoutKick {
                side: TeamSide::Away,
                taker: away_taker,
                scored,
            });
            if build_detail {
                let outcome = classify(scored, roll, chance);
                detail_kicks.push(PenaltyKickEvent {
                    round: round_number,
                    side: TeamSide::Away,
                    kicker_name: player_name(&self.away, away_taker),
                    keeper_name: home_keeper_name.clone(),
                    outcome,
                    perk_proc: perk_for(TeamSide::Away, outcome, false),
                    home_score_after: home_score,
                    away_score_after: away_score,
                    is_sudden_death: false,
                });
            }
            let away_remaining = 4 - round;
            if home_score > away_score.saturating_add(away_remaining) {
                break;
            }
        }
        let mut sudden_death = false;
        let mut sudden_round = 5u8;
        while home_score == away_score {
            sudden_death = true;
            sudden_round = sudden_round.saturating_add(1);
            let home_taker = home_takers[home_index % home_takers.len()];
            home_index += 1;
            let (home_scored, roll, chance) = take_kick(
                &mut self.rng,
                home_taker,
                &self.home,
                away_keeper_skill,
                home_penalty_bonus,
            );
            if home_scored {
                home_score = home_score.saturating_add(1);
            }
            kicks.push(ShootoutKick {
                side: TeamSide::Home,
                taker: home_taker,
                scored: home_scored,
            });
            if build_detail {
                let outcome = classify(home_scored, roll, chance);
                detail_kicks.push(PenaltyKickEvent {
                    round: sudden_round,
                    side: TeamSide::Home,
                    kicker_name: player_name(&self.home, home_taker),
                    keeper_name: away_keeper_name.clone(),
                    outcome,
                    perk_proc: perk_for(TeamSide::Home, outcome, true),
                    home_score_after: home_score,
                    away_score_after: away_score,
                    is_sudden_death: true,
                });
            }
            let away_taker = away_takers[away_index % away_takers.len()];
            away_index += 1;
            let (away_scored, roll, chance) = take_kick(
                &mut self.rng,
                away_taker,
                &self.away,
                home_keeper_skill,
                away_penalty_bonus,
            );
            if away_scored {
                away_score = away_score.saturating_add(1);
            }
            kicks.push(ShootoutKick {
                side: TeamSide::Away,
                taker: away_taker,
                scored: away_scored,
            });
            if build_detail {
                let outcome = classify(away_scored, roll, chance);
                detail_kicks.push(PenaltyKickEvent {
                    round: sudden_round,
                    side: TeamSide::Away,
                    kicker_name: player_name(&self.away, away_taker),
                    keeper_name: home_keeper_name.clone(),
                    outcome,
                    perk_proc: perk_for(TeamSide::Away, outcome, true),
                    home_score_after: home_score,
                    away_score_after: away_score,
                    is_sudden_death: true,
                });
            }
        }
        let winner = if home_score > away_score {
            TeamSide::Home
        } else {
            TeamSide::Away
        };
        let detail = if build_detail {
            Some(PenaltyShootoutDetail {
                home_penalties: home_score,
                away_penalties: away_score,
                winner,
                sudden_death,
                kicks: detail_kicks,
            })
        } else {
            None
        };
        ShootoutResult {
            home_penalties: home_score,
            away_penalties: away_score,
            winner,
            sudden_death,
            kicks,
            detail,
        }
    }

    fn resolve_possession(&mut self) {
        let side = self.possession;
        let progress = self.team_progress(side);
        let counter_active = self.counter_side == Some(side);
        if counter_active {
            self.counter_side = None;
        }
        if progress >= 1 {
            let chance = self.shot_chance(side, progress, counter_active);
            if self.rng.chance_f32(chance) {
                self.take_shot(side, progress, counter_active);
                return;
            }
        }

        if self.rng.chance_f32(self.dribble_chance(side, progress)) {
            self.take_dribble(side, progress, counter_active);
        } else {
            self.take_pass(side, progress, counter_active);
        }
    }

    fn take_pass(&mut self, side: TeamSide, progress: u8, counter_active: bool) {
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
                counter_active,
                self.high_stakes,
                self.directive,
            ),
            TeamSide::Away => resolve_pass(
                &mut self.rng,
                &mut self.away,
                &mut self.home,
                progress,
                lane,
                carrier,
                highlight_open,
                counter_active,
                self.high_stakes,
                self.directive,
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

        if let Some(user_side) = self.chaos_user_side() {
            if side == user_side {
                if result.completed {
                    let key_pass = result.tags.contains(&StatTag::KeyPass);
                    self.casino_on_user_pass_completed(minute, result.from, key_pass);
                } else if result.foul {
                    self.chaos_on_opponent_foul(minute);
                }
            } else if !result.completed {
                if result.foul {
                    self.chaos_on_user_foul(minute);
                } else if let Some(interceptor) = result.interceptor {
                    self.chaos_on_tackle_won(interceptor, result.from, minute);
                }
            }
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
            self.broken_marking = None;
            self.register_counter(other, side);
        }
    }

    fn take_dribble(&mut self, side: TeamSide, progress: u8, counter_active: bool) {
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
                counter_active,
                self.high_stakes,
                self.directive,
            ),
            TeamSide::Away => resolve_dribble(
                &mut self.rng,
                &mut self.away,
                &mut self.home,
                progress,
                lane,
                carrier,
                highlight_open,
                counter_active,
                self.high_stakes,
                self.directive,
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

        if let Some(user_side) = self.chaos_user_side() {
            if side == user_side {
                if result.completed {
                    self.chaos_on_user_dribble(minute, result.player);
                } else if result.foul {
                    self.chaos_on_opponent_foul(minute);
                }
            } else if !result.completed {
                if result.foul {
                    self.chaos_on_user_foul(minute);
                } else if let Some(tackler) = result.tackler {
                    self.chaos_on_tackle_won(tackler, result.player, minute);
                }
            }
        }

        if result.completed {
            let new_zone = zone_for_team(side, result.new_progress, result.new_lane);
            self.ball_zone = new_zone;
            self.carrier = Some(result.player);
            self.assist_candidate = None;
            self.direct_focus = None;
            if result.broke_marking {
                self.broken_marking = Some(side);
            }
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
            self.broken_marking = None;
            self.register_counter(other, side);
        }
    }

    fn take_shot(&mut self, side: TeamSide, progress: u8, counter_active: bool) {
        let minute = self.minute;
        let zone = self.ball_zone;
        let other = side.other();
        let lane = self.team_lane(side, zone.lane);
        let carrier = self.carrier;
        let highlight_open = self.highlight_open;
        let direct_focus = self.direct_focus;
        let assist_candidate = self.assist_candidate;
        let broken_marking = self.broken_marking == Some(side);
        let casino_bias = self.casino_prepare_shot(side, progress, counter_active);

        let mut result = match side {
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
                counter_active,
                broken_marking,
                self.directive,
                casino_bias,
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
                counter_active,
                broken_marking,
                self.directive,
                casino_bias,
            ),
        };
        self.broken_marking = None;
        self.casino_pre_outcome(side, minute, progress, counter_active, &mut result);

        if result.start_highlight {
            self.events.push(MatchEvent::HighlightStart {
                ctx: EventContext::new(minute, zone, Some(side)),
            });
            self.highlight_open = true;
        }

        let ctx = EventContext::new(minute, zone, Some(side)).with_tags(result.tags.clone());
        match result.outcome {
            ShotOutcome::Goal => {
                let score_add = 1u8;
                self.score = match side {
                    TeamSide::Home => (self.score.0.saturating_add(score_add), self.score.1),
                    TeamSide::Away => (self.score.0, self.score.1.saturating_add(score_add)),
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
                if let Some(user_side) = self.chaos_user_side() {
                    if side == user_side {
                        self.chaos_on_user_goal(result.shooter, assist, minute);
                    } else {
                        self.chaos_on_conceded_goal(minute, result.keeper);
                    }
                }
                self.possession = other;
                self.ball_zone = Zone::KICKOFF;
                self.carrier = None;
                self.highlight_open = false;
                self.assist_candidate = None;
                self.direct_focus = None;
            }
            ShotOutcome::Saved => {
                self.chaos_on_shot_saved(side, minute, result.keeper);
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
        if let Some(user_side) = self.chaos_user_side() {
            if side == user_side {
                let delta = if card.red { 25 } else { 18 };
                self.chaos_adjust_stress(player_id, delta, minute);
            } else {
                let inquisition = self.chaos_has_bond(BloodBondKind::Inquisition);
                if let Some(sab_id) = self.chaos_active_class(user_side, PlayerClass::Saboteur) {
                    if let Some(casino) = self.casino.as_mut() {
                        casino.note_class_proc(
                            minute,
                            PlayerClass::Saboteur,
                            sab_id,
                            "🗡️ SABOTEUR",
                            "Rival discipline collapses into a card",
                            CalloutIntensity::Big,
                        );
                        if inquisition {
                            casino.note_bond_proc(BloodBondKind::Inquisition, minute);
                        }
                    }
                }
            }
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
            let fatigue = 1.0 + (1.0 - team.fatigue_factor()) * 1.2;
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
        if self.casino.is_some() {
            self.chaos_on_injury(side, severity.0, severity.1, minute);
        }
    }

    fn drain_stamina(&mut self, side: TeamSide) {
        let possession = self.possession == side;
        let directive = self.directive;
        if let Some(user_side) = self.chaos_user_side() {
            if side == user_side {
                let multiplier = {
                    let team = self.team(side);
                    let mut sum = 0.0f32;
                    let mut count = 0.0f32;
                    for index in &team.lineup {
                        let player = &team.players[*index];
                        if player.sent_off {
                            continue;
                        }
                        let mut personal = 1.0f32;
                        if let Some(casino) = &self.casino {
                            if let Some(runtime) = casino.player(player.id) {
                                if let Some(trinket) = runtime.trinket {
                                    personal *= trinket_effects(trinket).stamina_drain_mult;
                                }
                                if runtime.has_quirk(QuirkId::IronLungs) {
                                    personal *= 0.80;
                                }
                                if runtime.has_quirk(QuirkId::FrailLungs) {
                                    personal *= 1.25;
                                }
                            }
                        }
                        sum += personal;
                        count += 1.0;
                    }
                    if count > 0.0 {
                        (sum / count).clamp(0.6, 1.5)
                    } else {
                        1.0
                    }
                };
                match side {
                    TeamSide::Home => self.home.drain_stamina_casino(
                        &mut self.rng,
                        possession,
                        directive,
                        multiplier,
                    ),
                    TeamSide::Away => self.away.drain_stamina_casino(
                        &mut self.rng,
                        possession,
                        directive,
                        multiplier,
                    ),
                }
                return;
            }
        }
        match side {
            TeamSide::Home => self
                .home
                .drain_stamina(&mut self.rng, possession, directive),
            TeamSide::Away => self
                .away
                .drain_stamina(&mut self.rng, possession, directive),
        }
    }

    fn shot_chance(&self, side: TeamSide, progress: u8, counter_active: bool) -> f32 {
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
        let block =
            opponent.tactics.pressing.chance_quality() * opponent.tactics.high_press_exposure();
        let short_buildup = if style == PassingStyle::Short && progress == 4 {
            1.01
        } else {
            1.0
        };
        let attribute_edge = team.ratings.retention - opponent.ratings.recovery;
        let shot_selectivity = (1.0 - SHOT_ATTR_DIFF_SCALE * attribute_edge)
            .clamp(1.0 - SHOT_ATTR_DIFF_LIMIT, 1.0 + SHOT_ATTR_DIFF_LIMIT);
        let chance = (base
            * ratio
            * mentality.shot_bias()
            * style.shot_bias()
            * block
            * short_buildup
            * shot_selectivity
            * if counter_active { 1.12 } else { 1.0 })
        .clamp(0.0, 0.90);
        if let Some(casino) = &self.casino {
            if side == casino.modifiers.user_side {
                let mut multiplier = 1.0f32;
                let team = self.team(side);
                let mut selfish_quirk = false;
                let mut selfish_affliction = casino.selfish_active;
                let mut highwayman = false;
                for index in &team.lineup {
                    let player = &team.players[*index];
                    if player.sent_off {
                        continue;
                    }
                    if let Some(runtime) = casino.player(player.id) {
                        if runtime.has_quirk(QuirkId::Selfish) {
                            selfish_quirk = true;
                        }
                        if runtime.affliction() == Some(AfflictionKind::Selfish) {
                            selfish_affliction = true;
                        }
                        if runtime.class == Some(PlayerClass::Highwayman) {
                            highwayman = true;
                        }
                    }
                }
                if selfish_quirk {
                    multiplier *= 1.06;
                }
                if selfish_affliction {
                    multiplier *= 1.15;
                }
                if counter_active && highwayman {
                    multiplier *= 1.08;
                }
                return (chance * multiplier).clamp(0.0, 0.92);
            }
        }
        chance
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
        let chance = (base + pace_bonus + chaos + own_half).clamp(0.03, 0.38);
        let _ = side;
        chance
    }

    fn effective_attack(&self, side: TeamSide) -> f32 {
        let base = self.team(side).ratings.attack;
        let day = match side {
            TeamSide::Home => self.home_day,
            TeamSide::Away => self.away_day,
        };
        let fatigue = 0.55 + 0.45 * self.team(side).fatigue_factor();
        let standard = if side == TeamSide::Home {
            base * 1.36 * day * fatigue
        } else {
            base * day * fatigue
        };
        self.casino_team_multiplier(side)
            .map_or(standard, |multiplier| standard * multiplier)
    }

    fn effective_defence(&self, side: TeamSide) -> f32 {
        let base = self.team(side).ratings.defence;
        let day = match side {
            TeamSide::Home => self.home_day,
            TeamSide::Away => self.away_day,
        };
        let fatigue = 0.55 + 0.45 * self.team(side).fatigue_factor();
        let standard = if side == TeamSide::Home {
            base * 1.11 * day * fatigue
        } else {
            base * day * fatigue
        };
        self.casino_team_multiplier(side)
            .map_or(standard, |multiplier| standard * multiplier)
    }

    fn casino_team_multiplier(&self, side: TeamSide) -> Option<f32> {
        let casino = self.casino.as_ref()?;
        if casino.modifiers.user_side != side {
            return None;
        }
        let team = self.team(side);
        let mut multiplier = 1.0f32;
        if casino.ironclad_until_minute >= self.minute {
            multiplier *= 1.05;
        }
        for bond in &casino.modifiers.bonds {
            match bond.kind {
                BloodBondKind::SwornBrethren => multiplier *= 1.04,
                BloodBondKind::Inquisition => multiplier *= 1.05,
                BloodBondKind::IronAbattoir => multiplier *= 1.03,
                BloodBondKind::GallowsCross => multiplier *= 1.02,
                BloodBondKind::Guillotine => {}
            }
        }
        let mut field_marshal = false;
        let mut flagellant = 1.0f32;
        for index in &team.lineup {
            let player = &team.players[*index];
            if player.sent_off {
                continue;
            }
            if let Some(runtime) = casino.player(player.id) {
                if runtime.has_quirk(QuirkId::FieldMarshal) {
                    field_marshal = true;
                }
                if runtime.class == Some(PlayerClass::Flagellant) {
                    let bonus = if runtime.stress >= 50 { 1.10 } else { 1.06 };
                    flagellant = flagellant.max(bonus);
                }
                if runtime.class == Some(PlayerClass::Sentinel) {
                    multiplier *= 1.02;
                }
                if runtime.is_virtuous() {
                    multiplier *= 1.03;
                }
                if runtime.affliction() == Some(AfflictionKind::Rattled) {
                    multiplier *= 0.97;
                }
            }
        }
        if field_marshal {
            multiplier *= 1.03;
        }
        multiplier *= flagellant;
        Some(multiplier.clamp(0.70, 1.35))
    }

    /// A deep, direct side that wins the ball from an aggressive high press
    /// gets one immediate chance to break in behind.
    fn register_counter(&mut self, counter_side: TeamSide, losing_side: TeamSide) {
        let counter_tactics = self.team(counter_side).tactics;
        let losing_tactics = self.team(losing_side).tactics;
        self.counter_side =
            if counter_tactics.is_direct_counter() && losing_tactics.is_high_press_aggression() {
                Some(counter_side)
            } else {
                None
            };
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
            extra_time: self.extra_time,
            shootout: self.shootout.clone(),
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
            extra_time: self.extra_time,
            shootout: self.shootout,
        }
    }
}

fn penalty_takers(team: &TeamRuntime) -> Vec<PlayerId> {
    let mut available: Vec<(usize, PlayerId, u8)> = team
        .players
        .iter()
        .enumerate()
        .filter(|(_, player)| !player.sent_off)
        .map(|(index, player)| {
            (
                index,
                player.id,
                player
                    .attributes
                    .finishing
                    .saturating_add(player.attributes.composure),
            )
        })
        .collect();
    available.sort_by(|first, second| second.2.cmp(&first.2).then_with(|| first.1.cmp(&second.1)));
    let mut takers: Vec<PlayerId> = available.into_iter().take(5).map(|entry| entry.1).collect();
    if takers.is_empty() {
        if let Some(player) = team.players.first() {
            takers.push(player.id);
        }
    }
    takers
}

fn penalty_keeper(team: &TeamRuntime) -> PlayerId {
    team.players
        .iter()
        .filter(|player| !player.sent_off)
        .max_by_key(|player| {
            (
                player.position == Position::Goalkeeper,
                player.attributes.goalkeeping,
            )
        })
        .map_or(0, |player| player.id)
}

fn keeper_penalty_skill(team: &TeamRuntime, keeper_id: PlayerId) -> f32 {
    team.players
        .iter()
        .find(|player| player.id == keeper_id)
        .map_or(0.5, |player| {
            f32::from(player.attributes.goalkeeping) / 20.0
        })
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
                let pace = (player.effective_pace() - 0.5).max(0.0);
                let strength = (player.effective(player.attributes.strength) - 0.5).max(0.0);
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

fn defender_marking_score(player: &RuntimePlayer, marking: Marking) -> f32 {
    let tackling = player.effective(player.attributes.tackling);
    let marking_attr = player.effective_marking();
    let work_rate = player.effective(player.attributes.work_rate);
    let decisions = player.effective_decisions();
    let composure = player.effective_composure();
    let pace = player.effective_pace();
    let stamina = player.effective(player.attributes.stamina);
    match marking {
        Marking::Zonal => {
            0.20 * tackling
                + 0.12 * marking_attr
                + 0.28 * work_rate
                + 0.25 * decisions
                + 0.15 * composure
        }
        Marking::Mixed => 0.50 * tackling + 0.28 * marking_attr + 0.22 * work_rate,
        Marking::ManMarking => 0.32 * marking_attr + 0.26 * tackling + 0.24 * pace + 0.18 * stamina,
    }
}

fn select_defender(
    rng: &mut SplitMix64,
    team: &TeamRuntime,
    attacking_progress: u8,
    lane: u8,
) -> usize {
    let defending_progress = 4 - attacking_progress.min(4);
    let marking = team.tactics.marking;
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
            let ability = defender_marking_score(player, marking);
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
                team.players[*first]
                    .effective_goalkeeping()
                    .partial_cmp(&team.players[*second].effective_goalkeeping())
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        })
}

fn keeper_quality(player: &RuntimePlayer) -> f32 {
    let quality = 0.80 * player.effective_goalkeeping() + 0.20 * player.effective_decisions();
    if player.casino_keeper_boost > 0.0 {
        quality * (1.0 + player.casino_keeper_boost)
    } else {
        quality
    }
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
        PassingStyle::Direct => (0.62, 0.12),
    };
    let forward = (forward * mentality.progression_bias()).min(0.90);
    let roll = rng.next_f32();
    if roll < forward {
        let extra = style.is_direct() && rng.chance_f32(0.19);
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
    counter_active: bool,
    high_stakes: bool,
    directive: Option<FederationDirectiveKind>,
) -> PassResult {
    let style = team.tactics.passing;
    let mentality = team.tactics.mentality;
    let passer_index =
        carrier_index(team, carrier).unwrap_or_else(|| select_actor(rng, team, progress, lane));
    let passer_id = team.players[passer_index].id;
    let passer_passing =
        team.players[passer_index].effective(team.players[passer_index].attributes.passing);
    let passer_vision =
        team.players[passer_index].effective(team.players[passer_index].attributes.vision);

    let mut new_progress = plan_pass_progress(rng, progress, style, mentality);
    if counter_active {
        let passer = &team.players[passer_index];
        let vision = passer.effective(passer.attributes.vision);
        let pace = passer.effective_pace();
        let check = 0.5 * vision + 0.5 * pace;
        if rng.chance_f32(0.28 + 0.47 * check) {
            new_progress = (new_progress + 1).min(4);
        }
    }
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
    let target_player = &team.players[target_index];
    let target_control = (target_player.effective_composure()
        + target_player.effective(target_player.attributes.dribbling))
        / 2.0;
    let target_strength = target_player.effective(target_player.attributes.strength);

    let opponent_pressing = opponent.tactics.pressing;
    let opponent_marking = opponent.tactics.marking;
    let opponent_defence = opponent.ratings.defence;
    let own_stamina = team.fatigue_factor();
    let midfield_edge = team.ratings.midfield - opponent.ratings.midfield;
    let possession_edge = team.ratings.retention - opponent.ratings.recovery;

    let mut completion = 0.855
        + (passer_passing - 0.5) * 0.11
        + (passer_vision - 0.5) * 0.04
        + (target_control - 0.5) * 0.03
        - (opponent_defence - 0.5) * 0.13
        - (opponent_pressing.pass_pressure() - 1.0) * 0.35
        + style.completion_bonus()
        + mentality.completion_bias()
        + midfield_edge * 0.06
        + possession_edge * PASS_ATTR_DIFF_SCALE
        + (own_stamina - 0.80) * 0.08;
    if style.is_direct() && target_is_forward {
        completion += 0.020 + 0.025 * target_strength;
        if let Some(kind) = directive {
            completion += kind.direct_target_strength_bonus(target_strength);
        }
    }
    if style.is_direct() {
        let jump = new_progress.saturating_sub(progress);
        if jump >= 2 {
            completion -= 0.065;
        } else if progress == 3 && new_progress == 4 {
            completion -= 0.005;
        }
    }
    if opponent.tactics.is_high_press_aggression() && progress >= 2 {
        completion -= 0.040 + 0.020 * f32::from(progress - 2);
    }
    completion += opponent_marking.pass_completion_bias(style, target_is_forward, target_strength);
    if target_is_forward {
        completion *= team.synergy_multiplier(SynergyKind::TelepathicLink);
    }
    if team.players[passer_index].position.group() == PositionGroup::Midfield || progress <= 2 {
        completion *= team.synergy_multiplier(SynergyKind::MidfieldEngine);
    }
    if lane != 1
        && matches!(
            team.players[passer_index].position,
            Position::LeftBack | Position::RightBack | Position::LeftWing | Position::RightWing
        )
    {
        completion *= team.synergy_multiplier(SynergyKind::OverlappingFlank);
    }
    let completed = rng.chance_f32(completion.clamp(0.40, 0.96));

    let mut tags = Vec::new();
    if counter_active {
        tags.push(StatTag::CounterAttack);
    }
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
        let defender_decisions = opponent.players[defender_index].effective_decisions();
        let defender_foul_risk = opponent.players[defender_index].pressure_foul_factor();
        let marking_stretch = if opponent_marking == Marking::ManMarking {
            1.0 + 0.10 * (1.0 - opponent.fatigue_factor()).max(0.0)
        } else {
            1.0
        };
        let hot_head = hot_head_active(
            &opponent.players[defender_index].traits,
            high_stakes,
            opponent_pressing.is_high(),
            opponent_marking == Marking::ManMarking,
        );
        let directive_foul = directive.map_or(1.0, |kind| kind.foul_multiplier(opponent.tactics));
        let foul_chance = 0.14
            * opponent_pressing.foul_bias()
            * opponent_marking.foul_bias()
            * marking_stretch
            * (1.20 - defender_decisions * 0.40)
            * defender_foul_risk
            * if hot_head { 1.10 } else { 1.0 }
            * directive_foul
            * opponent.casino_foul_multiplier;
        if rng.chance_f32(foul_chance) {
            foul = true;
            tags.push(StatTag::Foul);
            opponent.stats.fouls += 1;
            card = roll_card(rng, opponent, defender_index, hot_head, directive);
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
    broke_marking: bool,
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
    counter_active: bool,
    high_stakes: bool,
    directive: Option<FederationDirectiveKind>,
) -> DribbleResult {
    let dribbler_index =
        carrier_index(team, carrier).unwrap_or_else(|| select_actor(rng, team, progress, lane));
    let dribbler_id = team.players[dribbler_index].id;
    let dribbler = &team.players[dribbler_index];
    let dribbler_dribbling = dribbler.effective(dribbler.attributes.dribbling);
    let dribbler_pace = dribbler.effective_pace();
    let dribbler_composure = dribbler.effective_composure();
    let dribbler_strength = dribbler.effective(dribbler.attributes.strength);

    let defender_index = select_defender(rng, opponent, progress, lane);
    let defender = &opponent.players[defender_index];
    let defender_marking_attr = defender.effective_marking();
    let defender_pace = defender.effective_pace();
    let defender_strength = defender.effective(defender.attributes.strength);
    let defender_decisions = defender.effective_decisions();
    let defender_foul_risk = defender.pressure_foul_factor();
    let opponent_pressing = opponent.tactics.pressing;
    let opponent_marking = opponent.tactics.marking;

    let attack = 0.55 * dribbler_dribbling
        + 0.25 * dribbler_pace
        + 0.10 * dribbler_composure
        + 0.10 * team.fatigue_factor();
    let defence = if opponent_marking == Marking::Mixed {
        0.50 * defender.effective(defender.attributes.tackling)
            + 0.30 * defender.effective_marking()
            + 0.20 * defender.effective(defender.attributes.work_rate)
    } else {
        defender_marking_score(defender, opponent_marking)
    };
    let marking_mismatch = if opponent_marking == Marking::ManMarking {
        ((dribbler_dribbling + dribbler_pace) * 0.5 - (defender_marking_attr + defender_pace) * 0.5)
            .max(0.0)
    } else {
        0.0
    };
    let duel_edge = team.ratings.duel_attack - opponent.ratings.recovery;
    let mut success = 0.52 + (attack - defence) * 0.40 + duel_edge * DUEL_ATTR_DIFF_SCALE
        - (opponent_pressing.pass_pressure() - 1.0) * 0.40
        + (team.fatigue_factor() - 0.80) * 0.10
        + if team.tactics.mentality == Mentality::Overload {
            0.03
        } else {
            0.0
        };
    if opponent_marking == Marking::ManMarking {
        success += marking_mismatch * 0.34;
    }
    if opponent.tactics.is_high_press_aggression() && progress >= 2 {
        success -= 0.070 + 0.015 * f32::from(progress - 2);
    }
    if let Some(kind) = directive {
        success += kind.duel_strength_edge(dribbler_strength, defender_strength);
    }
    if lane != 1
        && matches!(
            team.players[dribbler_index].position,
            Position::LeftBack | Position::RightBack | Position::LeftWing | Position::RightWing
        )
    {
        success *= team.synergy_multiplier(SynergyKind::OverlappingFlank);
    }
    success = success.clamp(0.22, 0.88);
    let completed = rng.chance_f32(success);
    let broke_marking =
        completed && opponent_marking == Marking::ManMarking && marking_mismatch > 0.06;

    let new_progress = if completed && progress < 4 {
        let extra =
            rng.chance_f32(0.12 + 0.22 * dribbler_pace + if counter_active { 0.20 } else { 0.0 });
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
    if completed && counter_active {
        tags.push(StatTag::CounterAttack);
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
        let marking_stretch = if opponent_marking == Marking::ManMarking {
            1.0 + 0.10 * (1.0 - opponent.fatigue_factor()).max(0.0)
        } else {
            1.0
        };
        let hot_head = hot_head_active(
            &opponent.players[defender_index].traits,
            high_stakes,
            opponent_pressing.is_high(),
            opponent_marking == Marking::ManMarking,
        );
        let directive_foul = directive.map_or(1.0, |kind| kind.foul_multiplier(opponent.tactics));
        let foul_chance = 0.16
            * opponent_pressing.foul_bias()
            * opponent_marking.foul_bias()
            * marking_stretch
            * (1.20 - defender_decisions * 0.40)
            * defender_foul_risk
            * if hot_head { 1.10 } else { 1.0 }
            * directive_foul
            * opponent.casino_foul_multiplier;
        if rng.chance_f32(foul_chance) {
            foul = true;
            tags.push(StatTag::Foul);
            opponent.stats.fouls += 1;
            card = roll_card(rng, opponent, defender_index, hot_head, directive);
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
        broke_marking,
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
    hot_head: bool,
    directive: Option<FederationDirectiveKind>,
) -> Option<CardDecision> {
    let already_booked = team.players[player_index].yellow > 0;
    let direct_red = rng.chance_f32(0.010 * team.casino_direct_red_mult);
    let card_risk = if hot_head { 1.08 } else { 1.0 };
    let directive_card = directive.map_or(1.0, |kind| kind.yellow_multiplier(team.tactics));
    let yellow_multiplier = team.casino_yellow_multiplier;
    let yellow_cap = if yellow_multiplier == 1.0 { 0.50 } else { 0.60 };
    let yellow = rng.chance_f32(
        (0.17 * team.tactics.marking.card_bias() * card_risk * directive_card * yellow_multiplier)
            .min(yellow_cap),
    );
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotOutcome {
    Goal,
    Saved,
    OffTarget,
    Woodwork,
}

#[derive(Debug, Clone, Copy)]
struct CasinoShotBias {
    xg_multiplier: f32,
    on_target_bonus: f32,
    set_piece: bool,
    set_piece_xg_mult: f32,
    force_big_chance: bool,
    chaos_overdrive: bool,
    finishing_bonus: f32,
    composure_bonus: f32,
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
    counter_active: bool,
    broken_marking: bool,
    directive: Option<FederationDirectiveKind>,
    casino_bias: Option<CasinoShotBias>,
) -> ShotResult {
    let shooter_index = select_shooter(
        rng,
        team,
        carrier,
        lane,
        progress,
        team.tactics.passing.is_direct(),
        counter_active,
    );
    let shooter = &team.players[shooter_index];
    let shooter_id = shooter.id;
    let finishing = (shooter.effective_finishing()
        + casino_bias.map_or(0.0, |bias| bias.finishing_bonus))
    .clamp(0.0, 1.5);
    let composure = (shooter.effective_composure()
        + casino_bias.map_or(0.0, |bias| bias.composure_bonus))
    .clamp(0.0, 1.5);
    let strength = shooter.effective(shooter.attributes.strength);
    let pace = shooter.effective_pace();

    let keeper_index = best_keeper(opponent).unwrap_or(0);
    let keeper = &opponent.players[keeper_index];
    let keeper_id = keeper.id;
    let keeper_skill = keeper_quality(keeper);

    let base_xg = match progress {
        4 if lane == 1 => 0.2514,
        4 => 0.1710,
        3 if lane == 1 => 0.0708,
        3 => 0.0497,
        2 => 0.0206,
        1 => 0.0064,
        _ => 0.003,
    };
    let quality = 0.665 + 0.34 * finishing + 0.06 * composure;
    let keeper_factor = 1.02 - 0.18 * keeper_skill;
    let opponent_defence = opponent.ratings.defence * (0.55 + 0.45 * opponent.fatigue_factor());
    let defence_factor = 1.02 - 0.11 * opponent_defence;
    let stamina_factor = 0.55 + 0.45 * shooter.effectiveness();
    let block_factor =
        opponent.tactics.pressing.chance_quality() * opponent.tactics.high_press_exposure();
    let exposure = opponent.tactics.mentality.exposure();
    let home_factor = if side == TeamSide::Home { 1.14 } else { 1.0 };
    let day_factor = (own_day / opponent_day).clamp(0.75, 1.35);
    let direct_counter_bonus = if team.tactics.passing.is_direct() && counter_active {
        if shooter.position.group() == PositionGroup::Attack {
            1.04 + 0.16 * (strength - 0.5).max(0.0) + 0.16 * (pace - 0.5).max(0.0)
        } else {
            1.02
        }
    } else {
        1.0
    };
    let marking_xg_bias =
        opponent
            .tactics
            .marking
            .shot_xg_bias(team.tactics.passing, strength, pace);
    let directive_xg_bias = directive.map_or(1.0, |kind| kind.shot_strength_multiplier(strength));
    let broken_marking_bonus = if broken_marking { 1.18 } else { 1.0 };
    let short_buildup_bonus = if team.tactics.passing == PassingStyle::Short && progress >= 4 {
        1.06 + 0.04 * composure
    } else {
        1.0
    };
    let scoring_tempo = team.tactics.scoring_tempo() * opponent.tactics.scoring_tempo();
    let shooter_role = shot_role(shooter.position);
    let wide_synergy = if lane != 1 && shooter_role == Some(ShotRole::WideCreator) {
        team.synergy_multiplier(SynergyKind::OverlappingFlank)
    } else {
        1.0
    };
    let strike_synergy = if shooter_role == Some(ShotRole::Striker) && progress >= 3 {
        team.synergy_multiplier(SynergyKind::StrikePartnership)
    } else {
        1.0
    };
    let brick_wall = if progress >= 3 && lane == 1 {
        opponent.synergy_multiplier(SynergyKind::BrickWall)
    } else {
        1.0
    };
    let lone_striker = shot_role(shooter.position) == Some(ShotRole::Striker)
        && team
            .lineup
            .iter()
            .filter(|index| shot_role(team.players[**index].position) == Some(ShotRole::Striker))
            .count()
            <= 1;
    let attribute_edge = team.ratings.retention - opponent.ratings.recovery;
    let quality_base = (1.0 - XG_ATTR_DIFF_SCALE * attribute_edge)
        .clamp(1.0 - XG_ATTR_DIFF_LIMIT, 1.0 + XG_ATTR_DIFF_LIMIT);
    let quality_balance = (quality_base * (1.0 + XG_OPENNESS_SCALE * attribute_edge.abs()))
        .clamp(1.0 - XG_BALANCE_LIMIT, 1.0 + XG_BALANCE_LIMIT);
    let mut xg = (base_xg
        * quality
        * keeper_factor
        * defence_factor
        * stamina_factor
        * block_factor
        * exposure
        * home_factor
        * day_factor
        * quality_balance
        * if counter_active { 1.07 } else { 1.0 }
        * if lone_striker { 0.96 } else { 1.0 }
        * direct_counter_bonus
        * short_buildup_bonus
        * marking_xg_bias
        * directive_xg_bias
        * broken_marking_bonus
        * scoring_tempo
        * wide_synergy
        * strike_synergy
        / brick_wall)
        .clamp(0.003, 0.80);
    if let Some(bias) = casino_bias {
        if bias.set_piece {
            xg = (xg * bias.set_piece_xg_mult).clamp(0.003, 0.92);
        }
        if bias.force_big_chance {
            xg = xg.max(0.18);
        }
        xg = (xg * bias.xg_multiplier).clamp(0.003, 0.92);
    }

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
    if shot_role(shooter.position) == Some(ShotRole::Defender) && progress >= 3 {
        tags.push(StatTag::SetPiece);
    }
    if direct_focus == Some(side) || counter_active {
        tags.push(StatTag::CounterAttack);
    }
    if casino_bias.is_some_and(|bias| bias.set_piece) {
        tags.push(StatTag::SetPiece);
    }

    team.stats.shots += 1;
    team.stats.xg += xg;

    let woodwork_chance =
        casino_bias.map_or(
            0.035,
            |bias| {
                if bias.chaos_overdrive {
                    0.085
                } else {
                    0.035
                }
            },
        );
    let outcome = if rng.chance_f32(xg) {
        ShotOutcome::Goal
    } else if rng.chance_f32(woodwork_chance) {
        ShotOutcome::Woodwork
    } else {
        let base_on_target =
            (0.20 + 0.18 * finishing + 0.10 * composure - 0.10 * keeper_skill).clamp(0.18, 0.55);
        let on_target = match casino_bias {
            Some(bias) if bias.on_target_bonus > 0.0 => {
                (base_on_target + bias.on_target_bonus).clamp(0.18, 0.85)
            }
            _ => base_on_target,
        };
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
    progress: u8,
    direct: bool,
    counter_active: bool,
) -> usize {
    let striker_count = team
        .lineup
        .iter()
        .filter(|index| shot_role(team.players[**index].position) == Some(ShotRole::Striker))
        .count();
    let role = choose_shot_role(rng, progress, direct, counter_active, striker_count);
    let candidates: Vec<usize> = team
        .lineup
        .iter()
        .copied()
        .filter(|index| shot_role(team.players[*index].position) == Some(role))
        .collect();

    if let Some(shooter) = pick_role_shooter(rng, team, &candidates, carrier, lane) {
        return shooter;
    }

    // A 3-5-2 has no natural wingers and a hand-built team may have no striker.
    // Fall back to the best available finisher rather than losing the chance.
    let fallback: Vec<usize> = team
        .lineup
        .iter()
        .copied()
        .filter(|index| team.players[*index].position != Position::Goalkeeper)
        .collect();
    pick_role_shooter(rng, team, &fallback, carrier, lane).unwrap_or(team.lineup[0])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShotRole {
    Striker,
    WideCreator,
    CentralMid,
    Defender,
}

fn shot_role(position: Position) -> Option<ShotRole> {
    match position {
        Position::Striker => Some(ShotRole::Striker),
        Position::LeftWing | Position::RightWing | Position::AttackingMidfielder => {
            Some(ShotRole::WideCreator)
        }
        Position::CentreMidfielder | Position::DefensiveMidfielder => Some(ShotRole::CentralMid),
        Position::CentreBack | Position::LeftBack | Position::RightBack => Some(ShotRole::Defender),
        Position::Goalkeeper => None,
    }
}

fn choose_shot_role(
    rng: &mut SplitMix64,
    progress: u8,
    direct: bool,
    counter_active: bool,
    striker_count: usize,
) -> ShotRole {
    let base = match progress {
        4 => [0.58, 0.22, 0.14, 0.06],
        3 => [0.54, 0.23, 0.16, 0.07],
        2 => [0.42, 0.24, 0.23, 0.11],
        1 => [0.30, 0.21, 0.33, 0.16],
        _ => [0.22, 0.17, 0.39, 0.22],
    };
    let mut probabilities = base;
    if direct || counter_active {
        let shift = 0.04;
        probabilities[0] += shift;
        probabilities[1] -= shift * 0.5;
        probabilities[2] -= shift * 0.5;
    }
    // A lone striker is easier to mark and sees less of the ball than two
    // centre-forwards sharing the role. Spread his share to the creators.
    if striker_count <= 1 {
        let original = probabilities[0];
        probabilities[0] = original * 0.62;
        let released = original - probabilities[0];
        probabilities[1] += released * 0.55;
        probabilities[2] += released * 0.30;
        probabilities[3] += released * 0.15;
    }
    let roll = rng.next_f32();
    let mut cumulative = 0.0;
    for (index, probability) in probabilities.iter().enumerate() {
        cumulative += probability;
        if roll < cumulative {
            return match index {
                0 => ShotRole::Striker,
                1 => ShotRole::WideCreator,
                2 => ShotRole::CentralMid,
                _ => ShotRole::Defender,
            };
        }
    }
    ShotRole::Striker
}

fn pick_role_shooter(
    rng: &mut SplitMix64,
    team: &TeamRuntime,
    candidates: &[usize],
    carrier: Option<PlayerId>,
    lane: u8,
) -> Option<usize> {
    let weights: Vec<(usize, f32)> = candidates
        .iter()
        .copied()
        .map(|index| {
            let player = &team.players[index];
            let carrier_bonus = if Some(player.id) == carrier { 2.5 } else { 1.0 };
            let finishing = player.effective(player.attributes.finishing);
            let composure = player.effective_composure();
            let pace = player.effective_pace();
            let weight = carrier_bonus
                * lane_fit(position_lane(player.position), lane)
                * (0.35 + player.engine_quality())
                * (0.30 + finishing + 0.70 * composure + 0.45 * pace)
                * player.effectiveness()
                + 0.001;
            (index, weight)
        })
        .collect();
    pick_index(rng, &weights)
}

#[derive(Debug, Clone)]
struct RuntimePlayer {
    id: PlayerId,
    name: String,
    position: Position,
    /// The formation slot currently occupied by this player.
    slot_position: Position,
    secondary_positions: Vec<Position>,
    attributes: crate::attributes::Attributes,
    form: u8,
    morale: u8,
    fitness: u8,
    injury_proneness: u8,
    traits: Vec<PlayerTrait>,
    big_game_active: bool,
    super_sub_active: bool,
    stamina: f32,
    yellow: u8,
    injured: bool,
    sent_off: bool,
    /// Live pressure ledger clamped to -100..=100.
    pressure: i16,
    last_duel_loss_minute: Option<u8>,
    duel_loss_streak: u8,
    last_duel_win_minute: Option<u8>,
    duel_win_streak: u8,
    big_saves: u8,
    /// Casino: fresh-legs xG boost for a player who came on.
    casino_fresh_legs: f32,
    /// Casino: boss goalkeeper quality multiplier.
    casino_keeper_boost: f32,
    /// Minutes completed on the pitch this match.
    minutes_played: u8,
}

impl RuntimePlayer {
    fn from_match_player(player: &MatchPlayer, high_stakes: bool) -> Self {
        let big_game_active = high_stakes && player.traits.contains(&PlayerTrait::BigGamePlayer);
        Self {
            id: player.id,
            name: player.name.clone(),
            position: player.position,
            slot_position: player.position,
            secondary_positions: player.secondary_positions.clone(),
            attributes: player.attributes,
            form: player.form,
            morale: player.morale,
            fitness: player.fitness,
            injury_proneness: player.injury_proneness,
            traits: player.traits.clone(),
            big_game_active,
            super_sub_active: false,
            stamina: f32::from(player.fitness),
            yellow: 0,
            injured: false,
            sent_off: false,
            pressure: 0,
            last_duel_loss_minute: None,
            duel_loss_streak: 0,
            last_duel_win_minute: None,
            duel_win_streak: 0,
            big_saves: 0,
            casino_fresh_legs: 0.0,
            casino_keeper_boost: 0.0,
            minutes_played: 0,
        }
    }

    fn pressure_state(&self) -> PressureState {
        PressureState::from_pressure(self.pressure)
    }

    fn pressure_attribute_factor(&self) -> f32 {
        self.pressure_state().attribute_factor()
    }

    fn pressure_foul_factor(&self) -> f32 {
        self.pressure_state().foul_risk_factor()
    }

    fn familiarity_multiplier(&self) -> f32 {
        crate::familiarity::positional_familiarity_for(
            self.position,
            &self.secondary_positions,
            self.slot_position,
        )
        .multiplier
    }

    fn engine_quality(&self) -> f32 {
        let ability = f32::from(self.attributes.position_ability(self.position)) / 200.0;
        let form = 0.90 + f32::from(self.form) / 100.0 + (f32::from(self.morale) - 10.0) / 200.0;
        let fitness = 0.85 + f32::from(self.fitness) / 100.0 * 0.15;
        (ability * form * fitness * self.familiarity_multiplier()).clamp(0.02, 1.15)
    }

    /// Non-linear stamina curve.
    ///
    /// The first 35% of the tank barely matters. Below 55% the legs go, and the
    /// last 15% fall off a cliff. This is what makes a 65th-minute substitute
    /// feel like a different player rather than a minor upgrade.
    fn fatigue_factor(&self) -> f32 {
        let stamina = self.stamina.clamp(0.0, 100.0);
        let base = if stamina >= 65.0 {
            1.0 - (100.0 - stamina) * 0.0010
        } else if stamina >= 55.0 {
            0.965 - (65.0 - stamina) * 0.0020
        } else {
            0.945 - (55.0 - stamina) * 0.0070
        };
        if self.injured {
            base * 0.85
        } else {
            base
        }
    }

    /// Additional penalty for attributes that desert a tired footballer first:
    /// acceleration, decisions, marking, and composure.
    fn clutch_factor(&self) -> f32 {
        let stamina = self.stamina.clamp(0.0, 100.0);
        if stamina >= 65.0 {
            1.0
        } else if stamina >= 55.0 {
            1.0 - (65.0 - stamina) / 10.0 * 0.12
        } else {
            0.88 - (55.0 - stamina) / 55.0 * 0.48
        }
    }

    /// A generic, fatigue- and familiarity-adjusted attribute on the 0..1 scale.
    fn effective(&self, value: u8) -> f32 {
        f32::from(value) / 20.0 * self.fatigue_factor() * self.familiarity_multiplier()
    }

    fn effective_pace(&self) -> f32 {
        let burst = if self.super_sub_active { 1.05 } else { 1.0 };
        self.effective(self.attributes.pace) * self.clutch_factor() * burst
    }

    fn effective_finishing(&self) -> f32 {
        let big_game = if self.big_game_active { 1.045 } else { 1.0 };
        let fresh = if self.casino_fresh_legs > 0.0 {
            1.0 + self.casino_fresh_legs
        } else {
            1.0
        };
        self.effective(self.attributes.finishing)
            * big_game
            * fresh
            * self.pressure_attribute_factor()
    }

    fn effective_decisions(&self) -> f32 {
        self.effective(self.attributes.decisions)
            * self.clutch_factor()
            * self.pressure_attribute_factor()
    }

    fn effective_marking(&self) -> f32 {
        self.effective(self.attributes.marking) * self.clutch_factor()
    }

    fn effective_goalkeeping(&self) -> f32 {
        self.effective(self.attributes.goalkeeping) * self.pressure_attribute_factor()
    }

    fn effective_composure(&self) -> f32 {
        let big_game = if self.big_game_active { 1.045 } else { 1.0 };
        let super_sub = if self.super_sub_active { 1.05 } else { 1.0 };
        self.effective(self.attributes.composure)
            * self.clutch_factor()
            * big_game
            * super_sub
            * self.pressure_attribute_factor()
    }

    fn effectiveness(&self) -> f32 {
        self.fatigue_factor()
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
    captain_id: Option<PlayerId>,
    vice_captain_id: Option<PlayerId>,
    pair_starts: HashMap<PairKey, u16>,
    synergies: Vec<LineupSynergy>,
    stats: TeamMatchStats,
    substitutions_left: u8,
    substitutions_allowed: u8,
    ratings: Ratings,
    casino_foul_multiplier: f32,
    casino_yellow_multiplier: f32,
    casino_direct_red_mult: f32,
}

impl TeamRuntime {
    fn from_team(team: &MatchTeam, high_stakes: bool) -> Result<Self, MatchError> {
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
            .map(|player| RuntimePlayer::from_match_player(player, high_stakes))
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
            captain_id: team.captain_id,
            vice_captain_id: team.vice_captain_id,
            pair_starts: team.pair_starts.iter().copied().collect(),
            synergies: Vec::new(),
            stats: TeamMatchStats::default(),
            substitutions_left: SUBSTITUTIONS_ALLOWED,
            substitutions_allowed: SUBSTITUTIONS_ALLOWED,
            ratings: Ratings::default(),
            casino_foul_multiplier: 1.0,
            casino_yellow_multiplier: 1.0,
            casino_direct_red_mult: 1.0,
        };
        runtime.reassign_slots();
        runtime.recompute_ratings();
        Ok(runtime)
    }

    /// Active on-pitch leader: club captain first, then vice-captain.
    fn active_leader(&self) -> Option<(PlayerId, u8)> {
        for leader_id in [self.captain_id, self.vice_captain_id]
            .into_iter()
            .flatten()
        {
            if let Some(player) = self
                .lineup
                .iter()
                .map(|index| &self.players[*index])
                .find(|player| player.id == leader_id && !player.sent_off)
            {
                return Some((leader_id, player.attributes.leadership));
            }
        }
        None
    }

    fn reassign_slots(&mut self) {
        let slots = self.tactics.formation.slots();
        for (index, player_index) in self.lineup.iter().copied().enumerate() {
            if let Some(slot) = slots.get(index) {
                self.players[player_index].slot_position = slot.position;
            }
        }
    }

    fn drain_stamina(
        &mut self,
        rng: &mut SplitMix64,
        in_possession: bool,
        directive: Option<FederationDirectiveKind>,
    ) {
        let pressing = self.tactics.pressing.stamina_cost();
        let marking = self.tactics.marking.stamina_cost();
        let mentality = self.tactics.mentality.stamina_bias();
        let directive_drain = directive.map_or(1.0, |kind| kind.stamina_drain_multiplier());
        let lineup = self.lineup.clone();
        for index in lineup {
            let player = &mut self.players[index];
            if player.sent_off {
                continue;
            }
            let work_rate = 0.55 + f32::from(player.attributes.work_rate) / 20.0 * 0.90;
            let stamina_resistance = 1.25 - f32::from(player.attributes.stamina) / 20.0 * 0.50;
            let jitter = rng.next_f32() * 0.05 - 0.025;
            let possession_cost = if in_possession { 0.0 } else { 0.015 };
            let drain = (0.26 * pressing * work_rate * mentality * stamina_resistance
                + possession_cost)
                * marking
                * directive_drain
                + jitter;
            player.stamina = (player.stamina - drain.max(0.0)).max(0.0);
        }
    }

    fn drain_stamina_casino(
        &mut self,
        rng: &mut SplitMix64,
        in_possession: bool,
        directive: Option<FederationDirectiveKind>,
        drain_multiplier: f32,
    ) {
        if drain_multiplier <= 0.0 {
            return;
        }
        let pressing = self.tactics.pressing.stamina_cost();
        let marking = self.tactics.marking.stamina_cost();
        let mentality = self.tactics.mentality.stamina_bias();
        let directive_drain = directive.map_or(1.0, |kind| kind.stamina_drain_multiplier());
        let lineup = self.lineup.clone();
        for index in lineup {
            let player = &mut self.players[index];
            if player.sent_off {
                continue;
            }
            let work_rate = 0.55 + f32::from(player.attributes.work_rate) / 20.0 * 0.90;
            let stamina_resistance = 1.25 - f32::from(player.attributes.stamina) / 20.0 * 0.50;
            let jitter = rng.next_f32() * 0.05 - 0.025;
            let possession_cost = if in_possession { 0.0 } else { 0.015 };
            let drain = (0.26 * pressing * work_rate * mentality * stamina_resistance
                + possession_cost)
                * marking
                * directive_drain
                * drain_multiplier
                + jitter;
            player.stamina = (player.stamina - drain.max(0.0)).max(0.0);
        }
    }

    fn recompute_ratings(&mut self) {
        self.synergies = compute_team_synergies(self);
        self.ratings = Ratings::compute(self);
    }

    fn synergy_multiplier(&self, kind: SynergyKind) -> f32 {
        best_synergy_multiplier(&self.synergies, kind)
    }

    fn fatigue_factor(&self) -> f32 {
        if self.lineup.is_empty() {
            return 0.0;
        }
        self.lineup
            .iter()
            .map(|index| self.players[*index].fatigue_factor())
            .sum::<f32>()
            / self.lineup.len() as f32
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

fn apply_casino_prematch(home: &mut TeamRuntime, away: &mut TeamRuntime, runtime: &CasinoRuntime) {
    let modifiers = runtime.modifiers.clone();
    let user_side = modifiers.user_side;
    let keeper_boost = modifiers.boss_keeper_boost;
    let chaos_overdrive = modifiers
        .run_modifiers
        .contains(&RunModifier::ChaosOverdrive);

    let user_has_saboteur = {
        let user_team = match user_side {
            TeamSide::Home => &*home,
            TeamSide::Away => &*away,
        };
        user_team.lineup.iter().any(|index| {
            let player = &user_team.players[*index];
            modifiers
                .players
                .get(&player.id)
                .is_some_and(|spec| spec.class == Some(PlayerClass::Saboteur))
        })
    };

    let apply_user = |team: &mut TeamRuntime| {
        team.substitutions_allowed = SUBSTITUTIONS_ALLOWED;
        team.substitutions_left = SUBSTITUTIONS_ALLOWED;
        if chaos_overdrive {
            team.casino_foul_multiplier *= 1.25;
            team.casino_yellow_multiplier *= 1.30;
            team.casino_direct_red_mult *= 1.5;
        }
        let active_ids: Vec<PlayerId> = team
            .lineup
            .iter()
            .map(|index| team.players[*index].id)
            .collect();
        for player in &mut team.players {
            let Some(spec) = modifiers.players.get(&player.id) else {
                continue;
            };
            if let Some(trinket) = spec.trinket {
                let effects = trinket_effects(trinket);
                for (index, delta) in effects.attr_bonuses.iter().enumerate() {
                    if *delta != 0 {
                        bump_attribute(&mut player.attributes, index, i32::from(*delta));
                    }
                }
            }
            if spec.veteran_stars > 0 {
                // Veteran stars are baked into run attributes already; this is
                // a harmless safety net for legacy payloads.
            }
        }
        let mut foul_mult = 1.0f32;
        let mut yellow_mult = 1.0f32;
        let mut has_butcher = false;
        let mut has_hot_head = false;
        let mut has_reckless = false;
        for id in &active_ids {
            if let Some(spec) = modifiers.players.get(id) {
                if spec.class == Some(PlayerClass::Butcher) {
                    has_butcher = true;
                }
                if spec.quirks.contains(&QuirkId::HotHead) {
                    has_hot_head = true;
                }
            }
            if runtime
                .player(*id)
                .is_some_and(|player| player.affliction() == Some(AfflictionKind::Reckless))
            {
                has_reckless = true;
            }
        }
        if has_butcher {
            foul_mult *= 1.08;
        }
        if has_hot_head {
            foul_mult *= 1.10;
            yellow_mult *= 1.15;
        }
        if has_reckless {
            foul_mult *= 1.30;
            yellow_mult *= 1.20;
        }
        team.casino_foul_multiplier *= foul_mult;
        team.casino_yellow_multiplier *= yellow_mult;
    };

    let apply_opponent = |team: &mut TeamRuntime| {
        if chaos_overdrive {
            team.casino_foul_multiplier *= 1.25;
            team.casino_yellow_multiplier *= 1.30;
            team.casino_direct_red_mult *= 1.5;
        }
        if user_has_saboteur {
            team.casino_foul_multiplier *= 1.25;
            team.casino_yellow_multiplier *= 1.25;
            if let Some(star_index) = team
                .players
                .iter()
                .enumerate()
                .filter(|(_, player)| player.position != Position::Goalkeeper)
                .max_by(|(_, first), (_, second)| {
                    first
                        .engine_quality()
                        .partial_cmp(&second.engine_quality())
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .map(|(index, _)| index)
            {
                let star = &mut team.players[star_index];
                bump_attribute(&mut star.attributes, 7, -2);
                bump_attribute(&mut star.attributes, 9, -2);
            }
        }
        if keeper_boost > 0.0 {
            for player in &mut team.players {
                player.casino_keeper_boost = keeper_boost;
            }
        }
    };
    match user_side {
        TeamSide::Home => {
            apply_user(home);
            apply_opponent(away);
        }
        TeamSide::Away => {
            apply_user(away);
            apply_opponent(home);
        }
    }
}

fn compute_team_synergies(team: &TeamRuntime) -> Vec<LineupSynergy> {
    let attributes: HashMap<PlayerId, Attributes> = team
        .players
        .iter()
        .map(|player| (player.id, player.attributes))
        .collect();
    let slots = team.tactics.formation.slots();
    let mut starters = vec![0 as PlayerId; slots.len()];
    let mut remaining: Vec<&RuntimePlayer> = team
        .lineup
        .iter()
        .map(|index| &team.players[*index])
        .collect();
    for (slot_index, slot) in slots.iter().enumerate() {
        if let Some(position) = remaining
            .iter()
            .position(|player| player.slot_position == slot.position)
        {
            let player = remaining.remove(position);
            starters[slot_index] = player.id;
        }
    }
    evaluate_lineup_synergies(
        team.tactics.formation,
        &starters,
        |player_id| attributes.get(&player_id).copied(),
        &team.pair_starts,
    )
}

#[derive(Debug, Clone, Copy, Default)]
struct Ratings {
    attack: f32,
    midfield: f32,
    defence: f32,
    pace: f32,
    /// Possession-retention attribute composite (Passing, Vision, Decisions,
    /// Composure) averaged over outfield starters.
    retention: f32,
    /// Ball-recovery composite (Marking, Tackling, Work Rate) averaged over
    /// outfield starters.
    recovery: f32,
    /// 1v1 attacking composite (Dribbling, Pace, Composure).
    duel_attack: f32,
}

impl Ratings {
    fn compute(team: &TeamRuntime) -> Self {
        let mut all = Vec::with_capacity(team.lineup.len());
        let mut defence = Vec::new();
        let mut midfield = Vec::new();
        let mut attack = Vec::new();
        let mut retention = Vec::new();
        let mut recovery = Vec::new();
        let mut duel_attack = Vec::new();

        for index in &team.lineup {
            let player = &team.players[*index];
            let quality = player.engine_quality();
            all.push(quality);
            if player.position != Position::Goalkeeper {
                let attr = |value: u8| f32::from(value) / 20.0;
                let passing = attr(player.attributes.passing);
                let vision = attr(player.attributes.vision);
                let decisions = attr(player.attributes.decisions);
                let composure = attr(player.attributes.composure);
                let dribbling = attr(player.attributes.dribbling);
                let pace = attr(player.attributes.pace);
                let marking = attr(player.attributes.marking);
                let tackling = attr(player.attributes.tackling);
                let work_rate = attr(player.attributes.work_rate);
                retention
                    .push(0.40 * passing + 0.20 * vision + 0.25 * decisions + 0.15 * composure);
                recovery.push(0.40 * marking + 0.35 * tackling + 0.25 * work_rate);
                duel_attack.push(0.50 * dribbling + 0.30 * pace + 0.20 * composure);
            }
            match player.slot_position.group() {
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
        let marking_factor = marking_quality_factor(team);
        let defence_quality = (0.55 * average_defence + 0.20 * average_midfield + 0.25 * overall)
            .min(1.20)
            * formation.defence_factor()
            * marking_factor;

        let attackers: Vec<&RuntimePlayer> = team
            .lineup
            .iter()
            .map(|index| &team.players[*index])
            .filter(|player| player.slot_position.group() == PositionGroup::Attack)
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
            retention: average(&retention),
            recovery: average(&recovery),
            duel_attack: average(&duel_attack),
        }
    }
}

/// How well the defensive unit's visible attributes suit the selected marking
/// scheme, expressed relative to the balanced Mixed benchmark. A uniform squad
/// always scores 1.0, so equal-rated calibration stays untouched while squads
/// with skewed mental or physical profiles feel the difference.
fn marking_quality_factor(team: &TeamRuntime) -> f32 {
    let mut values = Vec::new();
    for index in &team.lineup {
        let player = &team.players[*index];
        if matches!(
            player.slot_position.group(),
            PositionGroup::Defence | PositionGroup::Midfield
        ) {
            let familiarity = player.familiarity_multiplier();
            let attr = |value: u8| f32::from(value) / 20.0 * familiarity;
            let decisions = attr(player.attributes.decisions);
            let composure = attr(player.attributes.composure);
            let work_rate = attr(player.attributes.work_rate);
            let marking = attr(player.attributes.marking);
            let tackling = attr(player.attributes.tackling);
            let pace = attr(player.attributes.pace);
            let stamina = attr(player.attributes.stamina);
            let mixed = 0.18 * decisions
                + 0.10 * composure
                + 0.10 * work_rate
                + 0.26 * marking
                + 0.21 * tackling
                + 0.15 * pace;
            let style = match team.tactics.marking {
                Marking::Zonal => 0.40 * decisions + 0.25 * composure + 0.35 * work_rate,
                Marking::Mixed => mixed,
                Marking::ManMarking => {
                    0.32 * marking + 0.26 * tackling + 0.24 * pace + 0.18 * stamina
                }
            };
            values.push((style, mixed));
        }
    }
    if values.is_empty() {
        return 1.0;
    }
    let style_average = values.iter().map(|(style, _)| *style).sum::<f32>() / values.len() as f32;
    let mixed_average = values.iter().map(|(_, mixed)| *mixed).sum::<f32>() / values.len() as f32;
    if mixed_average <= 0.01 {
        return 1.0;
    }
    let ratio = (style_average / mixed_average).clamp(0.55, 1.75);
    (1.0 + 0.22 * (ratio - 1.0)).clamp(0.82, 1.20)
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

fn relative_progress_for(side: TeamSide, length: u8) -> u8 {
    match side {
        TeamSide::Home => length,
        TeamSide::Away => 4u8.saturating_sub(length),
    }
}

fn flank_defender_index(team: &TeamRuntime, flank: u8) -> Option<usize> {
    let slots = team.tactics.formation.slots();
    let mut best: Option<(u8, usize)> = None;
    for (slot_index, slot) in slots.iter().enumerate() {
        if slot.lane != flank {
            continue;
        }
        let Some(&player_index) = team.lineup.get(slot_index) else {
            continue;
        };
        let player = &team.players[player_index];
        if player.sent_off || player.position == Position::Goalkeeper {
            continue;
        }
        let priority = match slot.line {
            FormationLine::Defence => 0,
            FormationLine::Midfield
                if matches!(
                    slot.position,
                    Position::LeftBack
                        | Position::RightBack
                        | Position::LeftWing
                        | Position::RightWing
                ) =>
            {
                1
            }
            FormationLine::Midfield => 2,
            FormationLine::Goalkeeper | FormationLine::Attack => 3,
        };
        if best.is_none_or(|(current, _)| priority < current) {
            best = Some((priority, player_index));
        }
    }
    best.map(|(_, index)| index)
}

fn foul_offender(event: &MatchEvent) -> Option<PlayerId> {
    if !event.tags().contains(&StatTag::Foul) {
        return None;
    }
    match event {
        MatchEvent::Pass { interceptor, .. } => *interceptor,
        MatchEvent::Dribble { tackler, .. } => *tackler,
        _ => None,
    }
}

fn pitch_problem_priority(kind: PitchProblemKind) -> u8 {
    match kind {
        PitchProblemKind::ExposedFlank => 0,
        PitchProblemKind::PressBeingBypassed => 1,
        PitchProblemKind::MidfieldOverrun => 2,
        PitchProblemKind::FatigueCliff => 3,
        PitchProblemKind::RedCardRisk => 4,
    }
}

fn pitch_severity_rank(severity: PitchProblemSeverity) -> u8 {
    match severity {
        PitchProblemSeverity::Critical => 0,
        PitchProblemSeverity::Warning => 1,
    }
}

fn analyze_pitch_problems(core: &MatchCore, side: TeamSide) -> Vec<PitchProblem> {
    if core.finished {
        return Vec::new();
    }
    let now = core.minute;
    let team = core.team(side);
    let opponent_side = side.other();
    let mut problems: Vec<PitchProblem> = Vec::new();

    // 1. Exposed flank: repeated opponent dribbles/chances down a flank whose
    // defender is tired or out of position.
    for flank in [0u8, 2u8] {
        let Some(defender_index) = flank_defender_index(team, flank) else {
            continue;
        };
        let defender = &team.players[defender_index];
        let fatigued = defender.stamina < 65.0;
        let out_of_position = defender.familiarity_multiplier() < 0.90;
        if !fatigued && !out_of_position {
            continue;
        }
        let count = core
            .events
            .iter()
            .filter(|event| {
                if now.saturating_sub(event.minute()) > 25 {
                    return false;
                }
                if event.side() != Some(opponent_side) {
                    return false;
                }
                if core.team_lane(side, event.zone().lane) != flank {
                    return false;
                }
                matches!(
                    event,
                    MatchEvent::Dribble {
                        completed: true,
                        ..
                    } | MatchEvent::ShotOnTarget { .. }
                        | MatchEvent::ShotOffTarget { .. }
                        | MatchEvent::Woodwork { .. }
                )
            })
            .count();
        if count < 3 {
            continue;
        }
        let flank_label = if flank == 0 { "left" } else { "right" };
        let position_code = defender.slot_position.code();
        let severity = if count >= 5 || defender.stamina < 55.0 {
            PitchProblemSeverity::Critical
        } else {
            PitchProblemSeverity::Warning
        };
        let condition = match (fatigued, out_of_position) {
            (true, true) => format!(
                "on {:.0}% stamina and out of position",
                defender.stamina.clamp(0.0, 100.0)
            ),
            (true, false) => format!("on {:.0}% stamina", defender.stamina.clamp(0.0, 100.0)),
            (false, true) => "out of position".to_string(),
            (false, false) => "under pressure".to_string(),
        };
        let lever = if fatigued {
            format!("Sub tired {position_code} or switch to Zonal")
        } else {
            format!("Replace out-of-position {position_code} or switch to Zonal")
        };
        problems.push(PitchProblem {
            kind: PitchProblemKind::ExposedFlank,
            severity,
            headline: format!("Exposed {flank_label} flank"),
            detail: format!(
                "Opponent has generated {count} dribbles or chances down the {flank_label} in the last 25'; {position_code} is {condition}."
            ),
            involved_player_ids: vec![defender.id],
            suggested_lever: lever,
        });
    }

    // 2. Press being bypassed: active High pressing keeps getting skipped by
    // fast counters or direct balls over the line.
    if team.tactics.pressing == Pressing::High {
        let mut transition_minutes: Vec<u8> = Vec::new();
        let mut actors: Vec<PlayerId> = Vec::new();
        let mut conceded_counter = false;
        for event in &core.events {
            if now.saturating_sub(event.minute()) > 25 {
                continue;
            }
            if event.side() != Some(opponent_side) {
                continue;
            }
            let tags = event.tags();
            let tags_counter = tags.contains(&StatTag::CounterAttack);
            let transition = match event {
                MatchEvent::Pass { completed, .. } => {
                    *completed && (tags_counter || tags.contains(&StatTag::ThroughBall))
                }
                MatchEvent::Dribble { completed, .. } => {
                    *completed && (tags_counter || tags.contains(&StatTag::SoloRun))
                }
                MatchEvent::ShotOnTarget { .. }
                | MatchEvent::ShotOffTarget { .. }
                | MatchEvent::Woodwork { .. }
                | MatchEvent::Goal { .. }
                | MatchEvent::Save { .. } => tags_counter,
                _ => false,
            };
            if !transition {
                continue;
            }
            if matches!(event, MatchEvent::Goal { .. }) && tags_counter {
                conceded_counter = true;
            }
            if !transition_minutes.contains(&event.minute()) {
                transition_minutes.push(event.minute());
                if actors.len() < 3 {
                    if let Some(actor) = event.actor() {
                        if !actors.contains(&actor) {
                            actors.push(actor);
                        }
                    }
                }
            }
        }
        let count = transition_minutes.len();
        if count >= 3 {
            let severity = if count >= 5 || conceded_counter {
                PitchProblemSeverity::Critical
            } else {
                PitchProblemSeverity::Warning
            };
            problems.push(PitchProblem {
                kind: PitchProblemKind::PressBeingBypassed,
                severity,
                headline: "Press being bypassed".to_string(),
                detail: format!(
                    "Opponent has broken the high press {count} times in the last 25' with fast counters or direct balls."
                ),
                involved_player_ids: actors,
                suggested_lever: "Drop pressing to Normal or switch to Zonal".to_string(),
            });
        }
    }

    // 3. Midfield overrun: central possession and turnover share are sharply
    // tilted toward the opponent over the last 20 minutes.
    let mut team_completed = 0u32;
    let mut opp_completed = 0u32;
    let mut team_actions = 0u32;
    let mut opp_actions = 0u32;
    let mut team_turnovers = 0u32;
    let mut opp_turnovers = 0u32;
    let mut team_turnover_by_player: HashMap<PlayerId, u32> = HashMap::new();
    for event in &core.events {
        if now.saturating_sub(event.minute()) > 20 {
            continue;
        }
        let Some(event_side) = event.side() else {
            continue;
        };
        let ctx = event.ctx();
        if ctx.zone.lane != 1 {
            continue;
        }
        let progress = relative_progress_for(event_side, ctx.zone.length);
        if !(1..=3).contains(&progress) {
            continue;
        }
        match event {
            MatchEvent::Pass {
                from, completed, ..
            } => {
                if event_side == side {
                    team_actions += 1;
                    if *completed {
                        team_completed += 1;
                    } else {
                        team_turnovers += 1;
                        *team_turnover_by_player.entry(*from).or_insert(0) += 1;
                    }
                } else {
                    opp_actions += 1;
                    if *completed {
                        opp_completed += 1;
                    } else {
                        opp_turnovers += 1;
                    }
                }
            }
            MatchEvent::Dribble {
                player, completed, ..
            } => {
                if event_side == side {
                    team_actions += 1;
                    if *completed {
                        team_completed += 1;
                    } else {
                        team_turnovers += 1;
                        *team_turnover_by_player.entry(*player).or_insert(0) += 1;
                    }
                } else {
                    opp_actions += 1;
                    if *completed {
                        opp_completed += 1;
                    } else {
                        opp_turnovers += 1;
                    }
                }
            }
            _ => {}
        }
    }
    let total_actions = team_actions + opp_actions;
    let total_completed = team_completed + opp_completed;
    if total_actions >= 12 && total_completed >= 6 {
        let team_share = f64::from(team_completed) / f64::from(total_completed);
        let team_turnover_rate = if team_actions == 0 {
            0.0
        } else {
            f64::from(team_turnovers) / f64::from(team_actions)
        };
        let opp_turnover_rate = if opp_actions == 0 {
            0.0
        } else {
            f64::from(opp_turnovers) / f64::from(opp_actions)
        };
        let losing_share = team_share <= 0.40 && opp_completed >= team_completed + 2;
        let losing_turnovers = (team_actions >= 4
            && team_turnover_rate >= 0.25
            && team_turnover_rate >= opp_turnover_rate + 0.05)
            || team_share <= 0.30;
        if losing_share && losing_turnovers {
            let severity =
                if team_share <= 0.28 || (team_turnover_rate >= 0.38 && team_share <= 0.35) {
                    PitchProblemSeverity::Critical
                } else {
                    PitchProblemSeverity::Warning
                };
            let mut turnover_players: Vec<(PlayerId, u32)> =
                team_turnover_by_player.into_iter().collect();
            turnover_players.sort_by(|first, second| {
                second.1.cmp(&first.1).then_with(|| first.0.cmp(&second.0))
            });
            let mut involved: Vec<PlayerId> = turnover_players
                .into_iter()
                .take(2)
                .map(|(player_id, _)| player_id)
                .collect();
            if involved.is_empty() {
                let slots = team.tactics.formation.slots();
                for (slot_index, slot) in slots.iter().enumerate() {
                    if slot.line == FormationLine::Midfield && slot.lane == 1 {
                        if let Some(&player_index) = team.lineup.get(slot_index) {
                            involved.push(team.players[player_index].id);
                        }
                    }
                }
            }
            problems.push(PitchProblem {
                kind: PitchProblemKind::MidfieldOverrun,
                severity,
                headline: "Midfield overrun".to_string(),
                detail: format!(
                    "Opponent controls central midfield: {:.0}% possession share ({team_completed}/{total_completed}) and {team_turnovers} turnovers in the last 20'.",
                    team_share * 100.0
                ),
                involved_player_ids: involved,
                suggested_lever: "Switch to Short passing or drop Mentality".to_string(),
            });
        }
    }

    // 4. Fatigue cliff: two or more outfielders under 55% while subs remain.
    if team.substitutions_left > 0 {
        let mut tired: Vec<&RuntimePlayer> = team
            .lineup
            .iter()
            .map(|index| &team.players[*index])
            .filter(|player| {
                !player.sent_off && player.position != Position::Goalkeeper && player.stamina < 55.0
            })
            .collect();
        if tired.len() >= 2 {
            tired.sort_by(|first, second| {
                first
                    .stamina
                    .partial_cmp(&second.stamina)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| first.id.cmp(&second.id))
            });
            let count = tired.len();
            let lowest = tired[0];
            let severity = if count >= 3 || lowest.stamina < 45.0 {
                PitchProblemSeverity::Critical
            } else {
                PitchProblemSeverity::Warning
            };
            let names: Vec<String> = tired
                .iter()
                .take(2)
                .map(|player| format!("{} ({:.0}%)", player.name, player.stamina))
                .collect();
            problems.push(PitchProblem {
                kind: PitchProblemKind::FatigueCliff,
                severity,
                headline: "Fatigue cliff".to_string(),
                detail: format!(
                    "{count} outfielders are below 55% stamina: {}.",
                    names.join(", ")
                ),
                involved_player_ids: tired.iter().map(|player| player.id).collect(),
                suggested_lever: format!(
                    "Sub tired {} or drop pressing",
                    lowest.slot_position.code()
                ),
            });
        }
    }

    // 5. Red-card risk: a booked starter either fouled again or is chasing
    // under Man-Marking + High press.
    let pressure_risk =
        team.tactics.marking == Marking::ManMarking && team.tactics.pressing == Pressing::High;
    let on_pitch: HashSet<PlayerId> = team
        .lineup
        .iter()
        .map(|index| team.players[*index].id)
        .collect();
    let mut booked_at: HashMap<PlayerId, usize> = HashMap::new();
    let mut additional_fouls: HashMap<PlayerId, u32> = HashMap::new();
    for (index, event) in core.events.iter().enumerate() {
        if let MatchEvent::YellowCard { player, ctx, .. } = event {
            if ctx.side == Some(side) {
                booked_at.entry(*player).or_insert(index);
            }
        }
        if let Some(offender) = foul_offender(event) {
            if on_pitch.contains(&offender) {
                if let Some(booked_index) = booked_at.get(&offender) {
                    if index > *booked_index {
                        *additional_fouls.entry(offender).or_insert(0) += 1;
                    }
                }
            }
        }
    }
    let mut risky: Vec<(&RuntimePlayer, bool)> = Vec::new();
    for index in &team.lineup {
        let player = &team.players[*index];
        if player.sent_off || player.yellow == 0 {
            continue;
        }
        let fouled_again = additional_fouls.get(&player.id).copied().unwrap_or(0) > 0;
        if fouled_again || pressure_risk {
            risky.push((player, fouled_again));
        }
    }
    if !risky.is_empty() {
        risky.sort_by_key(|(player, fouled_again)| (if *fouled_again { 0 } else { 1 }, player.id));
        let any_fouled_again = risky.iter().any(|(_, fouled_again)| *fouled_again);
        let any_hot_or_rattled = risky.iter().any(|(player, _)| {
            player.traits.contains(&PlayerTrait::HotHead)
                || player.pressure_state() == PressureState::Rattled
        });
        let severity = if any_fouled_again || any_hot_or_rattled {
            PitchProblemSeverity::Critical
        } else {
            PitchProblemSeverity::Warning
        };
        let detail = if any_fouled_again {
            let names: Vec<String> = risky
                .iter()
                .filter(|(_, fouled_again)| *fouled_again)
                .take(2)
                .map(|(player, _)| {
                    if player.traits.contains(&PlayerTrait::HotHead)
                        || player.pressure_state() == PressureState::Rattled
                    {
                        format!("{} (on a booking, rattled)", player.name)
                    } else {
                        format!("{} (on a booking)", player.name)
                    }
                })
                .collect();
            let prefix = if names.len() == 1 {
                format!("{} has already fouled again", names[0])
            } else {
                format!("{} have already fouled again", names.join(" and "))
            };
            if pressure_risk {
                format!("{prefix} under Man-Marking + High press.")
            } else {
                format!("{prefix}.")
            }
        } else {
            format!(
                "{} booked {} chasing under Man-Marking + High press.",
                risky.len(),
                if risky.len() == 1 {
                    "player is"
                } else {
                    "players are"
                }
            )
        };
        let lever = if pressure_risk && !any_fouled_again {
            "Switch marking to Zonal or reduce pressing".to_string()
        } else if let Some((player, _)) = risky.first() {
            format!(
                "Sub booked {} or switch marking to Zonal",
                player.slot_position.code()
            )
        } else {
            "Sub booked player or ease pressing".to_string()
        };
        problems.push(PitchProblem {
            kind: PitchProblemKind::RedCardRisk,
            severity,
            headline: "Red-card risk".to_string(),
            detail,
            involved_player_ids: risky.iter().map(|(player, _)| player.id).collect(),
            suggested_lever: lever,
        });
    }

    problems.sort_by_key(|problem| {
        (
            pitch_severity_rank(problem.severity),
            pitch_problem_priority(problem.kind),
        )
    });
    problems.truncate(2);
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::match_engine::{Formation, Marking, Mentality, PassingStyle, Pressing};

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
                    marking: Marking::Mixed,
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
    fn substitutions_are_allowed_in_both_halves() {
        let tactics = Tactics::default();
        let home = team(12, tactics, 1);
        let bench = home.bench();
        let first_on = bench[0];
        let first_off = home.starters[5];
        let second_on = bench[1];
        let second_off = home.starters[6];
        let mut session =
            MatchSession::new(MatchConfig::new(11, home, team(12, tactics, 2))).expect("session");

        session.advance_to(20).expect("twenty minutes");
        session
            .substitute(TeamSide::Home, first_off, first_on)
            .expect("first-half substitution");
        let first_half = session.player_states(TeamSide::Home);
        assert!(
            first_half
                .iter()
                .any(|player| player.player_id == first_on && player.on_pitch),
            "the substitute must be on the pitch in the first half"
        );
        assert!(session.report().events.iter().any(|event| matches!(
            event,
            MatchEvent::Substitution { player_off, player_on, .. }
                if *player_off == first_off && *player_on == first_on && event.minute() == 20
        )));

        session.advance_to(60).expect("sixty minutes");
        session
            .substitute(TeamSide::Home, second_off, second_on)
            .expect("second-half substitution");
        let second_half = session.player_states(TeamSide::Home);
        assert!(
            second_half
                .iter()
                .any(|player| player.player_id == second_on && player.on_pitch),
            "the substitute must be on the pitch in the second half"
        );
        assert!(session.report().events.iter().any(|event| matches!(
            event,
            MatchEvent::Substitution { player_off, player_on, .. }
                if *player_off == second_off && *player_on == second_on && event.minute() == 60
        )));
        assert_eq!(session.substitutions_left(TeamSide::Home), 3);
    }

    #[test]
    fn player_states_track_pitch_and_stamina_without_touching_the_rng() {
        let tactics = Tactics::default();
        let home = team(12, tactics, 1);
        let bench = home.bench();
        let player_on = bench[0];
        let player_off = home.starters[6];
        let config = MatchConfig::new(77, home, team(12, tactics, 2));
        let mut session = MatchSession::new(config.clone()).expect("session");

        let before = session.player_states(TeamSide::Home);
        assert_eq!(before.len(), 16);
        assert_eq!(before.iter().filter(|player| player.on_pitch).count(), 11);
        assert_eq!(before.iter().filter(|player| player.on_bench).count(), 5);
        assert!(before
            .iter()
            .filter(|player| player.on_pitch)
            .all(|player| player.stamina <= 100.0));

        session.advance_to(30).expect("thirty minutes");
        let after = session.player_states(TeamSide::Home);
        assert!(after
            .iter()
            .filter(|player| player.on_pitch)
            .any(|player| player.stamina < 100.0));
        assert!(session.ball_zone().is_valid());
        assert!(session.substitutions_left(TeamSide::Home) == 5);

        // Polling state must not consume the session RNG. A clone that never
        // polls and the polled session finish with identical reports.
        let mut untouched = MatchSession::new(config).expect("session");
        untouched.advance_to(30).expect("thirty minutes");
        assert_eq!(untouched.report().events, session.report().events);

        session.pause();
        session
            .substitute(TeamSide::Home, player_off, player_on)
            .expect("substitution");
        let swapped = session.player_states(TeamSide::Home);
        assert!(swapped
            .iter()
            .any(|player| player.player_id == player_off && !player.on_pitch && !player.on_bench));
        assert!(swapped
            .iter()
            .any(|player| player.player_id == player_on && player.on_pitch));
        assert_eq!(swapped.iter().filter(|player| player.on_bench).count(), 4);
    }

    #[test]
    fn five_substitutions_are_allowed_but_not_six() {
        let tactics = Tactics::default();
        let home = team(12, tactics, 1);
        let bench = home.bench();
        let mut session =
            MatchSession::new(MatchConfig::new(9, home.clone(), team(12, tactics, 2)))
                .expect("session");
        session.advance_to(1).expect("minute one");

        for index in 0..5 {
            let player_off = home.starters[index + 5];
            let player_on = bench[index];
            session
                .substitute(TeamSide::Home, player_off, player_on)
                .expect("five substitutions are allowed");
        }
        assert_eq!(session.substitutions_left(TeamSide::Home), 0);
        assert!(session
            .substitute(TeamSide::Home, home.starters[1], bench[0])
            .is_err());
    }

    fn test_attributes(value: u8) -> crate::attributes::Attributes {
        crate::attributes::Attributes {
            finishing: value,
            passing: value,
            dribbling: value,
            tackling: value,
            marking: value,
            crossing: value,
            goalkeeping: value,
            decisions: value,
            composure: value,
            vision: value,
            work_rate: value,
            leadership: value,
            pace: value,
            stamina: value,
            strength: value,
        }
    }

    fn runtime_player(stamina: f32) -> RuntimePlayer {
        RuntimePlayer {
            id: 1,
            name: "Test Player".to_string(),
            position: Position::Striker,
            slot_position: Position::Striker,
            secondary_positions: Vec::new(),
            attributes: test_attributes(14),
            form: 10,
            morale: 10,
            fitness: 100,
            injury_proneness: 10,
            traits: Vec::new(),
            big_game_active: false,
            super_sub_active: false,
            stamina,
            yellow: 0,
            injured: false,
            sent_off: false,
            pressure: 0,
            last_duel_loss_minute: None,
            duel_loss_streak: 0,
            last_duel_win_minute: None,
            duel_win_streak: 0,
            big_saves: 0,
            casino_fresh_legs: 0.0,
            casino_keeper_boost: 0.0,
            minutes_played: 0,
        }
    }

    #[test]
    fn out_of_position_players_receive_familiarity_penalties() {
        let natural = runtime_player(100.0);
        let mut unfamiliar = natural.clone();
        unfamiliar.slot_position = Position::CentreBack;
        let mut goalkeeper = natural.clone();
        goalkeeper.slot_position = Position::Goalkeeper;

        let natural_effective = natural.effective(natural.attributes.decisions);
        let unfamiliar_effective = unfamiliar.effective(unfamiliar.attributes.decisions);
        let goalkeeper_effective = goalkeeper.effective(goalkeeper.attributes.decisions);
        assert!((unfamiliar_effective / natural_effective - 0.65).abs() < 0.001);
        assert!((goalkeeper_effective / natural_effective - 0.40).abs() < 0.001);
        assert!(unfamiliar.effective_marking() < natural.effective_marking());
        assert!(
            (goalkeeper.engine_quality() / natural.engine_quality() - 0.40).abs() < 0.001,
            "outfield player in goal must take the 0.40 quality penalty"
        );
        assert!(unfamiliar.engine_quality() < natural.engine_quality());
    }

    #[test]
    fn fatigue_is_mild_to_sixty_five_then_steep_below_fifty_five() {
        let fresh = runtime_player(100.0);
        let at_65 = runtime_player(65.0);
        let at_55 = runtime_player(55.0);
        let at_45 = runtime_player(45.0);
        let at_25 = runtime_player(25.0);
        let empty = runtime_player(0.0);

        assert!((fresh.fatigue_factor() - 1.0).abs() < 0.001);
        assert!(fresh.fatigue_factor() - at_65.fatigue_factor() < 0.05);

        let shallow = at_65.fatigue_factor() - at_55.fatigue_factor();
        let steep = at_55.fatigue_factor() - at_45.fatigue_factor();
        assert!(
            steep > shallow * 2.5,
            "fatigue should steepen below 55%, shallow {shallow:.3}, steep {steep:.3}"
        );
        assert!(at_45.fatigue_factor() < at_55.fatigue_factor() - 0.05);
        assert!(at_25.fatigue_factor() < 0.80);
        assert!(empty.fatigue_factor() < 0.60);

        let tired = runtime_player(40.0);
        let passing = tired.effective(tired.attributes.passing);
        assert!(tired.effective_pace() < passing - 0.05);
        assert!(tired.effective_decisions() < passing - 0.05);
        assert!(tired.effective_marking() < passing - 0.05);
        assert!(tired.effective_composure() < passing - 0.05);
    }

    #[test]
    fn fresh_substitutes_deliver_a_visible_late_match_burst() {
        let high_press = Tactics {
            pressing: Pressing::High,
            ..Tactics::default()
        };
        let mut session = MatchSession::new(MatchConfig::new(
            4242,
            team(14, high_press, 1),
            team(14, Tactics::default(), 2),
        ))
        .expect("session");
        session.advance_to(65).expect("first hour");

        let mut tired: Vec<(usize, f32)> = session
            .core
            .home
            .lineup
            .iter()
            .copied()
            .filter(|index| session.core.home.players[*index].position != Position::Goalkeeper)
            .map(|index| (index, session.core.home.players[index].stamina))
            .collect();
        tired.sort_by(|first, second| first.1.partial_cmp(&second.1).unwrap());

        let mut fresh: Vec<usize> = session
            .core
            .home
            .bench
            .iter()
            .copied()
            .filter(|index| session.core.home.players[*index].position != Position::Goalkeeper)
            .collect();
        fresh.sort_by(|first, second| {
            session.core.home.players[*second]
                .stamina
                .partial_cmp(&session.core.home.players[*first].stamina)
                .unwrap()
        });

        let mut used_tired = std::collections::HashSet::new();
        let mut pairs: Vec<(usize, usize)> = Vec::new();
        for bench_index in &fresh {
            let bench_position = session.core.home.players[*bench_index].position;
            if let Some((starter_index, _)) = tired.iter().find(|(index, _)| {
                !used_tired.contains(index)
                    && session.core.home.players[*index].slot_position == bench_position
            }) {
                used_tired.insert(*starter_index);
                pairs.push((*starter_index, *bench_index));
                if pairs.len() == 3 {
                    break;
                }
            }
        }
        assert_eq!(pairs.len(), 3, "bench cover should match three slots");
        let outgoing: Vec<(PlayerId, f32)> = pairs
            .iter()
            .map(|(index, _)| {
                let player = &session.core.home.players[*index];
                (player.id, player.effective_pace())
            })
            .collect();
        let incoming: Vec<PlayerId> = pairs
            .iter()
            .map(|(_, index)| session.core.home.players[*index].id)
            .collect();
        let stamina_before = session.core.home.average_stamina();

        for ((player_off, _), player_on) in outgoing.iter().zip(incoming.iter()) {
            session
                .substitute(TeamSide::Home, *player_off, *player_on)
                .expect("late substitution");
        }

        let incoming_pace: f32 = incoming
            .iter()
            .map(|id| {
                let index = session
                    .core
                    .home
                    .players
                    .iter()
                    .position(|player| player.id == *id)
                    .expect("incoming player exists");
                session.core.home.players[index].effective_pace()
            })
            .sum::<f32>()
            / incoming.len() as f32;
        let outgoing_pace: f32 =
            outgoing.iter().map(|(_, pace)| *pace).sum::<f32>() / outgoing.len() as f32;

        assert!(
            incoming_pace > outgoing_pace * 1.10,
            "fresh legs should be visibly quicker: {incoming_pace:.3} vs {outgoing_pace:.3}"
        );
        assert!(
            session.core.home.average_stamina() > stamina_before,
            "substitutions should raise the average stamina of the XI"
        );
    }

    #[test]
    fn a_20_rated_attacking_team_reliably_beats_a_10_rated_team() {
        let attacking = Tactics {
            formation: Formation::FourThreeThree,
            mentality: Mentality::Attacking,
            passing: PassingStyle::Mixed,
            pressing: Pressing::Normal,
            marking: Marking::Mixed,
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
    fn average_stamina_high_press_crosses_sub_fifty_five_in_final_quarter() {
        let high = Tactics {
            pressing: Pressing::High,
            ..Tactics::default()
        };
        let home = team(10, high, 1);
        let away = team(10, Tactics::default(), 2);
        let mut session = MatchSession::new(MatchConfig::new(4242, home, away)).expect("session");
        let mut crossing = None;
        for minute in 1..=90u8 {
            session.advance_to(minute).expect("advance");
            let states = session.player_states(TeamSide::Home);
            let on_pitch: Vec<_> = states.iter().filter(|state| state.on_pitch).collect();
            let average = on_pitch.iter().map(|state| state.stamina).sum::<f32>()
                / on_pitch.len().max(1) as f32;
            if average < 55.0 {
                crossing = Some((minute, average));
                break;
            }
        }
        let (minute, stamina) = crossing.expect("high press should eventually hit the cliff");
        assert!(
            (60..=75).contains(&minute),
            "average-stamina high press crossed 55% at minute {minute} ({stamina:.1}%)"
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
    fn a_50_ca_gap_controls_possession_and_results_in_a_mirror_matchup() {
        let tactics = Tactics::new(
            Formation::FourFourTwo,
            Mentality::Attacking,
            PassingStyle::Short,
            Pressing::High,
        );
        let matches = 400u32;
        let strong_template = team(19, tactics, 1);
        let weak_template = team(14, tactics, 2);
        let mut possession_total = 0.0f64;
        let mut strong_wins = 0u32;

        for match_index in 0..matches {
            let strong_at_home = match_index.is_multiple_of(2);
            let seed = 700_000 + 19 * 100_000 + u64::from(match_index);
            let config = if strong_at_home {
                MatchConfig::new(seed, strong_template.clone(), weak_template.clone())
            } else {
                MatchConfig::new(seed, weak_template.clone(), strong_template.clone())
            };
            let report = simulate_match(config).expect("match");
            let (strong_goals, weak_goals, strong_possession) = if strong_at_home {
                (
                    report.home_goals,
                    report.away_goals,
                    report.stats.home_possession_percent(),
                )
            } else {
                (
                    report.away_goals,
                    report.home_goals,
                    100.0 - report.stats.home_possession_percent(),
                )
            };
            possession_total += f64::from(strong_possession);
            if strong_goals > weak_goals {
                strong_wins += 1;
            }
        }

        let average_possession = possession_total / f64::from(matches);
        let win_rate = f64::from(strong_wins) / f64::from(matches);
        assert!(
            average_possession >= 57.0,
            "19v14 mirror should control at least 57% possession, got {average_possession:.1}%"
        );
        assert!(
            win_rate >= 0.75,
            "19v14 mirror should win at least 75% of matches, got {:.1}%",
            win_rate * 100.0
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
    #[test]
    fn knockout_ties_go_to_extra_time_and_penalties_deterministically() {
        let tactics = Tactics::default();
        let home = MatchTeam::uniform(1, "Ashford", 12, tactics);
        let away = MatchTeam::uniform(2, "Bramley", 12, tactics);
        let mut found = None;
        for seed in 1..400u64 {
            let config = MatchConfig::new(seed, home.clone(), away.clone()).with_knockout(true);
            let report = simulate_match(config).expect("knockout match");
            if report.shootout.is_some() {
                found = Some((seed, report));
                break;
            }
        }
        let (seed, report) = found.expect("identical teams should produce a tied knockout tie");
        assert!(report.extra_time, "tie should play extra time");
        assert!(report.finished);
        assert_eq!(report.minute, 120);
        let shootout = report.shootout.as_ref().expect("shootout");
        assert_ne!(shootout.home_penalties, shootout.away_penalties);
        assert_eq!(report.winner(), Some(shootout.winner));
        assert!(!shootout.kicks.is_empty());
        assert!(shootout.kicks.iter().any(|kick| kick.scored));
        let replay =
            simulate_match(MatchConfig::new(seed, home, away).with_knockout(true)).expect("replay");
        assert_eq!(replay.shootout, report.shootout);

        // The same seed without a knockout flag finishes level at 90.
        let league = simulate_match(MatchConfig::new(
            seed,
            MatchTeam::uniform(1, "Ashford", 12, tactics),
            MatchTeam::uniform(2, "Bramley", 12, tactics),
        ))
        .expect("league match");
        assert_eq!(league.minute, 90);
        assert!(league.shootout.is_none());
        assert!(!league.extra_time);
    }
    fn marking_tactics(marking: Marking, pressing: Pressing) -> Tactics {
        Tactics::with_marking(
            Formation::FourFourTwo,
            Mentality::Balanced,
            PassingStyle::Mixed,
            pressing,
            marking,
        )
    }

    fn set_all_attributes(
        team: &mut MatchTeam,
        apply: impl Fn(&mut crate::attributes::Attributes),
    ) {
        for player in &mut team.players {
            apply(&mut player.attributes);
        }
    }

    #[test]
    fn marking_stamina_and_discipline_follow_the_tradeoff_curve() {
        const MATCHES: u32 = 100;
        let markings = [Marking::Zonal, Marking::Mixed, Marking::ManMarking];
        let mut stamina = [0.0f64; 3];
        let mut fouls = [0u32; 3];
        let mut yellows = [0u32; 3];
        let opponent = Tactics::with_formation(Formation::FourFourTwo);
        for (marking_index, marking) in markings.into_iter().enumerate() {
            let tactics = marking_tactics(marking, Pressing::High);
            for index in 0..MATCHES {
                let report = simulate_match(MatchConfig::new(
                    50_000 + marking_index as u64 * 2_000 + u64::from(index),
                    team(12, tactics, 1),
                    team(12, opponent, 2),
                ))
                .expect("match");
                stamina[marking_index] += f64::from(report.stats.home.average_stamina_end);
                fouls[marking_index] += u32::from(report.stats.home.fouls);
                yellows[marking_index] += u32::from(report.stats.home.yellow_cards);
            }
        }
        let average = |total: f64| total / MATCHES as f64;
        let zonal_stamina = average(stamina[0]);
        let mixed_stamina = average(stamina[1]);
        let man_stamina = average(stamina[2]);
        assert!(
            zonal_stamina - mixed_stamina > 1.0 && mixed_stamina - man_stamina > 1.0,
            "stamina ordering broke: zonal {zonal_stamina:.1}, mixed {mixed_stamina:.1}, man {man_stamina:.1}"
        );
        assert!(
            fouls[2] > fouls[1] && fouls[1] > fouls[0],
            "foul ordering broke: zonal {}, mixed {}, man {}",
            fouls[0],
            fouls[1],
            fouls[2]
        );
        assert!(
            yellows[2] > yellows[1] && yellows[1] >= yellows[0],
            "yellow-card ordering broke: zonal {}, mixed {}, man {}",
            yellows[0],
            yellows[1],
            yellows[2]
        );
    }

    #[test]
    fn marking_styles_have_distinct_matchup_counterplay() {
        const MATCHES: u32 = 48;

        let average_xg = |attacking: PassingStyle,
                          marking: Marking,
                          attack_setup: &dyn Fn(&mut MatchTeam)|
         -> f64 {
            let attacker_tactics = Tactics::new(
                Formation::FourFourTwo,
                Mentality::Balanced,
                attacking,
                Pressing::Normal,
            );
            let defender_tactics = Tactics::with_formation(Formation::FourFourTwo).marking(marking);
            let mut total = 0.0f64;
            for index in 0..MATCHES {
                let mut home = team(14, attacker_tactics, 1);
                attack_setup(&mut home);
                let away = team(14, defender_tactics, 2);
                let report =
                    simulate_match(MatchConfig::new(60_000 + u64::from(index), home, away))
                        .expect("match");
                total += f64::from(report.stats.home.xg);
            }
            total / MATCHES as f64
        };

        // Zonal protects central lanes against patient Short buildup, while
        // Direct physical/aerial play finds space between the zones.
        let short_zonal = average_xg(PassingStyle::Short, Marking::Zonal, &|_| {});
        let short_mixed = average_xg(PassingStyle::Short, Marking::Mixed, &|_| {});
        let short_man = average_xg(PassingStyle::Short, Marking::ManMarking, &|_| {});
        assert!(
            short_zonal + 0.03 < short_mixed && short_zonal + 0.08 < short_man,
            "Zonal should suppress Short buildup: zonal {short_zonal:.2}, mixed {short_mixed:.2}, man {short_man:.2}"
        );

        let direct_zonal = average_xg(PassingStyle::Direct, Marking::Zonal, &|_| {});
        let direct_mixed = average_xg(PassingStyle::Direct, Marking::Mixed, &|_| {});
        let direct_man = average_xg(PassingStyle::Direct, Marking::ManMarking, &|_| {});
        assert!(
            direct_zonal > direct_mixed + 0.03 && direct_mixed > direct_man + 0.05,
            "Direct should punish Zonal and be disrupted by Man-Marking: zonal {direct_zonal:.2}, mixed {direct_mixed:.2}, man {direct_man:.2}"
        );

        let physical_setup = |team: &mut MatchTeam| {
            set_all_attributes(team, |attributes| {
                attributes.strength = 20;
                attributes.pace = 18;
            });
        };
        let physical_zonal = average_xg(PassingStyle::Direct, Marking::Zonal, &physical_setup);
        let physical_mixed = average_xg(PassingStyle::Direct, Marking::Mixed, &physical_setup);
        assert!(
            physical_zonal > physical_mixed + 0.08,
            "a physical Direct mismatch should punish Zonal: zonal {physical_zonal:.2}, mixed {physical_mixed:.2}"
        );
    }

    #[test]
    fn marking_scales_with_mental_physical_fit_and_1v1_exposure() {
        const MATCHES: u32 = 48;
        let markings = [Marking::Zonal, Marking::Mixed, Marking::ManMarking];

        // Attribute-skewed defensive units should prefer their matching scheme.
        let mut mental_defenders = team(12, Tactics::default(), 2);
        set_all_attributes(&mut mental_defenders, |attributes| {
            attributes.decisions = 20;
            attributes.composure = 20;
            attributes.work_rate = 20;
            attributes.tackling = 8;
            attributes.marking = 8;
            attributes.pace = 8;
            attributes.stamina = 8;
        });
        let mut physical_defenders = team(12, Tactics::default(), 2);
        set_all_attributes(&mut physical_defenders, |attributes| {
            attributes.tackling = 20;
            attributes.marking = 20;
            attributes.pace = 20;
            attributes.stamina = 20;
            attributes.decisions = 8;
            attributes.composure = 8;
            attributes.work_rate = 8;
        });
        let attacker_tactics = Tactics::new(
            Formation::FourFourTwo,
            Mentality::Balanced,
            PassingStyle::Mixed,
            Pressing::Normal,
        );
        let conceded = |defenders: &MatchTeam, marking: Marking| -> f64 {
            let mut total = 0.0f64;
            for index in 0..MATCHES {
                let mut away = defenders.clone();
                away.tactics = Tactics::with_formation(Formation::FourFourTwo).marking(marking);
                let report = simulate_match(MatchConfig::new(
                    70_000 + u64::from(index),
                    team(14, attacker_tactics, 1),
                    away,
                ))
                .expect("match");
                total += f64::from(report.stats.home.xg);
            }
            total / MATCHES as f64
        };
        let mental_zonal = conceded(&mental_defenders, Marking::Zonal);
        let mental_man = conceded(&mental_defenders, Marking::ManMarking);
        assert!(
            mental_zonal + 0.15 < mental_man,
            "Zonal should use Decisions/Composure/Work Rate better than Man-Marking: zonal {mental_zonal:.2}, man {mental_man:.2}"
        );
        let physical_zonal = conceded(&physical_defenders, Marking::Zonal);
        let physical_man = conceded(&physical_defenders, Marking::ManMarking);
        assert!(
            physical_man + 0.10 < physical_zonal,
            "Man-Marking should use Marking/Tackling/Pace/Stamina better than Zonal: man {physical_man:.2}, zonal {physical_zonal:.2}"
        );

        // A superior Dribbling + Pace attacker breaks man-marking assignments
        // and creates higher-quality chances behind the beaten marker.
        let mut dribble_xg = [0.0f64; 3];
        for (marking_index, marking) in markings.into_iter().enumerate() {
            let defender_tactics = Tactics::with_formation(Formation::FourFourTwo).marking(marking);
            let attacker_tactics = Tactics::new(
                Formation::FourThreeThree,
                Mentality::Balanced,
                PassingStyle::Mixed,
                Pressing::Normal,
            );
            for index in 0..MATCHES {
                let mut home = team(14, attacker_tactics, 1);
                set_all_attributes(&mut home, |attributes| {
                    attributes.dribbling = 20;
                    attributes.pace = 20;
                });
                let away = team(12, defender_tactics, 2);
                let report =
                    simulate_match(MatchConfig::new(80_000 + u64::from(index), home, away))
                        .expect("match");
                dribble_xg[marking_index] += f64::from(report.stats.home.xg);
            }
        }
        let averages = dribble_xg.map(|total| total / MATCHES as f64);
        assert!(
            averages[2] > averages[1] + 0.15 && averages[2] > averages[0] + 0.15,
            "Man-Marking should be exposed by elite Dribbling+Pace: zonal {:.2}, mixed {:.2}, man {:.2}",
            averages[0],
            averages[1],
            averages[2]
        );
    }

    #[test]
    fn live_marking_switch_preserves_deterministic_simulation() {
        let home_tactics = marking_tactics(Marking::Zonal, Pressing::Normal);
        let away_tactics = Tactics::default();
        let config = MatchConfig::new(
            424_242,
            team(13, home_tactics, 1),
            team(13, away_tactics, 2),
        );
        let man_marking = home_tactics.marking(Marking::ManMarking);
        let zonal_marking = home_tactics.marking(Marking::Zonal);

        let run = |use_pause: bool| {
            let mut session = MatchSession::new(config.clone()).expect("session");
            session.advance_to(30).expect("first half hour");
            if use_pause {
                session.pause();
            }
            session
                .apply_tactics(TeamSide::Home, man_marking)
                .expect("switch to man marking");
            if use_pause {
                assert!(session.advance_minute().is_err());
                session.resume();
            }
            session.advance_to(60).expect("hour mark");
            if use_pause {
                session.pause();
            }
            session
                .apply_tactics(TeamSide::Home, zonal_marking)
                .expect("switch back to zonal");
            if use_pause {
                session.resume();
            }
            session.advance_to(90).expect("full time");
            session.into_report()
        };

        let paused = run(true);
        let unpaused = run(false);
        let replay = run(true);
        assert_eq!(paused.events, unpaused.events);
        assert_eq!(paused.stats, unpaused.stats);
        assert_eq!(paused.score(), unpaused.score());
        assert_eq!(paused.events, replay.events);
        assert_eq!(paused.stats, replay.stats);
        assert_eq!(paused.score(), replay.score());
        assert_eq!(
            paused.stats.home.average_stamina_end,
            replay.stats.home.average_stamina_end
        );
    }

    #[test]
    fn trait_modifiers_stay_modest_and_super_sub_needs_late_minute() {
        let tactics = Tactics::default();
        let mut home = team(12, tactics, 1);
        let bench_id = home.bench()[0];
        let player_off = home.starters[5];
        for player in &mut home.players {
            if player.id == bench_id {
                player.traits = vec![PlayerTrait::SuperSub];
            }
        }
        let mut baseline = home.clone();
        for player in &mut baseline.players {
            if player.id == bench_id {
                player.traits.clear();
            }
        }
        let mut with_trait =
            MatchSession::new(MatchConfig::new(404, home.clone(), team(12, tactics, 2)))
                .expect("session");
        with_trait.advance_to(60).expect("minute 60");
        with_trait
            .substitute(TeamSide::Home, player_off, bench_id)
            .expect("late sub");
        let mut plain = MatchSession::new(MatchConfig::new(404, baseline, team(12, tactics, 2)))
            .expect("session");
        plain.advance_to(60).expect("minute 60");
        plain
            .substitute(TeamSide::Home, player_off, bench_id)
            .expect("late sub");
        let pace_with = with_trait
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == bench_id)
            .expect("incoming")
            .effective_pace();
        let pace_plain = plain
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == bench_id)
            .expect("incoming")
            .effective_pace();
        let ratio = pace_with / pace_plain;
        assert!(
            (1.04..=1.06).contains(&ratio),
            "SuperSub pace burst should be about 5%, got {ratio:.3}"
        );

        let mut big_game = runtime_player(100.0);
        big_game.attributes.finishing = 14;
        big_game.attributes.composure = 14;
        let baseline_finishing = big_game.effective_finishing();
        let baseline_composure = big_game.effective_composure();
        big_game.big_game_active = true;
        let finishing_ratio = big_game.effective_finishing() / baseline_finishing;
        let composure_ratio = big_game.effective_composure() / baseline_composure;
        assert!((1.04..=1.05).contains(&finishing_ratio));
        assert!((1.04..=1.05).contains(&composure_ratio));
    }
    fn pressure_session(seed: u64) -> MatchSession {
        let tactics = Tactics::default();
        MatchSession::new(MatchConfig::new(
            seed,
            team(12, tactics, 1),
            team(12, tactics, 2),
        ))
        .expect("session")
    }

    fn test_zone(length: u8, lane: u8) -> Zone {
        Zone::new(length, lane).expect("valid zone")
    }

    #[test]
    fn pitch_problems_trigger_and_clear_for_each_warning() {
        // Fatigue cliff clears when stamina is restored or no subs remain.
        let mut session = pressure_session(101);
        session.core.minute = 60;
        let outfield: Vec<usize> = session
            .core
            .home
            .lineup
            .iter()
            .copied()
            .filter(|index| session.core.home.players[*index].position != Position::Goalkeeper)
            .collect();
        session.core.home.players[outfield[0]].stamina = 50.0;
        session.core.home.players[outfield[1]].stamina = 52.0;
        let problems = session.analyze_pitch_problems(TeamSide::Home);
        assert!(problems
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::FatigueCliff));
        for index in &outfield[0..2] {
            session.core.home.players[*index].stamina = 90.0;
        }
        assert!(session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .all(|problem| problem.kind != PitchProblemKind::FatigueCliff));

        // Exposed flank triggers on a tired or out-of-position defender and
        // clears once the defender is fresh and natural.
        let mut session = pressure_session(102);
        session.core.minute = 40;
        let flank_index = flank_defender_index(&session.core.home, 0).expect("left back");
        let defender_id = session.core.home.players[flank_index].id;
        session.core.home.players[flank_index].stamina = 62.0;
        let flank_zone = test_zone(2, 0);
        for minute in [20u8, 24, 28] {
            session.core.events.push(MatchEvent::Dribble {
                ctx: EventContext::new(minute, flank_zone, Some(TeamSide::Away)),
                player: 9_001,
                completed: true,
                tackler: None,
            });
        }
        let problems = session.analyze_pitch_problems(TeamSide::Home);
        let flank = problems
            .iter()
            .find(|problem| problem.kind == PitchProblemKind::ExposedFlank)
            .expect("exposed flank");
        assert_eq!(flank.involved_player_ids, vec![defender_id]);
        assert!(flank.suggested_lever.contains("Sub tired"));
        session.core.home.players[flank_index].stamina = 92.0;
        assert!(!session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::ExposedFlank));
        session.core.home.players[flank_index].position = Position::CentreBack;
        session.core.home.players[flank_index]
            .secondary_positions
            .clear();
        assert!(session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::ExposedFlank));
        session.core.home.players[flank_index].position = Position::LeftBack;

        // Press being bypassed requires active High pressing and clears when
        // the manager drops the press.
        let mut session = pressure_session(103);
        session.core.minute = 45;
        session
            .apply_tactics(
                TeamSide::Home,
                Tactics {
                    pressing: Pressing::High,
                    ..Tactics::default()
                },
            )
            .expect("high press");
        for (minute, from) in [(25u8, 9_010), (30, 9_011), (35, 9_012)] {
            session.core.events.push(MatchEvent::Pass {
                ctx: EventContext::new(minute, test_zone(3, 1), Some(TeamSide::Away))
                    .with_tags(vec![StatTag::CounterAttack]),
                from,
                to: from + 100,
                completed: true,
                interceptor: None,
            });
        }
        assert!(session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::PressBeingBypassed));
        session
            .apply_tactics(
                TeamSide::Home,
                Tactics {
                    pressing: Pressing::Normal,
                    ..Tactics::default()
                },
            )
            .expect("drop press");
        assert!(!session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::PressBeingBypassed));

        // Midfield overrun triggers on central possession/turnover collapse
        // and clears once the team starts winning central actions again.
        let mut session = pressure_session(104);
        session.core.minute = 40;
        let central = test_zone(2, 1);
        for index in 0..4u8 {
            session.core.events.push(MatchEvent::Pass {
                ctx: EventContext::new(24 + index, central, Some(TeamSide::Home)),
                from: 9_020,
                to: 9_021,
                completed: false,
                interceptor: Some(9_100),
            });
        }
        for index in 0..8u8 {
            session.core.events.push(MatchEvent::Pass {
                ctx: EventContext::new(24 + index, central, Some(TeamSide::Away)),
                from: 9_030,
                to: 9_031,
                completed: true,
                interceptor: None,
            });
        }
        assert!(session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::MidfieldOverrun));
        for index in 0..14u8 {
            session.core.events.push(MatchEvent::Pass {
                ctx: EventContext::new(30 + index, central, Some(TeamSide::Home)),
                from: 9_020,
                to: 9_021,
                completed: true,
                interceptor: None,
            });
        }
        assert!(!session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::MidfieldOverrun));

        // Red-card risk triggers on a second foul or Man-Marking + High press
        // and clears when the booked player is substituted or tactics relax.
        let mut session = pressure_session(105);
        session.core.minute = 35;
        let booked_index = session.core.home.lineup[5];
        let booked_id = session.core.home.players[booked_index].id;
        session.core.home.players[booked_index].yellow = 1;
        session.core.events.push(MatchEvent::YellowCard {
            ctx: EventContext::new(20, Zone::KICKOFF, Some(TeamSide::Home)),
            player: booked_id,
            reason: CardReason::Foul,
        });
        assert!(!session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::RedCardRisk));
        session.core.events.push(MatchEvent::Pass {
            ctx: EventContext::new(28, test_zone(2, 1), Some(TeamSide::Away))
                .with_tags(vec![StatTag::Foul]),
            from: 9_040,
            to: 9_041,
            completed: false,
            interceptor: Some(booked_id),
        });
        assert!(session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::RedCardRisk));
        let bench_id = session.core.home.bench[0];
        let bench_player = session.core.home.players[bench_id].id;
        session
            .substitute(TeamSide::Home, booked_id, bench_player)
            .expect("sub booked player");
        assert!(!session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::RedCardRisk));

        let mut session = pressure_session(106);
        session.core.minute = 30;
        let booked_index = session.core.home.lineup[5];
        session.core.home.players[booked_index].yellow = 1;
        session
            .apply_tactics(
                TeamSide::Home,
                Tactics {
                    pressing: Pressing::High,
                    marking: Marking::ManMarking,
                    ..Tactics::default()
                },
            )
            .expect("high press man marking");
        assert!(session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::RedCardRisk));
        session
            .apply_tactics(TeamSide::Home, Tactics::default())
            .expect("relax tactics");
        assert!(!session
            .analyze_pitch_problems(TeamSide::Home)
            .iter()
            .any(|problem| problem.kind == PitchProblemKind::RedCardRisk));
    }

    #[test]
    fn pitch_problem_analyzer_is_silent_when_clean_and_caps_at_two() {
        let mut session = pressure_session(107);
        assert!(session.analyze_pitch_problems(TeamSide::Home).is_empty());
        session.core.minute = 50;
        let outfield: Vec<usize> = session
            .core
            .home
            .lineup
            .iter()
            .copied()
            .filter(|index| session.core.home.players[*index].position != Position::Goalkeeper)
            .collect();
        session.core.home.players[outfield[0]].stamina = 42.0;
        session.core.home.players[outfield[1]].stamina = 44.0;
        let flank_index = flank_defender_index(&session.core.home, 0).expect("left back");
        session.core.home.players[flank_index].stamina = 42.0;
        for minute in [26u8, 30, 34, 38, 42] {
            session.core.events.push(MatchEvent::Dribble {
                ctx: EventContext::new(minute, test_zone(2, 0), Some(TeamSide::Away)),
                player: 9_200,
                completed: true,
                tackler: None,
            });
        }
        session
            .apply_tactics(
                TeamSide::Home,
                Tactics {
                    pressing: Pressing::High,
                    ..Tactics::default()
                },
            )
            .expect("high press");
        for (minute, from) in [(26u8, 9_210), (30, 9_211), (34, 9_212), (38, 9_213)] {
            session.core.events.push(MatchEvent::Pass {
                ctx: EventContext::new(minute, test_zone(3, 1), Some(TeamSide::Away))
                    .with_tags(vec![StatTag::CounterAttack]),
                from,
                to: from + 1,
                completed: true,
                interceptor: None,
            });
        }
        let booked_index = session.core.home.lineup[5];
        let booked_id = session.core.home.players[booked_index].id;
        session.core.home.players[booked_index].yellow = 1;
        session.core.events.push(MatchEvent::YellowCard {
            ctx: EventContext::new(20, Zone::KICKOFF, Some(TeamSide::Home)),
            player: booked_id,
            reason: CardReason::Foul,
        });
        session.core.events.push(MatchEvent::Pass {
            ctx: EventContext::new(28, test_zone(2, 1), Some(TeamSide::Away))
                .with_tags(vec![StatTag::Foul]),
            from: 9_220,
            to: 9_221,
            completed: false,
            interceptor: Some(booked_id),
        });
        let problems = session.analyze_pitch_problems(TeamSide::Home);
        assert_eq!(problems.len(), 2, "analyzer should cap at two alerts");
        assert!(problems
            .iter()
            .all(|problem| !problem.headline.is_empty() && !problem.suggested_lever.is_empty()));
    }

    #[test]
    fn pitch_problem_analyzer_never_consumes_rng_or_mutates_state() {
        let tactics = Tactics::default();
        let config = MatchConfig::new(777, team(13, tactics, 1), team(13, tactics, 2));
        let mut session = MatchSession::new(config.clone()).expect("session");
        session.advance_to(35).expect("first half hour");
        let mut untouched = MatchSession::new(config).expect("untouched session");
        untouched.advance_to(35).expect("first half hour");
        let rng_before = session.core.rng.clone();
        let report_before = session.report();

        let _home = session.analyze_pitch_problems(TeamSide::Home);
        let _away = session.analyze_pitch_problems(TeamSide::Away);
        assert_eq!(session.core.rng, rng_before);
        assert_eq!(session.report(), report_before);
        assert_eq!(session.report(), untouched.report());

        session.advance_to(90).expect("full time");
        untouched.advance_to(90).expect("full time");
        assert_eq!(session.report().events, untouched.report().events);
        assert_eq!(session.report().stats, untouched.report().stats);
        assert_eq!(session.score(), untouched.score());
    }

    fn inject_pressure_events(session: &mut MatchSession, events: Vec<MatchEvent>) {
        let start = session.core.events.len();
        session.core.events.extend(events);
        session.core.update_pressure(start);
    }

    #[test]
    fn pressure_states_transition_and_decay_naturally() {
        let mut session = pressure_session(500);
        let player_index = session.core.home.lineup[5];
        let player_id = session.core.home.players[player_index].id;
        session.core.minute = 10;
        inject_pressure_events(
            &mut session,
            vec![MatchEvent::YellowCard {
                ctx: EventContext::new(10, Zone::KICKOFF, Some(TeamSide::Home)),
                player: player_id,
                reason: CardReason::Foul,
            }],
        );
        assert_eq!(session.core.home.players[player_index].pressure, -30);
        assert_eq!(
            session.core.home.players[player_index].pressure_state(),
            PressureState::Composed
        );

        session.core.minute = 11;
        inject_pressure_events(
            &mut session,
            vec![MatchEvent::ShotOffTarget {
                ctx: EventContext::new(11, test_zone(4, 1), Some(TeamSide::Home))
                    .with_tags(vec![StatTag::BigChance]),
                shooter: player_id,
                xg: 0.35,
            }],
        );
        assert_eq!(session.core.home.players[player_index].pressure, -58);
        assert_eq!(
            session.core.home.players[player_index].pressure_state(),
            PressureState::Rattled
        );
        assert!(session.report().events.iter().any(|event| matches!(
            event,
            MatchEvent::PressureShift {
                player,
                state: PressureState::Rattled,
                trigger: PressureTrigger::BigChanceMissed,
                ..
            } if *player == player_id
        )));

        // Calm minutes drift back to zero and clear the state.
        for _ in 0..20 {
            session.core.minute += 1;
            let start = session.core.events.len();
            session.core.update_pressure(start);
        }
        assert_eq!(session.core.home.players[player_index].pressure, 0);
        assert_eq!(
            session.core.home.players[player_index].pressure_state(),
            PressureState::Composed
        );

        // Goal + assist followed by another goal locks players in and emits the
        // structured transition event.
        let mut session = pressure_session(501);
        let scorer_index = session.core.home.lineup[9];
        let assist_index = session.core.home.lineup[6];
        let scorer_id = session.core.home.players[scorer_index].id;
        let assist_id = session.core.home.players[assist_index].id;
        session.core.minute = 20;
        inject_pressure_events(
            &mut session,
            vec![MatchEvent::Goal {
                ctx: EventContext::new(20, test_zone(4, 1), Some(TeamSide::Home)),
                scorer: scorer_id,
                assist: Some(assist_id),
                score: (1, 0),
                xg: 0.32,
            }],
        );
        assert!(session.core.home.players[scorer_index].pressure < 50);
        assert!(session.core.home.players[assist_index].pressure < 50);
        session.core.minute = 26;
        inject_pressure_events(
            &mut session,
            vec![MatchEvent::Goal {
                ctx: EventContext::new(26, test_zone(4, 1), Some(TeamSide::Home)),
                scorer: scorer_id,
                assist: Some(assist_id),
                score: (2, 0),
                xg: 0.30,
            }],
        );
        assert_eq!(
            session.core.home.players[scorer_index].pressure_state(),
            PressureState::LockedIn
        );
        assert_eq!(
            session.core.home.players[assist_index].pressure_state(),
            PressureState::LockedIn
        );
        assert!(session.report().events.iter().any(|event| matches!(
            event,
            MatchEvent::PressureShift {
                player,
                state: PressureState::LockedIn,
                trigger: PressureTrigger::Goal,
                ..
            } if *player == scorer_id
        )));

        // Two big saves lock in a goalkeeper.
        let mut session = pressure_session(502);
        let keeper_index = session.core.home.lineup[0];
        let keeper_id = session.core.home.players[keeper_index].id;
        let away_shooter = session.core.away.lineup[9];
        let away_shooter_id = session.core.away.players[away_shooter].id;
        session.core.minute = 30;
        inject_pressure_events(
            &mut session,
            vec![MatchEvent::Save {
                ctx: EventContext::new(30, test_zone(0, 1), Some(TeamSide::Away))
                    .with_tags(vec![StatTag::BigChance]),
                keeper: keeper_id,
                shooter: away_shooter_id,
                xg: 0.25,
            }],
        );
        assert!(session.core.home.players[keeper_index].pressure < 50);
        session.core.minute = 34;
        inject_pressure_events(
            &mut session,
            vec![MatchEvent::Save {
                ctx: EventContext::new(34, test_zone(0, 1), Some(TeamSide::Away))
                    .with_tags(vec![StatTag::BigChance]),
                keeper: keeper_id,
                shooter: away_shooter_id,
                xg: 0.28,
            }],
        );
        assert_eq!(
            session.core.home.players[keeper_index].pressure_state(),
            PressureState::LockedIn
        );

        // Consecutive defensive duels build pressure toward Locked In.
        let mut session = pressure_session(503);
        let defender_index = session.core.home.lineup[2];
        let defender_id = session.core.home.players[defender_index].id;
        let away_dribbler = session.core.away.lineup[9];
        let away_dribbler_id = session.core.away.players[away_dribbler].id;
        for (minute, expected_locked) in [(20u8, false), (22, false), (24, true)] {
            session.core.minute = minute;
            inject_pressure_events(
                &mut session,
                vec![MatchEvent::Dribble {
                    ctx: EventContext::new(minute, test_zone(1, 1), Some(TeamSide::Away)),
                    player: away_dribbler_id,
                    completed: false,
                    tackler: Some(defender_id),
                }],
            );
            let state = session.core.home.players[defender_index].pressure_state();
            if expected_locked {
                assert_eq!(state, PressureState::LockedIn);
            } else {
                assert_ne!(state, PressureState::LockedIn);
            }
        }
    }

    #[test]
    fn pressure_traits_and_captain_modify_gains_and_recovery() {
        // HotHead accumulates negative pressure faster.
        let tactics = Tactics::default();
        let plain_team = team(12, tactics, 1);
        let mut hot_team = plain_team.clone();
        let hot_id = hot_team.starters[5];
        for player in &mut hot_team.players {
            if player.id == hot_id {
                player.traits = vec![PlayerTrait::HotHead];
            }
        }
        let plain_id = plain_team.starters[5];
        let mut plain = MatchSession::new(MatchConfig::new(601, plain_team, team(12, tactics, 2)))
            .expect("plain");
        let mut hot =
            MatchSession::new(MatchConfig::new(601, hot_team, team(12, tactics, 2))).expect("hot");
        plain.core.minute = 10;
        hot.core.minute = 10;
        inject_pressure_events(
            &mut plain,
            vec![MatchEvent::YellowCard {
                ctx: EventContext::new(10, Zone::KICKOFF, Some(TeamSide::Home)),
                player: plain_id,
                reason: CardReason::Foul,
            }],
        );
        inject_pressure_events(
            &mut hot,
            vec![MatchEvent::YellowCard {
                ctx: EventContext::new(10, Zone::KICKOFF, Some(TeamSide::Home)),
                player: hot_id,
                reason: CardReason::Foul,
            }],
        );
        let plain_pressure = plain
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == plain_id)
            .expect("plain player")
            .pressure;
        let hot_pressure = hot
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == hot_id)
            .expect("hot player")
            .pressure;
        assert_eq!(plain_pressure, -30);
        assert_eq!(hot_pressure, -41);

        // BigGamePlayer builds positive pressure faster only in high-stakes
        // matches.
        let mut big_game_team = team(12, tactics, 1);
        let scorer_id = big_game_team.starters[9];
        for player in &mut big_game_team.players {
            if player.id == scorer_id {
                player.traits = vec![PlayerTrait::BigGamePlayer];
            }
        }
        let mut normal_stakes = MatchSession::new(MatchConfig::new(
            602,
            big_game_team.clone(),
            team(12, tactics, 2),
        ))
        .expect("normal");
        let mut high_stakes = MatchSession::new(
            MatchConfig::new(602, big_game_team, team(12, tactics, 2)).with_high_stakes(true),
        )
        .expect("high stakes");
        for session in [&mut normal_stakes, &mut high_stakes] {
            session.core.minute = 20;
            inject_pressure_events(
                session,
                vec![MatchEvent::Goal {
                    ctx: EventContext::new(20, test_zone(4, 1), Some(TeamSide::Home)),
                    scorer: scorer_id,
                    assist: None,
                    score: (1, 0),
                    xg: 0.3,
                }],
            );
        }
        let normal_pressure = normal_stakes
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == scorer_id)
            .expect("normal scorer")
            .pressure;
        let high_pressure = high_stakes
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == scorer_id)
            .expect("high scorer")
            .pressure;
        assert_eq!(normal_pressure, 44);
        assert_eq!(high_pressure, 57);

        // A high-leadership captain dampens teammates' negative spikes and
        // speeds recovery from Rattled, but not his own pressure.
        let mut captain_team = team(12, tactics, 1);
        let captain_id = captain_team.starters[0];
        let captain_index = captain_team
            .players
            .iter()
            .position(|player| player.id == captain_id)
            .expect("captain");
        captain_team.players[captain_index].attributes.leadership = 18;
        let captain_team = captain_team.with_captains(Some(captain_id), None);
        let teammate_id = captain_team.starters[5];
        let mut captained = MatchSession::new(MatchConfig::new(
            603,
            captain_team.clone(),
            team(12, tactics, 2),
        ))
        .expect("captained");
        let mut uncaptained = MatchSession::new(MatchConfig::new(
            603,
            team(12, tactics, 1),
            team(12, tactics, 2),
        ))
        .expect("uncaptained");
        captained.core.minute = 10;
        uncaptained.core.minute = 10;
        inject_pressure_events(
            &mut captained,
            vec![MatchEvent::YellowCard {
                ctx: EventContext::new(10, Zone::KICKOFF, Some(TeamSide::Home)),
                player: teammate_id,
                reason: CardReason::Foul,
            }],
        );
        inject_pressure_events(
            &mut uncaptained,
            vec![MatchEvent::YellowCard {
                ctx: EventContext::new(10, Zone::KICKOFF, Some(TeamSide::Home)),
                player: teammate_id,
                reason: CardReason::Foul,
            }],
        );
        let dampened = captained
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == teammate_id)
            .expect("teammate")
            .pressure;
        let baseline = uncaptained
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == teammate_id)
            .expect("teammate")
            .pressure;
        assert_eq!(baseline, -30);
        assert_eq!(dampened, -24);

        for session in [&mut captained, &mut uncaptained] {
            let index = session
                .core
                .home
                .players
                .iter()
                .position(|player| player.id == teammate_id)
                .expect("teammate");
            session.core.home.players[index].pressure = -60;
            session.core.minute += 1;
            let start = session.core.events.len();
            session.core.update_pressure(start);
        }
        let recovered_with_captain = captained
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == teammate_id)
            .expect("teammate")
            .pressure;
        let recovered_without = uncaptained
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == teammate_id)
            .expect("teammate")
            .pressure;
        assert_eq!(recovered_with_captain, -55);
        assert_eq!(recovered_without, -57);

        // Captain's own negative spike is not dampened.
        captained.core.minute += 1;
        let card_minute = captained.core.minute;
        inject_pressure_events(
            &mut captained,
            vec![MatchEvent::YellowCard {
                ctx: EventContext::new(card_minute, Zone::KICKOFF, Some(TeamSide::Home)),
                player: captain_id,
                reason: CardReason::Foul,
            }],
        );
        let captain_pressure = captained
            .core
            .home
            .players
            .iter()
            .find(|player| player.id == captain_id)
            .expect("captain")
            .pressure;
        assert_eq!(captain_pressure, -30);
    }

    #[test]
    fn pressure_swing_is_modest_and_symmetric() {
        let mut neutral = runtime_player(100.0);
        neutral.attributes.composure = 14;
        neutral.attributes.decisions = 14;
        neutral.attributes.finishing = 14;
        neutral.attributes.goalkeeping = 14;
        let mut rattled = neutral.clone();
        rattled.pressure = -50;
        let mut locked = neutral.clone();
        locked.pressure = 50;

        let composure_rattled = rattled.effective_composure() / neutral.effective_composure();
        let decisions_rattled = rattled.effective_decisions() / neutral.effective_decisions();
        let finishing_rattled = rattled.effective_finishing() / neutral.effective_finishing();
        let keeping_rattled = rattled.effective_goalkeeping() / neutral.effective_goalkeeping();
        let composure_locked = locked.effective_composure() / neutral.effective_composure();
        assert!((composure_rattled - 0.95).abs() < 0.001);
        assert!((decisions_rattled - 0.95).abs() < 0.001);
        assert!((finishing_rattled - 0.95).abs() < 0.001);
        assert!((keeping_rattled - 0.95).abs() < 0.001);
        assert!((composure_locked - 1.05).abs() < 0.001);
        assert!(rattled.pressure_foul_factor() > 1.0);
        assert_eq!(locked.pressure_foul_factor(), 1.0);
    }

    #[test]
    fn pressure_swings_preserve_bit_for_bit_pause_resume_determinism() {
        let tactics = Tactics::default();
        let config = MatchConfig::new(9091, team(13, tactics, 1), team(13, tactics, 2));
        let mut straight = MatchSession::new(config.clone()).expect("straight");
        let mut paused = MatchSession::new(config).expect("paused");
        let mut saw_shift = false;
        for minute in 1..=90u8 {
            if matches!(minute, 23 | 45 | 67) {
                paused.pause();
                assert!(paused.advance_minute().is_err());
                paused.resume();
            }
            let straight_events = straight.advance_to(minute).expect("straight minute");
            let paused_events = paused.advance_to(minute).expect("paused minute");
            assert_eq!(straight_events, paused_events);
            if straight_events
                .iter()
                .any(|event| matches!(event, MatchEvent::PressureShift { .. }))
            {
                saw_shift = true;
            }
            assert_eq!(
                straight.player_states(TeamSide::Home),
                paused.player_states(TeamSide::Home)
            );
            assert_eq!(
                straight.player_states(TeamSide::Away),
                paused.player_states(TeamSide::Away)
            );
        }
        assert_eq!(straight.report().events, paused.report().events);
        assert_eq!(straight.report().stats, paused.report().stats);
        assert_eq!(straight.score(), paused.score());
        let _ = saw_shift;
    }

    #[test]
    fn federation_directives_have_measurable_symmetrical_effects() {
        use crate::federation::FederationDirectiveKind;

        const MATCHES: u32 = 80;
        let high_man = Tactics::new(
            Formation::FourFourTwo,
            Mentality::Attacking,
            PassingStyle::Direct,
            Pressing::High,
        )
        .marking(Marking::ManMarking);
        let low_zonal = Tactics::new(
            Formation::FourFourTwo,
            Mentality::Defensive,
            PassingStyle::Direct,
            Pressing::Low,
        )
        .marking(Marking::Zonal);
        let balanced = Tactics::default();

        let mut base_fouls = [0u32; 2];
        let mut strict_fouls = [0u32; 2];
        let mut base_yellows = [0u32; 2];
        let mut strict_yellows = [0u32; 2];
        for index in 0..MATCHES {
            let seed = 120_000 + u64::from(index);
            let base = simulate_match(MatchConfig::new(
                seed,
                team(14, high_man, 1),
                team(14, high_man, 2),
            ))
            .expect("base");
            let strict = simulate_match(
                MatchConfig::new(seed, team(14, high_man, 1), team(14, high_man, 2))
                    .with_directive(Some(FederationDirectiveKind::StrictTacklingDirective)),
            )
            .expect("strict");
            base_fouls[0] += u32::from(base.stats.home.fouls);
            base_fouls[1] += u32::from(base.stats.away.fouls);
            strict_fouls[0] += u32::from(strict.stats.home.fouls);
            strict_fouls[1] += u32::from(strict.stats.away.fouls);
            base_yellows[0] += u32::from(base.stats.home.yellow_cards);
            base_yellows[1] += u32::from(base.stats.away.yellow_cards);
            strict_yellows[0] += u32::from(strict.stats.home.yellow_cards);
            strict_yellows[1] += u32::from(strict.stats.away.yellow_cards);
        }
        for side in 0..2 {
            assert!(
                strict_fouls[side] > base_fouls[side],
                "strict tackling should raise fouls on both sides: base {:?}, strict {:?}",
                base_fouls,
                strict_fouls
            );
            assert!(
                strict_fouls[side] >= base_fouls[side] * 105 / 100,
                "strict foul bump should be meaningful: base {:?}, strict {:?}",
                base_fouls,
                strict_fouls
            );
            assert!(
                strict_yellows[side] > base_yellows[side],
                "strict tackling should raise yellows on both sides: base {:?}, strict {:?}",
                base_yellows,
                strict_yellows
            );
        }

        // Low-press Zonal sides are outside the strict-tackling rule, so the
        // seeded stream is bit-for-bit unchanged.
        for index in 0..8u32 {
            let seed = 121_000 + u64::from(index);
            let base = simulate_match(MatchConfig::new(
                seed,
                team(12, low_zonal, 1),
                team(12, low_zonal, 2),
            ))
            .expect("base low");
            let strict = simulate_match(
                MatchConfig::new(seed, team(12, low_zonal, 1), team(12, low_zonal, 2))
                    .with_directive(Some(FederationDirectiveKind::StrictTacklingDirective)),
            )
            .expect("strict low");
            assert_eq!(base.events, strict.events);
        }

        let mut base_fouls = [0u32; 2];
        let mut phys_fouls = [0u32; 2];
        let mut strong_base_xg = [0.0f64; 2];
        let mut strong_phys_xg = [0.0f64; 2];
        let strong_tactics = Tactics::new(
            Formation::FourFourTwo,
            Mentality::Attacking,
            PassingStyle::Direct,
            Pressing::Normal,
        );
        let mut strong_base_template = team(14, strong_tactics, 1);
        set_all_attributes(&mut strong_base_template, |attributes| {
            attributes.strength = 20;
            attributes.pace = 18;
            attributes.finishing = 18;
            attributes.dribbling = 18;
        });
        let weak = team(11, balanced, 2);
        for index in 0..MATCHES {
            let seed = 122_000 + u64::from(index);
            let base = simulate_match(MatchConfig::new(
                seed,
                team(13, balanced, 1),
                team(13, balanced, 2),
            ))
            .expect("base fouls");
            let phys = simulate_match(
                MatchConfig::new(seed, team(13, balanced, 1), team(13, balanced, 2))
                    .with_directive(Some(FederationDirectiveKind::PhysicalityAllowed)),
            )
            .expect("phys fouls");
            base_fouls[0] += u32::from(base.stats.home.fouls);
            base_fouls[1] += u32::from(base.stats.away.fouls);
            phys_fouls[0] += u32::from(phys.stats.home.fouls);
            phys_fouls[1] += u32::from(phys.stats.away.fouls);

            let mut strong_home = strong_base_template.clone();
            strong_home.club_id = 1;
            let base_home =
                simulate_match(MatchConfig::new(seed, strong_home.clone(), weak.clone()))
                    .expect("strong home base");
            let phys_home = simulate_match(
                MatchConfig::new(seed, strong_home.clone(), weak.clone())
                    .with_directive(Some(FederationDirectiveKind::PhysicalityAllowed)),
            )
            .expect("strong home phys");
            strong_base_xg[0] += f64::from(base_home.stats.home.xg);
            strong_phys_xg[0] += f64::from(phys_home.stats.home.xg);

            let mut strong_away = strong_base_template.clone();
            strong_away.club_id = 2;
            let base_away =
                simulate_match(MatchConfig::new(seed, weak.clone(), strong_away.clone()))
                    .expect("strong away base");
            let phys_away = simulate_match(
                MatchConfig::new(seed, weak.clone(), strong_away.clone())
                    .with_directive(Some(FederationDirectiveKind::PhysicalityAllowed)),
            )
            .expect("strong away phys");
            strong_base_xg[1] += f64::from(base_away.stats.away.xg);
            strong_phys_xg[1] += f64::from(phys_away.stats.away.xg);
        }
        for side in 0..2 {
            assert!(
                phys_fouls[side] < base_fouls[side],
                "physicality should reduce fouls on both sides: base {:?}, phys {:?}",
                base_fouls,
                phys_fouls
            );
            assert!(
                phys_fouls[side] <= base_fouls[side] * 97 / 100,
                "physicality foul drop should be meaningful: base {:?}, phys {:?}",
                base_fouls,
                phys_fouls
            );
            assert!(
                strong_phys_xg[side] > strong_base_xg[side],
                "high-Strength direct side should gain an edge on both ends: base {:?}, phys {:?}",
                strong_base_xg,
                strong_phys_xg
            );
        }

        let mut base_stamina = [0.0f64; 2];
        let mut tempo_stamina = [0.0f64; 2];
        for index in 0..MATCHES {
            let seed = 123_000 + u64::from(index);
            let base = simulate_match(MatchConfig::new(
                seed,
                team(13, balanced, 1),
                team(13, balanced, 2),
            ))
            .expect("base tempo");
            let tempo = simulate_match(
                MatchConfig::new(seed, team(13, balanced, 1), team(13, balanced, 2))
                    .with_directive(Some(FederationDirectiveKind::HighTempoOfficiating)),
            )
            .expect("tempo");
            base_stamina[0] += f64::from(base.stats.home.average_stamina_end);
            base_stamina[1] += f64::from(base.stats.away.average_stamina_end);
            tempo_stamina[0] += f64::from(tempo.stats.home.average_stamina_end);
            tempo_stamina[1] += f64::from(tempo.stats.away.average_stamina_end);
        }
        for side in 0..2 {
            let base_avg = base_stamina[side] / f64::from(MATCHES);
            let tempo_avg = tempo_stamina[side] / f64::from(MATCHES);
            assert!(
                tempo_avg < base_avg - 0.5,
                "high-tempo officiating should drain both sides: base {base_avg:.2}, tempo {tempo_avg:.2}"
            );
        }
    }
}
