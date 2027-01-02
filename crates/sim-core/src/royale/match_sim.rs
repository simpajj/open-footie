//! Bridges Draft Royale squads into the existing match engine.
//!
//! The core match-engine probability math is untouched. Tribe synergies are
//! expressed as match-sheet attribute boosts and tactical instructions before
//! kick-off; In-Form passives are already baked into the card's attributes.
//! Matches are resolved deterministically with the shared `MatchSession` engine
//! and then compressed into short highlight reels for the UI.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::match_engine::{
    simulate_match, Formation, Marking, MatchConfig, MatchError, MatchEvent, MatchPlayer,
    MatchReport, MatchTeam, Mentality, PassingStyle, Pressing, Tactics, TeamSide,
};
use crate::PlayerId;

use super::cards::CardInstance;
use super::config::{
    tribe_rule, tribe_synergy_level, Tribe, HIGHLIGHT_MAX_EVENT_MS, HIGHLIGHT_MIN_EVENT_MS,
    HIGHLIGHT_TARGET_MS, MAX_HIGHLIGHT_SAVES, SAVE_HIGHLIGHT_MIN_XG,
};

/// Compressed reel event kinds shown in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HighlightKind {
    Goal,
    Woodwork,
    Save,
    YellowCard,
    RedCard,
    FullTime,
}

impl HighlightKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Goal => "GOAL!",
            Self::Woodwork => "WOODWORK!",
            Self::Save => "BIG SAVE!",
            Self::YellowCard => "YELLOW CARD",
            Self::RedCard => "RED CARD",
            Self::FullTime => "FULL TIME",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HighlightEvent {
    pub minute: u8,
    pub kind: HighlightKind,
    pub side: Option<TeamSide>,
    pub player_name: Option<String>,
    pub detail: String,
    pub home_score: u8,
    pub away_score: u8,
    /// Suggested display time at 1x so a full reel runs ~30–45 seconds.
    pub duration_ms: u32,
}

/// Count starting-XI players per tribe. Only the Starting XI counts for synergy.
pub fn starter_tribe_counts(
    cards: &BTreeMap<u32, CardInstance>,
    starters: &[u32],
) -> BTreeMap<Tribe, usize> {
    let mut counts = BTreeMap::new();
    for id in starters {
        if let Some(card) = cards.get(id) {
            if let Some(tribe) = card.tribe() {
                *counts.entry(tribe).or_insert(0) += 1;
            }
        }
    }
    counts
}

pub fn synergy_entries(counts: &BTreeMap<Tribe, usize>) -> Vec<(Tribe, usize, u8)> {
    Tribe::ALL
        .iter()
        .filter_map(|tribe| {
            let count = counts.get(tribe).copied().unwrap_or(0);
            (count > 0).then(|| (*tribe, count, tribe_synergy_level(count)))
        })
        .collect()
}

pub fn dominant_tribe(counts: &BTreeMap<Tribe, usize>) -> Option<Tribe> {
    counts
        .iter()
        .max_by(|(tribe_a, count_a), (tribe_b, count_b)| {
            count_a.cmp(count_b).then_with(|| tribe_b.cmp(tribe_a)) // prefer earlier Tribe::ALL order on ties
        })
        .map(|(tribe, _)| *tribe)
}

/// Derive tactical instructions from the active Starting XI tribe synergies.
/// This lets the engine's existing pressing/passing/marking axes reflect the
/// tactical identity without modifying any probability formulas.
pub fn tactics_for_synergies(formation: Formation, counts: &BTreeMap<Tribe, usize>) -> Tactics {
    let level = |tribe: Tribe| tribe_synergy_level(counts.get(&tribe).copied().unwrap_or(0));

    let gegen = level(Tribe::Gegenpress) > 0;
    let tiki = level(Tribe::TikiTaka) > 0;
    let counter = level(Tribe::CounterPunchers) > 0;
    let cate = level(Tribe::Catenaccio) > 0;
    let shit = level(Tribe::Shithousers) > 0;
    let wing = level(Tribe::WingPlay) > 0;

    let passing = if tiki && counter {
        if counts.get(&Tribe::TikiTaka).copied().unwrap_or(0)
            >= counts.get(&Tribe::CounterPunchers).copied().unwrap_or(0)
        {
            PassingStyle::Short
        } else {
            PassingStyle::Direct
        }
    } else if tiki {
        PassingStyle::Short
    } else if counter {
        PassingStyle::Direct
    } else {
        PassingStyle::Mixed
    };

    let pressing = if gegen {
        Pressing::High
    } else if cate {
        Pressing::Low
    } else {
        Pressing::Normal
    };

    let mentality = if cate {
        Mentality::Defensive
    } else if wing || gegen {
        Mentality::Attacking
    } else {
        Mentality::Balanced
    };

    let marking = if cate || shit {
        Marking::ManMarking
    } else {
        Marking::Mixed
    };

    Tactics::with_marking(formation, mentality, passing, pressing, marking)
}

/// Build a match-engine team sheet from a Draft Royale squad. Synergy bonuses
/// are applied only to starting-XI players of that tribe and only for this
/// match sheet; the stored card instances are untouched.
pub fn build_match_team(
    club_id: u32,
    name: &str,
    formation: Formation,
    cards: &BTreeMap<u32, CardInstance>,
    starters: &[u32],
    bench: &[u32],
) -> Result<MatchTeam, String> {
    if starters.len() != 11 {
        return Err(format!("{name} needs exactly 11 starters"));
    }
    let counts = starter_tribe_counts(cards, starters);
    let tactics = tactics_for_synergies(formation, &counts);

    let mut players: Vec<MatchPlayer> = Vec::with_capacity(starters.len() + bench.len());
    let mut seen_ids: HashSet<u32> = HashSet::new();

    let mut push_player = |id: u32, is_starter: bool| -> Result<(), String> {
        if !seen_ids.insert(id) {
            return Err(format!("duplicate player id {id} in {name}"));
        }
        let card = cards
            .get(&id)
            .ok_or_else(|| format!("missing player {id} in {name} squad"))?;
        let mut attributes = card.attributes;
        if is_starter {
            if let Some(tribe) = card.tribe() {
                let count = counts.get(&tribe).copied().unwrap_or(0);
                let level = tribe_synergy_level(count);
                if level > 0 {
                    let rule = tribe_rule(tribe);
                    for (attr, amount) in rule.thresholds[usize::from(level - 1)].attr_bonuses {
                        attr.add(&mut attributes, *amount);
                    }
                }
            }
        }
        players.push(MatchPlayer {
            id,
            name: card.display_name(),
            position: card.position,
            secondary_positions: card.secondary_positions().to_vec(),
            attributes,
            form: 10,
            morale: 14,
            fitness: 100,
            injury_proneness: 6,
            traits: Vec::new(),
        });
        Ok(())
    };

    for id in starters {
        push_player(*id, true)?;
    }
    for id in bench {
        push_player(*id, false)?;
    }

    let mut team = MatchTeam::new(
        club_id,
        name.to_string(),
        tactics,
        players,
        starters.to_vec(),
    )
    .map_err(|error| error.to_string())?;

    // Highest-leadership starter wears the armband; the engine's captain hook
    // gives slight pressure resilience without changing core probabilities.
    let captain = starters
        .iter()
        .filter_map(|id| cards.get(id).map(|card| (*id, card)))
        .max_by_key(|(id, card)| (card.attributes.leadership, std::cmp::Reverse(*id)))
        .map(|(id, _)| id);
    team.captain_id = captain;
    Ok(team)
}

pub fn simulate_match_sheet(
    home: &MatchTeam,
    away: &MatchTeam,
    seed: u64,
) -> Result<MatchReport, MatchError> {
    simulate_match(MatchConfig::new(seed, home.clone(), away.clone()))
}

/// Compress a full match report into a highlight reel (goals, woodwork, big
/// saves, cards, full time) with durations targeting ~35 seconds at 1x.
pub fn highlight_reel(
    report: &MatchReport,
    home_team: &MatchTeam,
    away_team: &MatchTeam,
) -> Vec<HighlightEvent> {
    let names: HashMap<PlayerId, String> = home_team
        .players
        .iter()
        .chain(away_team.players.iter())
        .map(|player| (player.id, player.name.clone()))
        .collect();
    let name_of = |id: PlayerId| {
        names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| "Unknown".to_string())
    };

    // Keep only the biggest saves so reels stay snappy.
    let mut save_indices: Vec<(usize, f32)> = Vec::new();
    for (index, event) in report.events.iter().enumerate() {
        if let MatchEvent::Save { xg, .. } = event {
            if *xg >= SAVE_HIGHLIGHT_MIN_XG {
                save_indices.push((index, *xg));
            }
        }
    }
    save_indices.sort_by(|(index_a, xg_a), (index_b, xg_b)| {
        xg_b.partial_cmp(xg_a)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| index_a.cmp(index_b))
    });
    save_indices.truncate(MAX_HIGHLIGHT_SAVES);
    let selected_saves: HashSet<usize> = save_indices.iter().map(|(index, _)| *index).collect();

    let mut highlights: Vec<HighlightEvent> = Vec::new();
    let mut running_home = 0u8;
    let mut running_away = 0u8;
    let mut saw_full_time = false;

    for (index, event) in report.events.iter().enumerate() {
        match event {
            MatchEvent::Goal {
                ctx,
                scorer,
                assist,
                score,
                ..
            } => {
                running_home = score.0;
                running_away = score.1;
                let detail = match assist {
                    Some(assist_id) => format!("Assist: {}", name_of(*assist_id)),
                    None => "Unassisted strike".to_string(),
                };
                highlights.push(HighlightEvent {
                    minute: ctx.minute,
                    kind: HighlightKind::Goal,
                    side: ctx.side,
                    player_name: Some(name_of(*scorer)),
                    detail,
                    home_score: running_home,
                    away_score: running_away,
                    duration_ms: 0,
                });
            }
            MatchEvent::Woodwork { ctx, shooter, .. } => {
                highlights.push(HighlightEvent {
                    minute: ctx.minute,
                    kind: HighlightKind::Woodwork,
                    side: ctx.side,
                    player_name: Some(name_of(*shooter)),
                    detail: "Off the woodwork!".to_string(),
                    home_score: running_home,
                    away_score: running_away,
                    duration_ms: 0,
                });
            }
            MatchEvent::Save {
                ctx,
                keeper,
                shooter,
                ..
            } => {
                if selected_saves.contains(&index) {
                    highlights.push(HighlightEvent {
                        minute: ctx.minute,
                        kind: HighlightKind::Save,
                        side: ctx.side,
                        player_name: Some(name_of(*keeper)),
                        detail: format!("Big save denying {}", name_of(*shooter)),
                        home_score: running_home,
                        away_score: running_away,
                        duration_ms: 0,
                    });
                }
            }
            MatchEvent::YellowCard {
                ctx,
                player,
                reason,
            } => {
                highlights.push(HighlightEvent {
                    minute: ctx.minute,
                    kind: HighlightKind::YellowCard,
                    side: ctx.side,
                    player_name: Some(name_of(*player)),
                    detail: reason.label().to_string(),
                    home_score: running_home,
                    away_score: running_away,
                    duration_ms: 0,
                });
            }
            MatchEvent::RedCard {
                ctx,
                player,
                reason,
            } => {
                highlights.push(HighlightEvent {
                    minute: ctx.minute,
                    kind: HighlightKind::RedCard,
                    side: ctx.side,
                    player_name: Some(name_of(*player)),
                    detail: reason.label().to_string(),
                    home_score: running_home,
                    away_score: running_away,
                    duration_ms: 0,
                });
            }
            MatchEvent::FullTime {
                ctx,
                home_goals,
                away_goals,
            } => {
                saw_full_time = true;
                running_home = *home_goals;
                running_away = *away_goals;
                highlights.push(HighlightEvent {
                    minute: ctx.minute,
                    kind: HighlightKind::FullTime,
                    side: None,
                    player_name: None,
                    detail: format!(
                        "{} {}-{} {}",
                        home_team.name, home_goals, away_goals, away_team.name
                    ),
                    home_score: running_home,
                    away_score: running_away,
                    duration_ms: 0,
                });
            }
            _ => {}
        }
    }

    if !saw_full_time {
        highlights.push(HighlightEvent {
            minute: 90,
            kind: HighlightKind::FullTime,
            side: None,
            player_name: None,
            detail: format!(
                "{} {}-{} {}",
                home_team.name, report.home_goals, report.away_goals, away_team.name
            ),
            home_score: report.home_goals,
            away_score: report.away_goals,
            duration_ms: 0,
        });
    }

    assign_durations(&mut highlights);
    highlights
}

fn assign_durations(highlights: &mut [HighlightEvent]) {
    if highlights.is_empty() {
        return;
    }
    let weight = |kind: HighlightKind| match kind {
        HighlightKind::Goal => 4.6,
        HighlightKind::Woodwork => 3.8,
        HighlightKind::RedCard => 3.8,
        HighlightKind::YellowCard => 2.8,
        HighlightKind::Save => 2.4,
        HighlightKind::FullTime => 4.2,
    };
    let total_weight: f32 = highlights.iter().map(|event| weight(event.kind)).sum();
    let scale = HIGHLIGHT_TARGET_MS as f32 / total_weight.max(1.0);
    for event in highlights.iter_mut() {
        let raw = weight(event.kind) * scale;
        event.duration_ms =
            (raw.round() as u32).clamp(HIGHLIGHT_MIN_EVENT_MS, HIGHLIGHT_MAX_EVENT_MS);
    }
}
