//! Dynamic nation coefficients and Economic Weather.
//!
//! Continental Cup results feed a rolling five-season coefficient table. At
//! each rollover the three nations are ranked on that table and receive gentle,
//! strictly bounded reputation, regen-quality, and broadcast-multiplier shifts.
//! Rare Economic Weather cycles share the persistent world-event log and obey a
//! single-active / four-season-cooldown anti-spam rule.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::career::{DayReport, Game};
use crate::finance::{annual_broadcast, scaled_annual_broadcast};
use crate::inbox::{InboxEntity, InboxKind};
use crate::rng::SplitMix64;
use crate::world_events::{WorldEventKind, WorldEventRecord, WORLD_EVENT_MAX_PER_SEASON};
use crate::{Club, ClubId, FixtureCompetition, NationId};

pub const NATION_COEFFICIENT_WINDOW: u16 = 5;
pub const NATION_COEFFICIENT_ENTRANTS_DIVISOR: f64 = 4.0;
pub const NATION_COEFFICIENT_GROUP_WIN: f64 = 2.0;
pub const NATION_COEFFICIENT_GROUP_DRAW: f64 = 1.0;
pub const NATION_COEFFICIENT_KNOCKOUT_QUALIFICATION: f64 = 2.0;
pub const NATION_COEFFICIENT_SEMI_FINAL: f64 = 2.0;
pub const NATION_COEFFICIENT_CHAMPION: f64 = 4.0;
pub const MAX_NATION_DYNAMIC_SHIFT: i16 = 12;
pub const MAX_NATION_RELATIVE_OFFSET: i16 = 3;
pub const MIN_NATION_RATING_FLOOR: u8 = 8;
pub const NATION_RELATIVE_OFFSET_SCALE: f64 = 20.0;
pub const MIN_BROADCAST_MULTIPLIER_BP: u16 = 9_000;
pub const MAX_BROADCAST_MULTIPLIER_BP: u16 = 11_200;
pub const BROADCAST_RELATIVE_SCALE: f64 = 0.6;
pub const BROADCAST_RELATIVE_FLOOR: f64 = -0.10;
pub const BROADCAST_RELATIVE_CEILING: f64 = 0.12;
pub const BROADCAST_BOOM_MULTIPLIER: f64 = 1.12;
pub const TRANSFER_CREDIT_CRUNCH_MULTIPLIER: f64 = 0.85;
pub const ECONOMIC_WEATHER_DURATION_SEASONS: u16 = 2;
pub const ECONOMIC_WEATHER_COOLDOWN_SEASONS: u16 = 4;
pub const ECONOMIC_WEATHER_CHANCE_PERCENT: u32 = 12;

/// One nation's Continental Cup coefficient for one season. Points are total
/// cup points earned by that nation's entrants, averaged across four entrants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NationCoefficientHistory {
    pub season: u16,
    pub nation_id: NationId,
    pub points: f64,
}

/// Persistent dynamic state for one nation. Baselines preserve the original
/// world-pack values so long saves can never drift permanently off-course.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NationDynamicsState {
    #[serde(default)]
    pub baseline_reputation: u8,
    #[serde(default)]
    pub baseline_regen_quality: u8,
    #[serde(default = "default_broadcast_multiplier_bp")]
    pub broadcast_multiplier_bp: u16,
    #[serde(default)]
    pub rank: u8,
    #[serde(default)]
    pub previous_rank: u8,
}

fn default_broadcast_multiplier_bp() -> u16 {
    10_000
}

impl Default for NationDynamicsState {
    fn default() -> Self {
        Self {
            baseline_reputation: 0,
            baseline_regen_quality: 0,
            broadcast_multiplier_bp: default_broadcast_multiplier_bp(),
            rank: 0,
            previous_rank: 0,
        }
    }
}

/// Per-season snapshot used by the UI and soak reports to show how the three
/// nations moved over a long career.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NationDynamicsSnapshot {
    pub season: u16,
    pub nation_id: NationId,
    pub rank: u8,
    pub previous_rank: u8,
    pub five_year_points: f64,
    pub reputation: u8,
    pub regen_quality: u8,
    pub broadcast_multiplier_bp: u16,
}

/// UI-ready row for one nation's current coefficient and dynamic state.
#[derive(Debug, Clone, PartialEq)]
pub struct NationCoefficientRow {
    pub nation_id: NationId,
    pub nation_name: String,
    pub rank: u8,
    pub previous_rank: u8,
    pub trend: i8,
    pub five_year_points: f64,
    pub last_season_points: f64,
    pub reputation: u8,
    pub baseline_reputation: u8,
    pub regen_quality: u8,
    pub baseline_regen_quality: u8,
    pub broadcast_multiplier: f64,
}

fn nation_rank_for_reputation(game: &Game) -> HashMap<NationId, u8> {
    let mut nations: Vec<(NationId, u8)> = game
        .world
        .nations
        .iter()
        .map(|nation| (nation.id, nation.reputation))
        .collect();
    nations.sort_by(|first, second| second.1.cmp(&first.1).then_with(|| first.0.cmp(&second.0)));
    nations
        .into_iter()
        .enumerate()
        .map(|(index, (nation_id, _))| (nation_id, index as u8 + 1))
        .collect()
}

/// Smoothly map relative coefficient performance onto a -3..=+3 rating offset.
pub fn relative_nation_target_offset(rel: f64) -> i16 {
    if !rel.is_finite() {
        return 0;
    }
    (rel * NATION_RELATIVE_OFFSET_SCALE).round().clamp(
        -f64::from(MAX_NATION_RELATIVE_OFFSET),
        f64::from(MAX_NATION_RELATIVE_OFFSET),
    ) as i16
}

/// Target 1–20 rating from a baseline plus relative offset, bounded to ±3 of
/// baseline and the hard 8..=20 floor/ceiling.
fn target_nation_rating(baseline: u8, offset: i16) -> u8 {
    let base = i16::from(baseline.clamp(1, 20));
    let lower = if baseline >= MIN_NATION_RATING_FLOOR {
        i16::from(baseline.saturating_sub(MAX_NATION_RELATIVE_OFFSET as u8))
            .max(i16::from(MIN_NATION_RATING_FLOOR))
    } else {
        base
    };
    let upper = i16::from(baseline.saturating_add(MAX_NATION_RELATIVE_OFFSET as u8)).min(20);
    (base + offset).clamp(lower, upper) as u8
}

/// Move one point per season toward the target while remaining reversible.
fn step_nation_rating(current: u8, target: u8) -> u8 {
    if current < target {
        current.saturating_add(1).min(target)
    } else if current > target {
        current.saturating_sub(1).max(target)
    } else {
        current
    }
}

fn relative_broadcast_multiplier_bp(rel: f64) -> u16 {
    let rel = if rel.is_finite() { rel } else { 0.0 };
    let multiplier = (1.0
        + (rel * BROADCAST_RELATIVE_SCALE)
            .clamp(BROADCAST_RELATIVE_FLOOR, BROADCAST_RELATIVE_CEILING))
    .clamp(
        f64::from(MIN_BROADCAST_MULTIPLIER_BP) / 10_000.0,
        f64::from(MAX_BROADCAST_MULTIPLIER_BP) / 10_000.0,
    );
    (multiplier * 10_000.0).round().clamp(
        f64::from(MIN_BROADCAST_MULTIPLIER_BP),
        f64::from(MAX_BROADCAST_MULTIPLIER_BP),
    ) as u16
}

impl Game {
    /// Backfill dynamic nation state for new games, legacy saves, and v1 packs.
    pub fn ensure_nation_dynamics(&mut self) {
        crate::charter::backfill_nation_regen_quality(&mut self.world);
        let baseline_ranks = nation_rank_for_reputation(self);
        let nations = self.world.nations.clone();
        for nation in nations {
            let default_rank = baseline_ranks.get(&nation.id).copied().unwrap_or(1);
            let entry =
                self.nation_dynamics
                    .entry(nation.id)
                    .or_insert_with(|| NationDynamicsState {
                        baseline_reputation: nation.reputation,
                        baseline_regen_quality: nation.regen_quality.max(1),
                        broadcast_multiplier_bp: default_broadcast_multiplier_bp(),
                        rank: default_rank,
                        previous_rank: default_rank,
                    });
            if entry.baseline_reputation == 0 {
                entry.baseline_reputation = nation.reputation;
            }
            if entry.baseline_regen_quality == 0 {
                entry.baseline_regen_quality = nation.regen_quality.max(1);
            }
            if entry.broadcast_multiplier_bp == 0 {
                entry.broadcast_multiplier_bp = default_broadcast_multiplier_bp();
            }
            entry.broadcast_multiplier_bp = entry
                .broadcast_multiplier_bp
                .clamp(MIN_BROADCAST_MULTIPLIER_BP, MAX_BROADCAST_MULTIPLIER_BP);
            if entry.rank == 0 {
                entry.rank = default_rank;
            }
            if entry.previous_rank == 0 {
                entry.previous_rank = entry.rank;
            }
        }
    }

    /// Compute one season's nation coefficients from the 12/16-club Continental
    /// Cup, averaging each nation's total points across four entrants.
    pub fn compute_nation_coefficients_for_season(
        &self,
        season: u16,
    ) -> Vec<NationCoefficientHistory> {
        compute_nation_coefficients(self, season)
    }

    /// Rolling five-season coefficient total for one nation.
    pub fn rolling_nation_coefficient_total(
        &self,
        nation_id: NationId,
        through_season: u16,
    ) -> f64 {
        let first = through_season.saturating_sub(NATION_COEFFICIENT_WINDOW - 1);
        self.nation_coefficients
            .iter()
            .filter(|record| {
                record.nation_id == nation_id
                    && record.season >= first
                    && record.season <= through_season
            })
            .map(|record| record.points)
            .sum()
    }

    /// Idempotently record one season's coefficients, then rank the nations on
    /// the rolling five-year table and apply gentle bounded shifts.
    pub fn update_nation_coefficients_and_dynamics(&mut self, season: u16) {
        self.ensure_nation_dynamics();
        let computed = compute_nation_coefficients(self, season);
        self.nation_coefficients
            .retain(|record| record.season != season);
        self.nation_coefficients.extend(computed);
        self.nation_coefficients.sort_by(|first, second| {
            first
                .season
                .cmp(&second.season)
                .then_with(|| first.nation_id.cmp(&second.nation_id))
        });
        self.update_nation_dynamics_for_season(season);
    }

    /// Rank the nations on the rolling five-season table for `season` and move
    /// reputation, regen quality, and broadcast toward coefficient-relative
    /// targets. Ratings move at most one point per season toward a ±3 offset
    /// from baseline, with a hard 8..=20 floor/ceiling.
    pub fn update_nation_dynamics_for_season(&mut self, season: u16) {
        self.ensure_nation_dynamics();
        let mut totals: Vec<(NationId, f64)> = self
            .world
            .nations
            .iter()
            .map(|nation| {
                (
                    nation.id,
                    self.rolling_nation_coefficient_total(nation.id, season),
                )
            })
            .collect();
        totals.sort_by(|first, second| {
            second
                .1
                .partial_cmp(&first.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| first.0.cmp(&second.0))
        });
        let ranks: HashMap<NationId, u8> = totals
            .iter()
            .enumerate()
            .map(|(index, (nation_id, _))| (*nation_id, index as u8 + 1))
            .collect();
        let total_by_nation: HashMap<NationId, f64> = totals.iter().copied().collect();
        let mean_points = if total_by_nation.is_empty() {
            0.0
        } else {
            total_by_nation.values().sum::<f64>() / total_by_nation.len() as f64
        };
        let mean_denominator = mean_points.max(1.0);
        let nation_ids: Vec<NationId> = self.world.nations.iter().map(|nation| nation.id).collect();

        let mut snapshots = Vec::with_capacity(nation_ids.len());
        for nation_id in nation_ids {
            let rank = ranks.get(&nation_id).copied().unwrap_or(1);
            let old_rank = self
                .nation_dynamics
                .get(&nation_id)
                .map_or(rank, |state| state.rank.max(1));
            let points = total_by_nation.get(&nation_id).copied().unwrap_or(0.0);
            let rel = (points - mean_points) / mean_denominator;
            let target_offset = relative_nation_target_offset(rel);
            let state =
                self.nation_dynamics
                    .entry(nation_id)
                    .or_insert_with(|| NationDynamicsState {
                        baseline_reputation: self
                            .world
                            .nation(nation_id)
                            .map_or(10, |nation| nation.reputation),
                        baseline_regen_quality: self
                            .world
                            .nation(nation_id)
                            .map_or(10, |nation| nation.regen_quality.max(1)),
                        broadcast_multiplier_bp: default_broadcast_multiplier_bp(),
                        rank,
                        previous_rank: rank,
                    });
            state.previous_rank = old_rank;
            state.rank = rank;
            let next_bp = relative_broadcast_multiplier_bp(rel);
            state.broadcast_multiplier_bp = next_bp;
            let baseline_rep = state.baseline_reputation;
            let baseline_regen = state.baseline_regen_quality;
            let target_rep = target_nation_rating(baseline_rep, target_offset);
            let target_regen = target_nation_rating(baseline_regen, target_offset);
            if let Some(nation) = self
                .world
                .nations
                .iter_mut()
                .find(|nation| nation.id == nation_id)
            {
                nation.reputation = step_nation_rating(nation.reputation, target_rep);
                nation.regen_quality =
                    step_nation_rating(nation.regen_quality.max(1), target_regen);
            }
            let (reputation, regen_quality) = self
                .world
                .nation(nation_id)
                .map_or((baseline_rep, baseline_regen), |nation| {
                    (nation.reputation, nation.regen_quality)
                });
            snapshots.push(NationDynamicsSnapshot {
                season,
                nation_id,
                rank: state.rank,
                previous_rank: state.previous_rank,
                five_year_points: points,
                reputation,
                regen_quality,
                broadcast_multiplier_bp: next_bp,
            });
        }
        self.nation_dynamics_history
            .retain(|snapshot| snapshot.season != season);
        self.nation_dynamics_history.extend(snapshots);
        self.nation_dynamics_history.sort_by(|first, second| {
            first
                .season
                .cmp(&second.season)
                .then_with(|| first.nation_id.cmp(&second.nation_id))
        });
    }

    /// Current coefficient multiplier for a nation's Tier 1 and Tier 2 broadcast
    /// distributions (strictly bounded 0.88×–1.12×).
    pub fn nation_broadcast_multiplier(&self, nation_id: NationId) -> f64 {
        let bp = self
            .nation_dynamics
            .get(&nation_id)
            .map_or(10_000, |state| state.broadcast_multiplier_bp);
        f64::from(bp.clamp(MIN_BROADCAST_MULTIPLIER_BP, MAX_BROADCAST_MULTIPLIER_BP)) / 10_000.0
    }

    pub fn broadcast_multiplier_bp(&self, nation_id: NationId) -> u16 {
        self.nation_dynamics
            .get(&nation_id)
            .map_or(10_000, |state| {
                state
                    .broadcast_multiplier_bp
                    .clamp(MIN_BROADCAST_MULTIPLIER_BP, MAX_BROADCAST_MULTIPLIER_BP)
            })
    }

    /// Combined coefficient × active Broadcast Boom multiplier.
    pub fn effective_broadcast_multiplier(&self, nation_id: NationId, season: u16) -> f64 {
        self.nation_broadcast_multiplier(nation_id)
            * self.broadcast_weather_multiplier(nation_id, season)
    }

    pub fn effective_annual_broadcast(&self, club: &Club, tier: u8) -> i64 {
        let multiplier =
            self.effective_broadcast_multiplier(club.nation_id, self.season_start_year);
        scaled_annual_broadcast(club, tier, multiplier)
    }

    pub fn base_annual_broadcast(&self, club: &Club, tier: u8) -> i64 {
        annual_broadcast(club, tier)
    }

    /// Most recent economic-weather start record, if any.
    pub fn economic_weather_history(&self) -> Vec<&WorldEventRecord> {
        self.world_event_history
            .iter()
            .filter(|record| record.kind.is_economic_weather())
            .collect()
    }

    pub fn active_economic_weather_for(&self, season: u16) -> Option<&WorldEventRecord> {
        self.world_event_history.iter().rev().find(|record| {
            record.kind.is_economic_weather()
                && record.season <= season
                && season <= record.season + ECONOMIC_WEATHER_DURATION_SEASONS - 1
        })
    }

    pub fn active_economic_weather(&self) -> Option<&WorldEventRecord> {
        self.active_economic_weather_for(self.season_start_year)
    }

    /// Anti-spam rule: one active two-season cycle, then four full seasons of
    /// global cooldown before another may begin.
    pub fn economic_weather_on_cooldown(&self, season: u16) -> bool {
        let Some(last_start) = self
            .world_event_history
            .iter()
            .filter(|record| record.kind.is_economic_weather())
            .map(|record| record.season)
            .max()
        else {
            return false;
        };
        let earliest_next = last_start
            .saturating_add(ECONOMIC_WEATHER_DURATION_SEASONS)
            .saturating_add(ECONOMIC_WEATHER_COOLDOWN_SEASONS);
        season < earliest_next
    }

    fn weather_record_applies_to_nation(record: &WorldEventRecord, nation_id: NationId) -> bool {
        match record.kind {
            WorldEventKind::BroadcastBoom => record.nation_id == Some(nation_id),
            WorldEventKind::TransferCreditCrunch => {
                record.nation_id.is_none() || record.nation_id == Some(nation_id)
            }
            _ => false,
        }
    }

    pub fn broadcast_weather_multiplier(&self, nation_id: NationId, season: u16) -> f64 {
        match self.active_economic_weather_for(season) {
            Some(record)
                if record.kind == WorldEventKind::BroadcastBoom
                    && Self::weather_record_applies_to_nation(record, nation_id) =>
            {
                BROADCAST_BOOM_MULTIPLIER
            }
            _ => 1.0,
        }
    }

    pub fn transfer_budget_multiplier(&self, nation_id: NationId, season: u16) -> f64 {
        match self.active_economic_weather_for(season) {
            Some(record)
                if record.kind == WorldEventKind::TransferCreditCrunch
                    && Self::weather_record_applies_to_nation(record, nation_id) =>
            {
                TRANSFER_CREDIT_CRUNCH_MULTIPLIER
            }
            _ => 1.0,
        }
    }

    pub fn ai_transfer_budget_multiplier(&self, club: &Club) -> f64 {
        self.transfer_budget_multiplier(club.nation_id, self.season_start_year)
    }

    /// Record an Economic Weather cycle, obeying the active/cooldown and global
    /// per-season event caps.
    pub fn trigger_economic_weather(
        &mut self,
        season: u16,
        kind: WorldEventKind,
        nation_id: Option<NationId>,
        report: &mut DayReport,
    ) -> bool {
        if !kind.is_economic_weather() {
            return false;
        }
        if self.economic_weather_on_cooldown(season) {
            return false;
        }
        if self.events_in_season(season) >= WORLD_EVENT_MAX_PER_SEASON {
            return false;
        }
        if kind == WorldEventKind::BroadcastBoom && nation_id.is_none() {
            return false;
        }
        if let Some(nation_id) = nation_id {
            if self.world.nation(nation_id).is_none() {
                return false;
            }
        }
        self.world_event_history.push(WorldEventRecord {
            season,
            kind,
            club_id: 0,
            nation_id,
        });
        let nation_name = nation_id
            .and_then(|id| self.world.nation(id))
            .map(|nation| nation.name.clone());
        let (headline, body) = match kind {
            WorldEventKind::BroadcastBoom => {
                let name = nation_name
                    .clone()
                    .unwrap_or_else(|| "A nation".to_string());
                (
                    format!("Broadcast boom — {name}"),
                    vec![
                        format!(
                            "{name} have signed a richer media cycle: +12% broadcast revenue for two seasons."
                        ),
                        "The uplift applies to every Tier 1 and Tier 2 club in the nation.".to_string(),
                    ],
                )
            }
            WorldEventKind::TransferCreditCrunch => {
                let scope = nation_name
                    .clone()
                    .map(|name| format!("{name} and beyond"))
                    .unwrap_or_else(|| "The global market".to_string());
                (
                    "Transfer credit crunch".to_string(),
                    vec![
                        format!(
                            "{scope} tightens lending: club transfer budgets fall 15% for two seasons."
                        ),
                        "Loans, Bosman moves, and academy graduates become the smart route."
                            .to_string(),
                    ],
                )
            }
            _ => return false,
        };
        let club_name = self.user_club().name.clone();
        self.push_inbox(
            report,
            InboxKind::WorldNews,
            headline,
            body,
            vec![InboxEntity::club(self.user_club_id, club_name)],
        );
        true
    }

    /// Rare off-season roll for a macro weather cycle.
    pub fn maybe_trigger_economic_weather(&mut self, report: &mut DayReport) -> bool {
        let season = self.season_start_year;
        if self.economic_weather_on_cooldown(season) {
            return false;
        }
        if self.events_in_season(season) >= WORLD_EVENT_MAX_PER_SEASON {
            return false;
        }
        let mut rng = SplitMix64::new(
            self.seed
                ^ 0x4543_4F4E_5745_4154
                ^ u64::from(season).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        if !rng.chance(ECONOMIC_WEATHER_CHANCE_PERCENT) {
            return false;
        }
        let mut nation_ids: Vec<NationId> =
            self.world.nations.iter().map(|nation| nation.id).collect();
        nation_ids.sort_unstable();
        if nation_ids.is_empty() {
            return false;
        }
        let kind = if rng.chance(55) {
            WorldEventKind::BroadcastBoom
        } else {
            WorldEventKind::TransferCreditCrunch
        };
        let nation_id = if kind == WorldEventKind::BroadcastBoom || rng.chance(50) {
            Some(nation_ids[rng.range_usize(0, nation_ids.len() - 1)])
        } else {
            None
        };
        self.trigger_economic_weather(season, kind, nation_id, report)
    }

    pub fn nation_coefficient_rows_for(&self, through_season: u16) -> Vec<NationCoefficientRow> {
        let mut rows: Vec<NationCoefficientRow> = self
            .world
            .nations
            .iter()
            .map(|nation| {
                let state = self
                    .nation_dynamics
                    .get(&nation.id)
                    .cloned()
                    .unwrap_or_else(|| NationDynamicsState {
                        baseline_reputation: nation.reputation,
                        baseline_regen_quality: nation.regen_quality.max(1),
                        broadcast_multiplier_bp: default_broadcast_multiplier_bp(),
                        rank: 1,
                        previous_rank: 1,
                    });
                let rank = state.rank.max(1);
                let previous_rank = state.previous_rank.max(1);
                let trend = if rank < previous_rank {
                    1
                } else if rank > previous_rank {
                    -1
                } else {
                    0
                };
                let last_season_points = self
                    .nation_coefficients
                    .iter()
                    .find(|record| record.season == through_season && record.nation_id == nation.id)
                    .map_or(0.0, |record| record.points);
                NationCoefficientRow {
                    nation_id: nation.id,
                    nation_name: nation.name.clone(),
                    rank,
                    previous_rank,
                    trend,
                    five_year_points: self
                        .rolling_nation_coefficient_total(nation.id, through_season),
                    last_season_points,
                    reputation: nation.reputation,
                    baseline_reputation: state.baseline_reputation,
                    regen_quality: nation.regen_quality.max(1),
                    baseline_regen_quality: state.baseline_regen_quality.max(1),
                    broadcast_multiplier: self.nation_broadcast_multiplier(nation.id),
                }
            })
            .collect();
        rows.sort_by(|first, second| {
            first
                .rank
                .cmp(&second.rank)
                .then_with(|| first.nation_id.cmp(&second.nation_id))
        });
        rows
    }

    pub fn nation_coefficient_rows(&self) -> Vec<NationCoefficientRow> {
        let through = self
            .nation_coefficients
            .iter()
            .map(|record| record.season)
            .max()
            .unwrap_or_else(|| self.season_start_year.saturating_sub(1));
        self.nation_coefficient_rows_for(through)
    }
}

/// Gentle multiplier linking a nation's dynamic regen quality to annual youth
/// intake quality. Neutral at the baseline, bounded to ±12% at the ±12-point
/// reputation/regen clamp.
pub fn nation_regen_quality_multiplier(regen_quality: u8, baseline_regen_quality: u8) -> f64 {
    let delta = i16::from(regen_quality.max(1)) - i16::from(baseline_regen_quality.max(1));
    1.0 + f64::from(delta.clamp(-MAX_NATION_DYNAMIC_SHIFT, MAX_NATION_DYNAMIC_SHIFT)) * 0.01
}

/// Pure coefficient calculator so tests and the UI can explain the numbers.
pub fn compute_nation_coefficients(game: &Game, season: u16) -> Vec<NationCoefficientHistory> {
    let mut totals: BTreeMap<NationId, f64> = game
        .world
        .nations
        .iter()
        .map(|nation| (nation.id, 0.0))
        .collect();
    let Some(cup) = game
        .cups
        .continental
        .as_ref()
        .filter(|cup| cup.season_start_year == season)
    else {
        return totals
            .into_iter()
            .map(|(nation_id, points)| NationCoefficientHistory {
                season,
                nation_id,
                points,
            })
            .collect();
    };
    let fixtures: HashMap<u32, &crate::Fixture> = game
        .world
        .fixtures
        .iter()
        .filter(|fixture| fixture.season_start_year == season)
        .map(|fixture| (fixture.id, fixture))
        .collect();
    let club_nation: HashMap<ClubId, NationId> = game
        .world
        .clubs
        .iter()
        .map(|club| (club.id, club.nation_id))
        .collect();

    for group in &cup.groups {
        for fixture_id in &group.fixture_ids {
            let Some(fixture) = fixtures.get(fixture_id) else {
                continue;
            };
            if fixture.competition != FixtureCompetition::ContinentalCup {
                continue;
            }
            let Some(result) = fixture.result else {
                continue;
            };
            let (Some(home_nation), Some(away_nation)) = (
                club_nation.get(&fixture.home_club_id).copied(),
                club_nation.get(&fixture.away_club_id).copied(),
            ) else {
                continue;
            };
            if result.home_goals > result.away_goals {
                *totals.entry(home_nation).or_default() += NATION_COEFFICIENT_GROUP_WIN;
            } else if result.home_goals < result.away_goals {
                *totals.entry(away_nation).or_default() += NATION_COEFFICIENT_GROUP_WIN;
            } else {
                *totals.entry(home_nation).or_default() += NATION_COEFFICIENT_GROUP_DRAW;
                *totals.entry(away_nation).or_default() += NATION_COEFFICIENT_GROUP_DRAW;
            }
        }
    }

    let mut knockout_qualified: BTreeSet<ClubId> = BTreeSet::new();
    let mut semi_finalists: BTreeSet<ClubId> = BTreeSet::new();
    for round in &cup.knockout {
        for fixture_id in &round.fixture_ids {
            let Some(fixture) = fixtures.get(fixture_id) else {
                continue;
            };
            if fixture.result.is_none() {
                continue;
            }
            for club_id in [fixture.home_club_id, fixture.away_club_id] {
                knockout_qualified.insert(club_id);
                if matches!(
                    round.stage,
                    crate::CupStage::SemiFinal | crate::CupStage::Final
                ) {
                    semi_finalists.insert(club_id);
                }
            }
        }
    }
    if let Some(winner) = cup.winner {
        knockout_qualified.insert(winner);
        semi_finalists.insert(winner);
    }
    for club_id in knockout_qualified {
        if let Some(nation_id) = club_nation.get(&club_id).copied() {
            *totals.entry(nation_id).or_default() += NATION_COEFFICIENT_KNOCKOUT_QUALIFICATION;
        }
    }
    for club_id in semi_finalists {
        if let Some(nation_id) = club_nation.get(&club_id).copied() {
            *totals.entry(nation_id).or_default() += NATION_COEFFICIENT_SEMI_FINAL;
        }
    }
    if let Some(winner) = cup.winner {
        if let Some(nation_id) = club_nation.get(&winner).copied() {
            *totals.entry(nation_id).or_default() += NATION_COEFFICIENT_CHAMPION;
        }
    }
    totals
        .into_iter()
        .map(|(nation_id, total)| NationCoefficientHistory {
            season,
            nation_id,
            points: total / NATION_COEFFICIENT_ENTRANTS_DIVISOR,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GameDate, NewGameConfig};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn continental_cup_group_and_knockout_results_feed_coefficients() {
        let mut game = game();
        let season = game.season_start_year;
        let user_nation = game.user_club().nation_id;
        let cup = game.cups.continental.as_ref().expect("continental cup");
        let mut group_fixture_ids = Vec::new();
        for group in &cup.groups {
            for fixture_id in &group.fixture_ids {
                group_fixture_ids.push(*fixture_id);
            }
        }
        // Every group fixture is a home win, then a club from the user's nation
        // wins the tournament as champion.
        let club_nation: HashMap<ClubId, NationId> = game
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.nation_id))
            .collect();
        let mut home_winner_nation = None;
        for fixture_id in &group_fixture_ids {
            if let Some(fixture) = game
                .world
                .fixtures
                .iter_mut()
                .find(|fixture| fixture.id == *fixture_id)
            {
                fixture.result = Some(crate::MatchResult {
                    home_goals: 2,
                    away_goals: 0,
                });
                if home_winner_nation.is_none() {
                    home_winner_nation = club_nation.get(&fixture.home_club_id).copied();
                }
            }
        }
        let champion = game
            .world
            .clubs
            .iter()
            .find(|club| club.nation_id == user_nation)
            .map(|club| club.id)
            .expect("user nation club");
        let runner = game
            .world
            .clubs
            .iter()
            .find(|club| club.nation_id != user_nation)
            .map(|club| club.id)
            .expect("other nation club");
        // Seed a synthetic final with a decisive result.
        let final_id = game
            .world
            .fixtures
            .iter()
            .map(|fixture| fixture.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        game.world.fixtures.push(crate::Fixture {
            id: final_id,
            league_id: 1,
            season_start_year: season,
            matchday: 15,
            date: GameDate::new(season + 1, 4, 1).expect("date"),
            home_club_id: champion,
            away_club_id: runner,
            result: Some(crate::MatchResult {
                home_goals: 1,
                away_goals: 0,
            }),
            competition: FixtureCompetition::ContinentalCup,
            cup_id: Some(crate::cup::CONTINENTAL_CUP_ID),
            stage: Some(crate::CupStage::Final),
        });
        if let Some(cup) = game.cups.continental.as_mut() {
            cup.winner = Some(champion);
            cup.runner_up = Some(runner);
            if let Some(final_round) = cup.knockout.last_mut() {
                final_round.fixture_ids = vec![final_id];
            }
        }
        let rows = game.compute_nation_coefficients_for_season(season);
        assert_eq!(rows.len(), 3);
        let user_points = rows
            .iter()
            .find(|row| row.nation_id == user_nation)
            .expect("nation row")
            .points;
        assert!(user_points > 0.0);
        // Champion nation gets at least champion bonus / 4.
        assert!(user_points >= NATION_COEFFICIENT_CHAMPION / 4.0);
        let _ = home_winner_nation;
        assert!(rows
            .iter()
            .all(|row| row.points.is_finite() && row.points >= 0.0));
    }

    #[test]
    fn rolling_window_uses_exactly_five_seasons_and_dynamics_stay_bounded() {
        let mut game = game();
        let nations: Vec<NationId> = game.world.nations.iter().map(|nation| nation.id).collect();
        assert_eq!(nations.len(), 3);
        game.ensure_nation_dynamics();
        let baselines: HashMap<NationId, (u8, u8)> = game
            .nation_dynamics
            .iter()
            .map(|(id, state)| {
                (
                    *id,
                    (state.baseline_reputation, state.baseline_regen_quality),
                )
            })
            .collect();
        for offset in 0..30u16 {
            let season = 2025 + offset;
            for (index, nation_id) in nations.iter().enumerate() {
                let points = if index == 0 {
                    20.0 - f64::from(offset % 3)
                } else if index == 1 {
                    12.0
                } else {
                    2.0
                };
                game.nation_coefficients.push(NationCoefficientHistory {
                    season,
                    nation_id: *nation_id,
                    points,
                });
            }
            game.update_nation_dynamics_for_season(season);
        }
        // Rolling total includes exactly five seasons.
        let latest = 2054u16;
        let total = game.rolling_nation_coefficient_total(nations[0], latest);
        let expected: f64 = game
            .nation_coefficients
            .iter()
            .filter(|record| {
                record.nation_id == nations[0]
                    && record.season >= latest - 4
                    && record.season <= latest
            })
            .map(|record| record.points)
            .sum();
        assert!((total - expected).abs() < 1e-9);
        for nation_id in &nations {
            let baseline = baselines.get(nation_id).copied().expect("baseline");
            let nation = game.world.nation(*nation_id).expect("nation");
            let expected_floor = baseline
                .0
                .saturating_sub(MAX_NATION_RELATIVE_OFFSET as u8)
                .max(8);
            let expected_ceiling = baseline
                .0
                .saturating_add(MAX_NATION_RELATIVE_OFFSET as u8)
                .min(20);
            assert!(nation.reputation >= expected_floor);
            assert!(nation.reputation <= expected_ceiling);
            assert!((i16::from(nation.reputation) - i16::from(baseline.0)).abs() <= 3);
            let regen_floor = baseline
                .1
                .saturating_sub(MAX_NATION_RELATIVE_OFFSET as u8)
                .max(8);
            let regen_ceiling = baseline
                .1
                .saturating_add(MAX_NATION_RELATIVE_OFFSET as u8)
                .min(20);
            assert!(nation.regen_quality >= regen_floor);
            assert!(nation.regen_quality <= regen_ceiling);
            assert!((i16::from(nation.regen_quality) - i16::from(baseline.1)).abs() <= 3);
            let bp = game.broadcast_multiplier_bp(*nation_id);
            assert!((MIN_BROADCAST_MULTIPLIER_BP..=MAX_BROADCAST_MULTIPLIER_BP).contains(&bp));
            let multiplier = game.nation_broadcast_multiplier(*nation_id);
            assert!((0.90..=1.12).contains(&multiplier));
        }
        // Extremes actually move under repeated rankings, but remain bounded.
        let top_state = game.nation_dynamics.get(&nations[0]).expect("state");
        let bottom_state = game.nation_dynamics.get(&nations[2]).expect("state");
        assert!(top_state.broadcast_multiplier_bp > 10_000);
        assert!(bottom_state.broadcast_multiplier_bp < 10_000);
    }

    #[test]
    fn close_trailing_nation_stays_within_one_to_two_points_of_baseline() {
        let mut game = game();
        let nations: Vec<NationId> = game.world.nations.iter().map(|nation| nation.id).collect();
        game.ensure_nation_dynamics();
        let baselines: HashMap<NationId, (u8, u8)> = game
            .nation_dynamics
            .iter()
            .map(|(id, state)| {
                (
                    *id,
                    (state.baseline_reputation, state.baseline_regen_quality),
                )
            })
            .collect();
        // Mean is 10.0; the trailing nation sits ~5% below average.
        let close_points = [10.5, 10.0, 9.5];
        for offset in 0..10u16 {
            let season = 2025 + offset;
            for (index, nation_id) in nations.iter().enumerate() {
                game.nation_coefficients.push(NationCoefficientHistory {
                    season,
                    nation_id: *nation_id,
                    points: close_points[index],
                });
            }
            game.update_nation_dynamics_for_season(season);
        }
        let trailing = nations[2];
        let baseline = baselines.get(&trailing).copied().expect("baseline");
        let nation = game.world.nation(trailing).expect("nation");
        let rep_delta = i16::from(nation.reputation) - i16::from(baseline.0);
        let regen_delta = i16::from(nation.regen_quality) - i16::from(baseline.1);
        assert!(
            (-2..=0).contains(&rep_delta),
            "close trailing nation reputation delta {rep_delta}"
        );
        assert!(
            (-2..=0).contains(&regen_delta),
            "close trailing nation regen delta {regen_delta}"
        );
        assert!(nation.reputation >= 8);
        assert!(nation.regen_quality >= 8);
        let target_bp = relative_broadcast_multiplier_bp(-0.05);
        let state = game.nation_dynamics.get(&trailing).expect("state");
        assert_eq!(state.broadcast_multiplier_bp, target_bp);
        let approx = state.broadcast_multiplier_bp as f64 / 10_000.0;
        assert!((approx - 0.97).abs() < 0.005, "broadcast {approx}");
    }

    #[test]
    fn ten_seasons_never_breaks_reputation_floor_or_relative_bounds() {
        let mut game = game();
        let nations: Vec<NationId> = game.world.nations.iter().map(|nation| nation.id).collect();
        game.ensure_nation_dynamics();
        let baselines: HashMap<NationId, (u8, u8)> = game
            .nation_dynamics
            .iter()
            .map(|(id, state)| {
                (
                    *id,
                    (state.baseline_reputation, state.baseline_regen_quality),
                )
            })
            .collect();
        for offset in 0..10u16 {
            let season = 2025 + offset;
            for (index, nation_id) in nations.iter().enumerate() {
                let points = match index {
                    0 => 24.0,
                    1 => 14.0,
                    _ => 1.0,
                };
                game.nation_coefficients.push(NationCoefficientHistory {
                    season,
                    nation_id: *nation_id,
                    points,
                });
            }
            game.update_nation_dynamics_for_season(season);
        }
        for nation_id in &nations {
            let baseline = baselines.get(nation_id).copied().expect("baseline");
            let nation = game.world.nation(*nation_id).expect("nation");
            assert!(nation.reputation >= 8, "reputation {}", nation.reputation);
            assert!(nation.regen_quality >= 8, "regen {}", nation.regen_quality);
            assert!(
                (i16::from(nation.reputation) - i16::from(baseline.0)).abs() <= 3,
                "reputation drift"
            );
            assert!(
                (i16::from(nation.regen_quality) - i16::from(baseline.1)).abs() <= 3,
                "regen drift"
            );
            assert!((MIN_BROADCAST_MULTIPLIER_BP..=MAX_BROADCAST_MULTIPLIER_BP)
                .contains(&game.broadcast_multiplier_bp(*nation_id)));
        }
    }

    #[test]
    fn economic_weather_has_two_season_duration_and_four_season_cooldown() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        let nation_id = game.world.nations[0].id;
        assert!(game.trigger_economic_weather(
            2025,
            WorldEventKind::BroadcastBoom,
            Some(nation_id),
            &mut report
        ));
        assert!(game.active_economic_weather_for(2025).is_some());
        assert!(game.active_economic_weather_for(2026).is_some());
        assert!(game.active_economic_weather_for(2027).is_none());
        assert!((game.broadcast_weather_multiplier(nation_id, 2025) - 1.12).abs() < 1e-9);
        assert!(!game.trigger_economic_weather(
            2026,
            WorldEventKind::TransferCreditCrunch,
            None,
            &mut report
        ));
        assert!(!game.trigger_economic_weather(
            2027,
            WorldEventKind::TransferCreditCrunch,
            None,
            &mut report
        ));
        assert!(game.economic_weather_on_cooldown(2030));
        assert!(!game.economic_weather_on_cooldown(2031));
        assert!(game.trigger_economic_weather(
            2031,
            WorldEventKind::TransferCreditCrunch,
            None,
            &mut report
        ));
        assert!((game.transfer_budget_multiplier(nation_id, 2031) - 0.85).abs() < 1e-9);
        assert!((game.transfer_budget_multiplier(nation_id, 2032) - 0.85).abs() < 1e-9);
        assert!((game.transfer_budget_multiplier(nation_id, 2033) - 1.0).abs() < 1e-9);
        assert_eq!(
            game.world_event_history
                .iter()
                .filter(|record| record.kind.is_economic_weather())
                .count(),
            2
        );
    }
}
