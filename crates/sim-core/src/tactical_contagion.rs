//! Annual tactical evolution around league winners.
//!
//! After each season, Tier 1 league champions (plus a continental winner from
//! the same division) seed a small amount of tactical drift. A couple of
//! ambitious AI clubs copy the winning preset while one or two rivals pivot to
//! a natural counter. Shifts are capped so a division never collapses into one
//! style: no preset may exceed 40% of its clubs, and approaching that ceiling
//! forces the next shift to be a counter-adapter.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::career::{DayReport, Game};
use crate::identity::{ClubIdentity, IdentityPreset};
use crate::inbox::{InboxEntity, InboxKind};
use crate::rng::SplitMix64;
use crate::stats::LeagueTable;
use crate::{ClubId, LeagueId};

/// Maximum share of one division any single modelled preset may hold.
pub const PRESET_DIVERSITY_CEILING_PERCENT: u32 = 40;
/// Hard cap on the number of clubs a single Tier 1 division shifts per summer.
pub const MAX_SHIFTS_PER_LEAGUE_PER_SUMMER: usize = 3;

/// Snapshot of a division's tactical meta at the end of a season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueMetaSnapshot {
    /// The season_start_year that just finished.
    pub season: u16,
    pub league_id: LeagueId,
    pub champion_club_id: ClubId,
    pub champion_preset: IdentityPreset,
    pub preset_counts: BTreeMap<IdentityPreset, u32>,
}

/// Why a club changed its identity during the summer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TacticalShiftKind {
    Copycat,
    CounterAdapter,
}

impl TacticalShiftKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Copycat => "copycat",
            Self::CounterAdapter => "counter_adapter",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Copycat => "Copycat",
            Self::CounterAdapter => "Counter-Adapter",
        }
    }
}

/// One summer identity change, kept for the trend note and UI landscape card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueTacticalShift {
    /// The season_start_year the shift applies to (the summer's new season).
    pub season: u16,
    pub league_id: LeagueId,
    pub club_id: ClubId,
    pub from_preset: IdentityPreset,
    pub to_preset: IdentityPreset,
    pub dominant_preset: IdentityPreset,
    pub kind: TacticalShiftKind,
}

/// Natural counter styles for a dominant preset.
pub fn counter_presets_for(preset: IdentityPreset) -> &'static [IdentityPreset] {
    match preset {
        IdentityPreset::VerticalGegenpress | IdentityPreset::RelentlessAttack => &[
            IdentityPreset::AbsorbAndAmbush,
            IdentityPreset::PragmaticGrind,
        ],
        IdentityPreset::ControlledPossession | IdentityPreset::FullPitchDomination => &[
            IdentityPreset::VerticalGegenpress,
            IdentityPreset::AbsorbAndAmbush,
        ],
        IdentityPreset::AbsorbAndAmbush | IdentityPreset::PragmaticGrind => &[
            IdentityPreset::FullPitchDomination,
            IdentityPreset::ControlledPossession,
        ],
        IdentityPreset::Custom => &[
            IdentityPreset::PragmaticGrind,
            IdentityPreset::AbsorbAndAmbush,
        ],
    }
}

fn empty_preset_counts() -> BTreeMap<IdentityPreset, u32> {
    let mut counts = BTreeMap::new();
    for preset in IdentityPreset::ALL {
        counts.insert(preset, 0);
    }
    counts.insert(IdentityPreset::Custom, 0);
    counts
}

fn dominant_preset_for(
    snapshot: &LeagueMetaSnapshot,
    continental: Option<(LeagueId, IdentityPreset)>,
) -> IdentityPreset {
    let mut weights: BTreeMap<IdentityPreset, u32> = BTreeMap::new();
    if snapshot.champion_preset != IdentityPreset::Custom {
        *weights.entry(snapshot.champion_preset).or_insert(0) += 2;
    }
    if let Some((league_id, preset)) = continental {
        if league_id == snapshot.league_id && preset != IdentityPreset::Custom {
            *weights.entry(preset).or_insert(0) += 1;
        }
    }
    let mut best: Option<(IdentityPreset, u32, u32)> = None;
    for preset in IdentityPreset::ALL {
        let weight = weights.get(&preset).copied().unwrap_or(0);
        let count = snapshot.preset_counts.get(&preset).copied().unwrap_or(0);
        if weight == 0 && best.is_some() {
            continue;
        }
        let take = match best {
            None => true,
            Some((_, best_weight, best_count)) => {
                weight > best_weight || (weight == best_weight && count > best_count)
            }
        };
        if take {
            best = Some((preset, weight, count));
        }
    }
    if let Some((preset, weight, _)) = best {
        if weight > 0 {
            return preset;
        }
    }
    // Fallback for a Custom champion with no modelled continental signal: use
    // the division's most common modelled style.
    IdentityPreset::ALL
        .into_iter()
        .max_by_key(|preset| {
            (
                snapshot.preset_counts.get(preset).copied().unwrap_or(0),
                std::cmp::Reverse(*preset),
            )
        })
        .unwrap_or(IdentityPreset::PragmaticGrind)
}

fn preset_count(counts: &BTreeMap<IdentityPreset, u32>, preset: IdentityPreset) -> u32 {
    counts.get(&preset).copied().unwrap_or(0)
}

#[allow(clippy::too_many_arguments)]
fn shift_club(
    game: &mut Game,
    club_id: ClubId,
    target: IdentityPreset,
    dominant: IdentityPreset,
    kind: TacticalShiftKind,
    season: u16,
    league_id: LeagueId,
    counts: &mut BTreeMap<IdentityPreset, u32>,
    shifts: &mut Vec<LeagueTacticalShift>,
) {
    if target == IdentityPreset::Custom {
        return;
    }
    let Some(club) = game.world.clubs.iter_mut().find(|club| club.id == club_id) else {
        return;
    };
    let current = club.identity.clone().unwrap_or_default();
    let from = current.preset;
    if from == target {
        return;
    }
    let squad_ethos = current.squad_ethos;
    club.identity = Some(ClubIdentity::from_preset(target, squad_ethos));
    if let Some(count) = counts.get_mut(&from) {
        *count = count.saturating_sub(1);
    }
    *counts.entry(target).or_insert(0) += 1;
    if let Some(manager) = game
        .ai_managers
        .iter_mut()
        .find(|manager| manager.club_id == Some(club_id))
    {
        // Hiring preferences follow the new blueprint: candidates matching the
        // club identity already receive the hiring bonus, and the incumbent
        // manager now prefers the same style.
        manager.preferred_identity = target;
    }
    shifts.push(LeagueTacticalShift {
        season,
        league_id,
        club_id,
        from_preset: from,
        to_preset: target,
        dominant_preset: dominant,
        kind,
    });
}

#[derive(Debug, Clone)]
struct MetaClub {
    club_id: ClubId,
    position: u16,
    preset: IdentityPreset,
}

fn league_meta_clubs(game: &Game, league_id: LeagueId, table: &LeagueTable) -> Vec<MetaClub> {
    let positions: BTreeMap<ClubId, u16> = table
        .rows
        .iter()
        .map(|row| (row.club_id, row.position))
        .collect();
    let mut clubs: Vec<MetaClub> = game
        .world
        .clubs
        .iter()
        .filter(|club| club.league_id == league_id)
        .map(|club| MetaClub {
            club_id: club.id,
            position: positions.get(&club.id).copied().unwrap_or(20),
            preset: game.club_identity(club.id).preset,
        })
        .collect();
    clubs.sort_by_key(|club| (club.position, club.club_id));
    clubs
}

fn snapshot_for(
    game: &Game,
    league_id: LeagueId,
    season: u16,
    table: &LeagueTable,
) -> Option<LeagueMetaSnapshot> {
    let champion = table.rows.iter().min_by_key(|row| row.position)?;
    let champion_club_id = champion.club_id;
    let champion_preset = game.club_identity(champion_club_id).preset;
    let mut preset_counts = empty_preset_counts();
    for club in game
        .world
        .clubs
        .iter()
        .filter(|club| club.league_id == league_id)
    {
        let preset = game.club_identity(club.id).preset;
        *preset_counts.entry(preset).or_insert(0) += 1;
    }
    Some(LeagueMetaSnapshot {
        season,
        league_id,
        champion_club_id,
        champion_preset,
        preset_counts,
    })
}

fn copycat_candidates(
    clubs: &[MetaClub],
    dominant: IdentityPreset,
    user_club_id: ClubId,
    counts: &BTreeMap<IdentityPreset, u32>,
    ceiling: u32,
    rng: &mut SplitMix64,
) -> Vec<MetaClub> {
    if dominant == IdentityPreset::Custom || preset_count(counts, dominant) >= ceiling {
        return Vec::new();
    }
    let pick = |range: std::ops::RangeInclusive<u16>| -> Vec<MetaClub> {
        clubs
            .iter()
            .filter(|club| {
                club.club_id != user_club_id
                    && range.contains(&club.position)
                    && club.preset != dominant
            })
            .cloned()
            .collect()
    };
    let mut candidates = pick(4..=13);
    if candidates.is_empty() {
        candidates = pick(2..=18);
    }
    let mut keyed: Vec<(u16, u64, ClubId, MetaClub)> = candidates
        .into_iter()
        .map(|club| {
            let centre_distance = club.position.abs_diff(8);
            let roll = rng.next_u64();
            (centre_distance, roll, club.club_id, club)
        })
        .collect();
    keyed.sort_by_key(|(distance, roll, club_id, _)| (*distance, *roll, *club_id));
    keyed.into_iter().map(|(_, _, _, club)| club).collect()
}

fn counter_candidates(
    clubs: &[MetaClub],
    champion_club_id: ClubId,
    user_club_id: ClubId,
    rng: &mut SplitMix64,
) -> Vec<MetaClub> {
    let mut keyed: Vec<(u16, u64, ClubId, MetaClub)> = clubs
        .iter()
        .filter(|club| {
            club.club_id != user_club_id
                && club.club_id != champion_club_id
                && ((2..=8).contains(&club.position)
                    || matches!(
                        club.preset,
                        IdentityPreset::PragmaticGrind | IdentityPreset::AbsorbAndAmbush
                    ))
        })
        .cloned()
        .map(|club| {
            let rival_bucket = if (2..=6).contains(&club.position) {
                club.position
            } else {
                20 + club.position
            };
            let roll = rng.next_u64();
            (rival_bucket, roll, club.club_id, club)
        })
        .collect();
    keyed.sort_by_key(|(bucket, roll, club_id, _)| (*bucket, *roll, *club_id));
    keyed.into_iter().map(|(_, _, _, club)| club).collect()
}

fn choose_counter_target(
    counter_presets: &[IdentityPreset],
    current: IdentityPreset,
    counts: &BTreeMap<IdentityPreset, u32>,
    ceiling: u32,
    rng: &mut SplitMix64,
) -> Option<IdentityPreset> {
    let mut options: Vec<(u32, u64, IdentityPreset)> = counter_presets
        .iter()
        .copied()
        .filter(|preset| *preset != current)
        .filter(|preset| preset_count(counts, *preset) < ceiling)
        .map(|preset| (preset_count(counts, preset), rng.next_u64(), preset))
        .collect();
    options.sort_by_key(|(count, roll, preset)| (*count, *roll, *preset));
    options.first().map(|(_, _, preset)| *preset)
}

impl Game {
    /// Current identity-preset counts for one division.
    pub fn current_preset_counts(&self, league_id: LeagueId) -> BTreeMap<IdentityPreset, u32> {
        let mut counts = empty_preset_counts();
        for club in self
            .world
            .clubs
            .iter()
            .filter(|club| club.league_id == league_id)
        {
            let preset = self.club_identity(club.id).preset;
            *counts.entry(preset).or_insert(0) += 1;
        }
        counts
    }

    /// Snapshot the finished season's Tier 1 tactical meta before summer moves.
    pub(crate) fn record_league_meta_snapshots(
        &mut self,
        old_tables: &BTreeMap<LeagueId, LeagueTable>,
        finished_season: u16,
    ) {
        let mut tier1_leagues: Vec<LeagueId> = self
            .world
            .leagues
            .iter()
            .filter(|league| league.tier == 1)
            .map(|league| league.id)
            .collect();
        tier1_leagues.sort_unstable();
        for league_id in tier1_leagues {
            if self.league_meta_history.iter().any(|snapshot| {
                snapshot.season == finished_season && snapshot.league_id == league_id
            }) {
                continue;
            }
            let Some(table) = old_tables.get(&league_id) else {
                continue;
            };
            if let Some(snapshot) = snapshot_for(self, league_id, finished_season, table) {
                self.league_meta_history.push(snapshot);
            }
        }
        self.league_meta_history
            .sort_by_key(|snapshot| (snapshot.season, snapshot.league_id));
    }

    /// Run the summer copycat/counter-adapter drift for every Tier 1 league.
    ///
    /// `finished_season` is the season_start_year that just ended; recorded
    /// shifts carry the new season_start_year so the inbox note and UI can show
    /// this summer's changes.
    pub(crate) fn run_tactical_contagion(
        &mut self,
        old_tables: &BTreeMap<LeagueId, LeagueTable>,
        finished_season: u16,
        _report: &mut DayReport,
    ) {
        self.league_tactical_shifts.clear();
        self.record_league_meta_snapshots(old_tables, finished_season);
        let new_season = finished_season.saturating_add(1);
        let continental = self
            .cups
            .continental
            .as_ref()
            .filter(|cup| cup.season_start_year == finished_season)
            .and_then(|cup| cup.winner)
            .and_then(|winner_id| {
                let club = self.world.club(winner_id)?;
                Some((club.league_id, self.club_identity(winner_id).preset))
            });

        let mut tier1_leagues: Vec<LeagueId> = self
            .world
            .leagues
            .iter()
            .filter(|league| league.tier == 1)
            .map(|league| league.id)
            .collect();
        tier1_leagues.sort_unstable();

        for league_id in tier1_leagues {
            let Some(table) = old_tables.get(&league_id).cloned() else {
                continue;
            };
            let Some(snapshot) = self
                .league_meta_history
                .iter()
                .find(|snapshot| {
                    snapshot.season == finished_season && snapshot.league_id == league_id
                })
                .cloned()
            else {
                continue;
            };
            let dominant = dominant_preset_for(&snapshot, continental);
            // Counts reflect the division as it will start the new season, so
            // promoted clubs cannot push a preset over the ceiling unnoticed.
            let mut counts = self.current_preset_counts(league_id);
            let total_clubs: u32 = counts.values().sum();
            let ceiling = ((total_clubs * PRESET_DIVERSITY_CEILING_PERCENT) / 100).max(1);
            let champion_club_id = snapshot.champion_club_id;
            let clubs = league_meta_clubs(self, league_id, &table);

            let mut rng = SplitMix64::new(
                self.seed
                    ^ (u64::from(finished_season) << 24)
                    ^ (u64::from(league_id) << 8)
                    ^ 0xC0A7_4A6E_1234_5678,
            );
            let shift_budget = 2 + rng.range_usize(0, 1);
            let mut shifts: Vec<LeagueTacticalShift> = Vec::new();
            let mut shifted_clubs: HashSet<ClubId> = HashSet::new();
            let mut remaining_budget = shift_budget;

            // If any preset is already over 40%, spend the budget moving clubs
            // out of the packed style before any copycats are allowed.
            while remaining_budget > 0 {
                let over = counts
                    .iter()
                    .filter(|(preset, _)| **preset != IdentityPreset::Custom)
                    .filter(|(_, count)| **count > ceiling)
                    .max_by_key(|(preset, count)| (**count, std::cmp::Reverse(**preset)))
                    .map(|(preset, _)| *preset);
                let Some(over_preset) = over else {
                    break;
                };
                let mut pool: Vec<(u64, MetaClub)> = clubs
                    .iter()
                    .filter(|club| {
                        club.club_id != self.user_club_id
                            && !shifted_clubs.contains(&club.club_id)
                            && self
                                .world
                                .club(club.club_id)
                                .and_then(|entry| entry.identity.as_ref())
                                .map_or(club.preset, |identity| identity.preset)
                                == over_preset
                    })
                    .cloned()
                    .map(|club| (rng.next_u64(), club))
                    .collect();
                if pool.is_empty() {
                    break;
                }
                pool.sort_by_key(|(roll, club)| (*roll, club.club_id));
                let Some((_, club)) = pool.into_iter().next() else {
                    break;
                };
                let Some(target) = choose_counter_target(
                    counter_presets_for(over_preset),
                    over_preset,
                    &counts,
                    ceiling,
                    &mut rng,
                ) else {
                    break;
                };
                let before = shifts.len();
                shift_club(
                    self,
                    club.club_id,
                    target,
                    dominant,
                    TacticalShiftKind::CounterAdapter,
                    new_season,
                    league_id,
                    &mut counts,
                    &mut shifts,
                );
                if shifts.len() == before {
                    break;
                }
                shifted_clubs.insert(club.club_id);
                remaining_budget = remaining_budget.saturating_sub(1);
            }

            if remaining_budget > 0 {
                let dominant_count = preset_count(&counts, dominant);
                let approaching_ceiling = dominant == IdentityPreset::Custom
                    || dominant_count + 1 >= ceiling
                    || dominant_count >= ceiling;
                let mut copycat_wanted = if rng.range_usize(0, 1) == 0 { 1 } else { 2 };
                copycat_wanted = copycat_wanted.min(remaining_budget.saturating_sub(1));
                if approaching_ceiling {
                    copycat_wanted = 0;
                }
                let mut copycat_done = 0usize;
                if copycat_wanted > 0 {
                    for club in copycat_candidates(
                        &clubs,
                        dominant,
                        self.user_club_id,
                        &counts,
                        ceiling,
                        &mut rng,
                    ) {
                        if copycat_done >= copycat_wanted
                            || remaining_budget == 0
                            || preset_count(&counts, dominant) + 1 >= ceiling
                        {
                            break;
                        }
                        if club.preset == dominant || shifted_clubs.contains(&club.club_id) {
                            continue;
                        }
                        let before = shifts.len();
                        shift_club(
                            self,
                            club.club_id,
                            dominant,
                            dominant,
                            TacticalShiftKind::Copycat,
                            new_season,
                            league_id,
                            &mut counts,
                            &mut shifts,
                        );
                        if shifts.len() > before {
                            shifted_clubs.insert(club.club_id);
                            remaining_budget = remaining_budget.saturating_sub(1);
                            copycat_done += 1;
                        }
                    }
                }

                let forced_counter = copycat_done == 0 && remaining_budget > 0;
                let counter_wanted = if forced_counter {
                    remaining_budget.clamp(1, 2)
                } else {
                    remaining_budget.min(2)
                };
                if counter_wanted > 0 {
                    let counter_options = counter_presets_for(dominant);
                    let mut counter_done = 0usize;
                    for club in
                        counter_candidates(&clubs, champion_club_id, self.user_club_id, &mut rng)
                    {
                        if remaining_budget == 0 || counter_done >= counter_wanted {
                            break;
                        }
                        if shifted_clubs.contains(&club.club_id) {
                            continue;
                        }
                        let current_preset = self
                            .world
                            .club(club.club_id)
                            .and_then(|entry| entry.identity.as_ref())
                            .map_or(club.preset, |identity| identity.preset);
                        let Some(target) = choose_counter_target(
                            counter_options,
                            current_preset,
                            &counts,
                            ceiling,
                            &mut rng,
                        ) else {
                            continue;
                        };
                        let before = shifts.len();
                        shift_club(
                            self,
                            club.club_id,
                            target,
                            dominant,
                            TacticalShiftKind::CounterAdapter,
                            new_season,
                            league_id,
                            &mut counts,
                            &mut shifts,
                        );
                        if shifts.len() == before {
                            continue;
                        }
                        shifted_clubs.insert(club.club_id);
                        counter_done += 1;
                        remaining_budget = remaining_budget.saturating_sub(1);
                    }
                }
            }

            self.league_tactical_shifts.extend(shifts);
        }
    }

    /// Send a pre-season tactical trend note when at least two clubs in the
    /// user's division shifted this summer.
    pub(crate) fn push_tactical_trend_note(&mut self, report: &mut DayReport) {
        let league_id = self.user_league_id();
        let season = self.season_start_year;
        let shifts: Vec<LeagueTacticalShift> = self
            .league_tactical_shifts
            .iter()
            .filter(|shift| shift.league_id == league_id && shift.season == season)
            .cloned()
            .collect();
        if shifts.len() < 2 {
            return;
        }
        let mut targets: BTreeMap<IdentityPreset, u32> = BTreeMap::new();
        for shift in &shifts {
            *targets.entry(shift.to_preset).or_insert(0) += 1;
        }
        let target = targets
            .into_iter()
            .max_by_key(|(preset, count)| (*count, std::cmp::Reverse(*preset)))
            .map(|(preset, _)| preset)
            .unwrap_or(shifts[0].to_preset);
        let dominant = shifts
            .iter()
            .map(|shift| shift.dominant_preset)
            .next()
            .unwrap_or(IdentityPreset::PragmaticGrind);
        let counter_count = shifts
            .iter()
            .filter(|shift| shift.kind == TacticalShiftKind::CounterAdapter)
            .count();
        let copycat_count = shifts.len().saturating_sub(counter_count);
        let league_name = self.user_league().name.clone();
        let count_word = match shifts.len() {
            2 => "Two".to_string(),
            3 => "Three".to_string(),
            4 => "Four".to_string(),
            other => other.to_string(),
        };
        let counter_phrase = match dominant {
            IdentityPreset::VerticalGegenpress | IdentityPreset::RelentlessAttack => {
                "high-pressing sides"
            }
            IdentityPreset::ControlledPossession | IdentityPreset::FullPitchDomination => {
                "possession-heavy sides"
            }
            IdentityPreset::AbsorbAndAmbush | IdentityPreset::PragmaticGrind => {
                "deep, counter-attacking sides"
            }
            IdentityPreset::Custom => "the dominant style",
        };
        let first = if counter_count >= copycat_count {
            format!(
                "Tactical Trend: {count_word} {league_name} clubs adopted {} this summer to counter {counter_phrase}.",
                target.label()
            )
        } else {
            format!(
                "Tactical Trend: {count_word} {league_name} clubs copied {} this summer after the title-winning blueprint.",
                dominant.label()
            )
        };
        let second = format!(
            "Expect more {} matchups and a fresher answer to {} in the season ahead.",
            target.label(),
            dominant.label()
        );
        let entities: Vec<InboxEntity> = shifts
            .iter()
            .filter_map(|shift| {
                let club = self.world.club(shift.club_id)?;
                Some(InboxEntity::club(club.id, club.name.clone()))
            })
            .collect();
        self.push_inbox(
            report,
            InboxKind::TacticalTrend,
            format!("Tactical Trend — {league_name}"),
            vec![first, second],
            entities,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::DayReport;
    use crate::identity::SquadEthos;
    use crate::inbox::InboxKind;
    use crate::{Game, NewGameConfig};

    fn set_preset(game: &mut Game, club_id: ClubId, preset: IdentityPreset) {
        game.set_club_identity(
            club_id,
            ClubIdentity::from_preset(preset, SquadEthos::BalancedCore),
        )
        .expect("set identity");
        if let Some(manager) = game
            .ai_managers
            .iter_mut()
            .find(|manager| manager.club_id == Some(club_id))
        {
            manager.preferred_identity = preset;
        }
    }

    fn arrange_league(
        game: &mut Game,
        league_id: LeagueId,
        champion_club_id: ClubId,
        presets: &[IdentityPreset],
    ) {
        let table = game
            .tables
            .get_mut(&league_id)
            .expect("league table exists");
        for row in &mut table.rows {
            row.points = if row.club_id == champion_club_id {
                90
            } else {
                0
            };
        }
        table.sort();
        assert_eq!(table.rows[0].club_id, champion_club_id);
        let row_clubs: Vec<ClubId> = table.rows.iter().map(|row| row.club_id).collect();
        for (index, club_id) in row_clubs.into_iter().enumerate() {
            set_preset(game, club_id, presets[index]);
        }
    }

    fn tier1_league_for_user(game: &Game) -> LeagueId {
        let league = game.user_league();
        assert_eq!(league.tier, 1);
        league.id
    }

    fn assert_diversity_ceiling(game: &Game, league_id: LeagueId) {
        let counts = game.current_preset_counts(league_id);
        let ceiling =
            ((counts.values().sum::<u32>() * PRESET_DIVERSITY_CEILING_PERCENT) / 100).max(1);
        for (preset, count) in counts {
            assert!(
                count <= ceiling,
                "{preset:?} has {count}/{ceiling} clubs in league {league_id}"
            );
        }
    }

    #[test]
    fn summer_drift_produces_copycats_and_counter_adapters_deterministically() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let league_id = tier1_league_for_user(&game);
        let user_club_id = game.user_club_id;
        let table = game.tables.get(&league_id).expect("table").clone();
        let champion = table
            .rows
            .iter()
            .find(|row| row.club_id != user_club_id)
            .expect("AI club")
            .club_id;
        let mut presets = vec![IdentityPreset::PragmaticGrind; 20];
        presets[0] = IdentityPreset::VerticalGegenpress;
        for preset in presets.iter_mut().skip(1).take(4) {
            *preset = IdentityPreset::VerticalGegenpress;
        }
        for preset in presets.iter_mut().skip(5).take(5) {
            *preset = IdentityPreset::PragmaticGrind;
        }
        for preset in presets.iter_mut().skip(10).take(4) {
            *preset = IdentityPreset::ControlledPossession;
        }
        for preset in presets.iter_mut().skip(14).take(3) {
            *preset = IdentityPreset::AbsorbAndAmbush;
        }
        for preset in presets.iter_mut().skip(17).take(3) {
            *preset = IdentityPreset::RelentlessAttack;
        }
        arrange_league(&mut game, league_id, champion, &presets);

        let old_tables = game.tables.clone();
        let before_counts = game.current_preset_counts(league_id);
        let mut report = DayReport::new(game.date, game.date);
        let mut twin = game.clone();
        let mut twin_report = DayReport::new(twin.date, twin.date);

        game.run_tactical_contagion(&old_tables, 2025, &mut report);
        twin.run_tactical_contagion(&old_tables, 2025, &mut twin_report);
        assert_eq!(game.league_meta_history, twin.league_meta_history);
        assert_eq!(game.league_tactical_shifts, twin.league_tactical_shifts);

        let snapshot = game
            .league_meta_history
            .iter()
            .find(|snapshot| snapshot.league_id == league_id)
            .expect("snapshot");
        assert_eq!(snapshot.season, 2025);
        assert_eq!(snapshot.champion_club_id, champion);
        assert_eq!(snapshot.champion_preset, IdentityPreset::VerticalGegenpress);
        assert_eq!(snapshot.preset_counts, before_counts);

        let shifts: Vec<&LeagueTacticalShift> = game
            .league_tactical_shifts
            .iter()
            .filter(|shift| shift.league_id == league_id)
            .collect();
        assert!(
            (2..=MAX_SHIFTS_PER_LEAGUE_PER_SUMMER).contains(&shifts.len()),
            "shift count {}",
            shifts.len()
        );
        let copycats: Vec<&&LeagueTacticalShift> = shifts
            .iter()
            .filter(|shift| shift.kind == TacticalShiftKind::Copycat)
            .collect();
        let counters: Vec<&&LeagueTacticalShift> = shifts
            .iter()
            .filter(|shift| shift.kind == TacticalShiftKind::CounterAdapter)
            .collect();
        assert!(
            (1..=2).contains(&copycats.len()),
            "copycats {}",
            copycats.len()
        );
        assert!(
            (1..=2).contains(&counters.len()),
            "counters {}",
            counters.len()
        );
        for shift in &copycats {
            assert_eq!(shift.to_preset, IdentityPreset::VerticalGegenpress);
            assert_eq!(shift.dominant_preset, IdentityPreset::VerticalGegenpress);
            assert_eq!(shift.season, 2026);
            assert_ne!(shift.club_id, user_club_id);
            let manager = game
                .ai_manager_for_club(shift.club_id)
                .expect("shifted club has a manager");
            assert_eq!(manager.preferred_identity, shift.to_preset);
        }
        let natural_counters = counter_presets_for(IdentityPreset::VerticalGegenpress);
        for shift in &counters {
            assert!(natural_counters.contains(&shift.to_preset));
            assert_eq!(shift.dominant_preset, IdentityPreset::VerticalGegenpress);
            assert_ne!(shift.club_id, user_club_id);
        }
        let mut shifted_ids: Vec<ClubId> = shifts.iter().map(|shift| shift.club_id).collect();
        shifted_ids.sort_unstable();
        shifted_ids.dedup();
        assert_eq!(shifted_ids.len(), shifts.len(), "clubs shifted twice");
        assert_diversity_ceiling(&game, league_id);

        // Pre-season inbox note fires only when at least two clubs shifted in
        // the user's division, with a two-line summary.
        game.season_start_year = 2026;
        game.world.season_start_year = 2026;
        game.push_tactical_trend_note(&mut report);
        let note = report
            .new_inbox
            .iter()
            .find(|item| item.kind == InboxKind::TacticalTrend)
            .expect("tactical trend note");
        assert_eq!(note.body.len(), 2);
        assert!(note.headline.contains("Tactical Trend"));
        assert!(note.body[0].contains("Tactical Trend"));
    }

    #[test]
    fn diversity_guardrail_forces_counter_adapters_and_caps_at_forty_percent() {
        for dominant_count in [7usize, 8usize] {
            let mut game = Game::new(NewGameConfig::default()).expect("new game");
            let league_id = tier1_league_for_user(&game);
            let user_club_id = game.user_club_id;
            let table = game.tables.get(&league_id).expect("table").clone();
            let champion = table
                .rows
                .iter()
                .find(|row| row.club_id != user_club_id)
                .expect("AI club")
                .club_id;
            let mut presets = Vec::with_capacity(20);
            for index in 0..20 {
                presets.push(match index {
                    i if i < dominant_count => IdentityPreset::VerticalGegenpress,
                    0..=0 => IdentityPreset::VerticalGegenpress,
                    i if i < dominant_count + 4 => IdentityPreset::PragmaticGrind,
                    i if i < dominant_count + 7 => IdentityPreset::ControlledPossession,
                    i if i < dominant_count + 10 => IdentityPreset::AbsorbAndAmbush,
                    _ => IdentityPreset::RelentlessAttack,
                });
            }
            presets.truncate(20);
            arrange_league(&mut game, league_id, champion, &presets);

            let before_counts = game.current_preset_counts(league_id);
            assert_eq!(
                preset_count(&before_counts, IdentityPreset::VerticalGegenpress) as usize,
                dominant_count
            );
            let old_tables = game.tables.clone();
            let mut report = DayReport::new(game.date, game.date);
            game.run_tactical_contagion(&old_tables, 2025, &mut report);

            let shifts: Vec<&LeagueTacticalShift> = game
                .league_tactical_shifts
                .iter()
                .filter(|shift| shift.league_id == league_id)
                .collect();
            assert!(!shifts.is_empty(), "forced counters should still shift");
            assert!(shifts.len() <= MAX_SHIFTS_PER_LEAGUE_PER_SUMMER);
            assert!(shifts
                .iter()
                .all(|shift| shift.kind == TacticalShiftKind::CounterAdapter));
            assert_diversity_ceiling(&game, league_id);
        }
    }

    #[test]
    fn generated_world_starts_inside_the_diversity_ceiling() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        for league in &game.world.leagues {
            assert_diversity_ceiling(&game, league.id);
        }
    }

    #[test]
    fn over_ceiling_divisions_drift_back_below_forty_percent() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let league_id = tier1_league_for_user(&game);
        let user_club_id = game.user_club_id;
        let table = game.tables.get(&league_id).expect("table").clone();
        let champion = table
            .rows
            .iter()
            .find(|row| row.club_id != user_club_id)
            .expect("AI club")
            .club_id;
        let mut presets = vec![IdentityPreset::RelentlessAttack; 13];
        presets.extend([IdentityPreset::PragmaticGrind; 7]);
        arrange_league(&mut game, league_id, champion, &presets);
        assert_eq!(
            preset_count(
                &game.current_preset_counts(league_id),
                IdentityPreset::RelentlessAttack
            ),
            13
        );
        for season in 0..5u16 {
            let old_tables = game.tables.clone();
            let mut report = DayReport::new(game.date, game.date);
            game.run_tactical_contagion(&old_tables, 2025 + season, &mut report);
            let shifts = game
                .league_tactical_shifts
                .iter()
                .filter(|shift| shift.league_id == league_id && shift.season == 2026 + season)
                .count();
            assert!(shifts <= MAX_SHIFTS_PER_LEAGUE_PER_SUMMER);
        }
        assert_diversity_ceiling(&game, league_id);
    }

    #[test]
    fn legacy_save_without_contagion_fields_defaults_to_clean_state() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "league_meta_history",
            "league_tactical_shifts",
            "active_directive",
            "directive_history",
        ] {
            object.remove(key);
        }
        let legacy: Game = serde_json::from_value(value).expect("legacy save parses");
        assert!(legacy.league_meta_history.is_empty());
        assert!(legacy.league_tactical_shifts.is_empty());
        assert!(legacy.active_directive.is_none());
        assert!(legacy.directive_history.is_empty());
        assert_eq!(legacy.current_directive_kind(), None);
        legacy.validate().expect("legacy save remains valid");
    }
}
