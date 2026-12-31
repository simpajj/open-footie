//! Rare living-world events with persistent cooldowns and strict global caps.
//!
//! Events are rolled from dedicated deterministic streams that never consume
//! the career RNG, so match results and the core transfer economy stay stable.
//! The hard ceiling is two events per season across the entire world; most
//! seasons produce zero or one.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::career::DayReport;
use crate::finance::{annual_commercial_baseline, sponsor_anchor};
use crate::inbox::{InboxEntity, InboxKind, MAX_INBOX_ENTITIES};
use crate::rng::SplitMix64;
use crate::stats::LeagueTable;
use crate::{ClubId, Game, LeagueId};

pub const WORLD_EVENT_MAX_PER_SEASON: usize = 2;

/// One event kind in the persistent history log.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorldEventKind {
    TycoonTakeover,
    GoldenGenerationIntake,
    RelegationFireSale,
    CommercialWindfall,
    FinancialSqueeze,
    BroadcastBoom,
    TransferCreditCrunch,
}

impl WorldEventKind {
    pub const fn code(self) -> &'static str {
        match self {
            Self::TycoonTakeover => "tycoon_takeover",
            Self::GoldenGenerationIntake => "golden_generation_intake",
            Self::RelegationFireSale => "relegation_fire_sale",
            Self::CommercialWindfall => "commercial_windfall",
            Self::FinancialSqueeze => "financial_squeeze",
            Self::BroadcastBoom => "broadcast_boom",
            Self::TransferCreditCrunch => "transfer_credit_crunch",
        }
    }

    pub const fn is_economic_weather(self) -> bool {
        matches!(self, Self::BroadcastBoom | Self::TransferCreditCrunch)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::TycoonTakeover => "Tycoon takeover",
            Self::GoldenGenerationIntake => "Golden generation",
            Self::RelegationFireSale => "Relegation fire sale",
            Self::CommercialWindfall => "Commercial windfall",
            Self::FinancialSqueeze => "Financial squeeze",
            Self::BroadcastBoom => "Broadcast boom",
            Self::TransferCreditCrunch => "Transfer credit crunch",
        }
    }
}

/// Compact persistent record used for caps and cooldowns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldEventRecord {
    pub season: u16,
    pub kind: WorldEventKind,
    pub club_id: ClubId,
    /// Nation target for Economic Weather or national events. `None` is
    /// global (or a legacy record that predates nation-targeted events).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nation_id: Option<crate::NationId>,
}

fn compact_money(amount: i64) -> String {
    let abs = amount.abs();
    if abs >= 1_000_000 {
        format!("£{:.1}M", amount as f64 / 1_000_000.0)
    } else if abs >= 1_000 {
        format!("£{}K", amount / 1_000)
    } else {
        format!("£{amount}")
    }
}

impl Game {
    pub fn events_in_season(&self, season: u16) -> usize {
        self.world_event_history
            .iter()
            .filter(|record| record.season == season)
            .count()
    }

    pub fn events_for_season(&self, season: u16) -> Vec<&WorldEventRecord> {
        self.world_event_history
            .iter()
            .filter(|record| record.season == season)
            .collect()
    }

    pub fn latest_tycoon_season(&self) -> Option<u16> {
        self.world_event_history
            .iter()
            .filter(|record| record.kind == WorldEventKind::TycoonTakeover)
            .map(|record| record.season)
            .max()
    }

    pub fn latest_golden_generation_season(&self) -> Option<u16> {
        self.world_event_history
            .iter()
            .filter(|record| record.kind == WorldEventKind::GoldenGenerationIntake)
            .map(|record| record.season)
            .max()
    }
}

fn last_season_of_kind(game: &Game, kind: WorldEventKind) -> Option<u16> {
    game.world_event_history
        .iter()
        .filter(|record| record.kind == kind)
        .map(|record| record.season)
        .max()
}

fn last_tycoon_for_club(game: &Game, club_id: ClubId) -> Option<u16> {
    game.world_event_history
        .iter()
        .filter(|record| record.kind == WorldEventKind::TycoonTakeover && record.club_id == club_id)
        .map(|record| record.season)
        .max()
}

fn tycoon_on_cooldown(game: &Game, season: u16) -> bool {
    last_season_of_kind(game, WorldEventKind::TycoonTakeover)
        .is_some_and(|last| season < last.saturating_add(3))
}

fn golden_on_cooldown(game: &Game, season: u16) -> bool {
    last_season_of_kind(game, WorldEventKind::GoldenGenerationIntake)
        .is_some_and(|last| season < last.saturating_add(2))
}

fn club_tier_and_position(
    game: &Game,
    club_id: ClubId,
    tables: Option<&BTreeMap<LeagueId, LeagueTable>>,
) -> (u8, Option<u16>) {
    if let Some(tables) = tables {
        for (league_id, table) in tables {
            if let Some(row) = table.row(club_id) {
                let tier = game
                    .world
                    .league(*league_id)
                    .map_or(2, |league| league.tier);
                return (tier, Some(row.position));
            }
        }
    }
    let club = game.world.club(club_id);
    let tier = club
        .and_then(|club| game.world.league(club.league_id))
        .map_or(2, |league| league.tier);
    let position = club.and_then(|club| {
        game.tables
            .get(&club.league_id)
            .and_then(|table| table.row(club_id))
            .map(|row| row.position)
    });
    (tier, position)
}

fn tycoon_candidates(
    game: &Game,
    season: u16,
    tables: Option<&BTreeMap<LeagueId, LeagueTable>>,
) -> Vec<ClubId> {
    let mut candidates = Vec::new();
    for club in &game.world.clubs {
        if club.id == game.user_club_id {
            continue;
        }
        if last_tycoon_for_club(game, club.id).is_some_and(|last| season < last.saturating_add(10))
        {
            continue;
        }
        let (tier, position) = club_tier_and_position(game, club.id, tables);
        let mid_table = tier == 1 && position.is_some_and(|position| (6..=15).contains(&position));
        if tier == 2 || mid_table {
            candidates.push(club.id);
        }
    }
    candidates.sort_unstable();
    candidates
}

fn minor_club_candidates(
    game: &Game,
    season: u16,
    tables: Option<&BTreeMap<LeagueId, LeagueTable>>,
) -> Vec<ClubId> {
    let mut candidates = Vec::new();
    for club in &game.world.clubs {
        if club.id == game.user_club_id {
            continue;
        }
        let recent_event = game.world_event_history.iter().any(|record| {
            record.club_id == club.id
                && matches!(
                    record.kind,
                    WorldEventKind::CommercialWindfall | WorldEventKind::FinancialSqueeze
                )
                && season < record.season.saturating_add(3)
        });
        if recent_event {
            continue;
        }
        let (tier, position) = club_tier_and_position(game, club.id, tables);
        let smaller_or_mid_table =
            tier == 2 || (tier == 1 && position.is_some_and(|position| position >= 7));
        if smaller_or_mid_table {
            candidates.push(club.id);
        }
    }
    candidates.sort_unstable();
    candidates
}

fn club_wage_to_revenue(game: &Game, club_id: ClubId) -> (i64, i64, bool) {
    let Some(club) = game.world.club(club_id) else {
        return (0, 0, false);
    };
    let weekly_wages: i64 = game
        .world
        .senior_players_of_club(club_id)
        .map(|player| i64::from(player.wage))
        .sum();
    let annual_wages = weekly_wages.saturating_mul(52);
    let tier = game
        .world
        .league(club.league_id)
        .map_or(2, |league| league.tier);
    let revenue = game
        .effective_annual_broadcast(club, tier)
        .saturating_add(annual_commercial_baseline(&game.world, club))
        .saturating_add(sponsor_anchor(club))
        .max(1);
    let high_ratio = annual_wages.saturating_mul(100) >= revenue.saturating_mul(70);
    let tight_cash = club.balance < annual_wages / 2;
    (annual_wages, revenue, high_ratio || tight_cash)
}

fn fire_sale_candidates(game: &Game, season: u16, relegated: &HashSet<ClubId>) -> Vec<ClubId> {
    if game
        .world_event_history
        .iter()
        .any(|record| record.season == season && record.kind == WorldEventKind::RelegationFireSale)
    {
        return Vec::new();
    }
    let mut candidates: Vec<ClubId> = relegated
        .iter()
        .copied()
        .filter(|club_id| *club_id != game.user_club_id)
        .filter(|club_id| {
            game.world_event_history.iter().all(|record| {
                !(record.season == season
                    && record.kind == WorldEventKind::RelegationFireSale
                    && record.club_id == *club_id)
            })
        })
        .filter(|club_id| {
            let squad = game
                .world
                .senior_players_of_club(*club_id)
                .filter(|player| !game.loans.iter().any(|loan| loan.player_id == player.id))
                .count();
            squad >= 3 && club_wage_to_revenue(game, *club_id).2
        })
        .collect();
    candidates.sort_unstable();
    candidates
}

fn golden_candidates(game: &Game) -> Vec<ClubId> {
    let mut candidates: Vec<ClubId> = game
        .world
        .clubs
        .iter()
        .filter(|club| club.id != game.user_club_id)
        .map(|club| club.id)
        .collect();
    candidates.sort_unstable();
    candidates
}

fn pick_weighted(
    rng: &mut SplitMix64,
    choices: &[(WorldEventKind, u32)],
) -> Option<WorldEventKind> {
    let total: u32 = choices.iter().map(|(_, weight)| *weight).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.range_u32(0, total - 1);
    for (kind, weight) in choices {
        if roll < *weight {
            return Some(*kind);
        }
        roll -= *weight;
    }
    choices.last().map(|(kind, _)| *kind)
}

fn pick_club(rng: &mut SplitMix64, candidates: &[ClubId]) -> Option<ClubId> {
    if candidates.is_empty() {
        None
    } else {
        Some(candidates[rng.range_usize(0, candidates.len() - 1)])
    }
}

fn record_event(game: &mut Game, season: u16, kind: WorldEventKind, club_id: ClubId) {
    game.world_event_history.push(WorldEventRecord {
        season,
        kind,
        club_id,
        nation_id: None,
    });
}

#[allow(clippy::too_many_arguments)]
fn notify_event(
    game: &mut Game,
    report: &mut DayReport,
    season: u16,
    kind: WorldEventKind,
    club_id: ClubId,
    headline: String,
    body: Vec<String>,
    entities: Vec<InboxEntity>,
) {
    let Some(club) = game.world.club(club_id).cloned() else {
        return;
    };
    let same_nation = game
        .world
        .club(game.user_club_id)
        .is_some_and(|user_club| user_club.nation_id == club.nation_id);
    let tier = game
        .world
        .league(club.league_id)
        .map_or(2, |league| league.tier);
    let foreign_blockbuster = kind == WorldEventKind::TycoonTakeover && tier == 1;
    if same_nation || foreign_blockbuster {
        game.push_inbox(
            report,
            InboxKind::WorldNews,
            headline,
            body.into_iter().take(2).collect(),
            entities,
        );
    }
    record_event(game, season, kind, club_id);
}

fn apply_tycoon(
    game: &mut Game,
    season: u16,
    tables: Option<&BTreeMap<LeagueId, LeagueTable>>,
    rng: &mut SplitMix64,
    report: &mut DayReport,
) -> bool {
    if tycoon_on_cooldown(game, season) {
        return false;
    }
    let candidates = tycoon_candidates(game, season, tables);
    let Some(club_id) = pick_club(rng, &candidates) else {
        return false;
    };
    let Some(club) = game.world.club(club_id).cloned() else {
        return false;
    };
    let tier = game
        .world
        .league(club.league_id)
        .map_or(2, |league| league.tier);
    let injection = if tier == 1 {
        i64::from(rng.range_u32(22_000_000, 35_000_000))
    } else {
        i64::from(rng.range_u32(15_000_000, 25_000_000))
    };
    let reputation_bump = rng.range_u8(8, 12);
    if let Some(target) = game.world.clubs.iter_mut().find(|club| club.id == club_id) {
        target.balance = target.balance.saturating_add(injection);
        target.reputation = target.reputation.saturating_add(reputation_bump).min(20);
    }
    let ledger = game.ledger_entry(club_id);
    ledger.commercial = ledger.commercial.saturating_add(injection);
    let boost = game.board_expectation_boost.entry(club_id).or_insert(0);
    *boost = boost.saturating_add(4).min(12);
    let club_name = club.name.clone();
    let reputation = game
        .world
        .club(club_id)
        .map_or(club.reputation, |c| c.reputation);
    let expectation = game.board_expectation_for_club(club_id);
    let headline = format!("Tycoon takeover — {club_name}");
    let body = vec![
        format!(
            "New ownership has injected {} into {club_name}.",
            compact_money(injection)
        ),
        format!(
            "Reputation climbs to {reputation}/20; the board now expects a top-{expectation} push."
        ),
    ];
    notify_event(
        game,
        report,
        season,
        WorldEventKind::TycoonTakeover,
        club_id,
        headline,
        body,
        vec![InboxEntity::club(club_id, club_name)],
    );
    true
}

fn apply_golden_generation(
    game: &mut Game,
    season: u16,
    new_season_start_year: u16,
    rng: &mut SplitMix64,
    report: &mut DayReport,
) -> bool {
    if golden_on_cooldown(game, season) {
        return false;
    }
    let candidates = golden_candidates(game);
    let Some(club_id) = pick_club(rng, &candidates) else {
        return false;
    };
    let Some(club) = game.world.club(club_id).cloned() else {
        return false;
    };
    let added = crate::generator::add_golden_generation_intake(
        &mut game.world,
        club_id,
        new_season_start_year,
        &mut game.legacy_player_names,
    );
    if added.is_empty() {
        return false;
    }
    let prospects: Vec<(u32, String)> = added
        .iter()
        .filter_map(|player_id| {
            game.world
                .player(*player_id)
                .map(|player| (player.id, player.name.clone()))
        })
        .collect();
    let names = prospects
        .iter()
        .map(|(_, name)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let club_name = club.name.clone();
    let headline = format!("Golden generation at {club_name}");
    let body = vec![
        format!(
            "{club_name}'s academy has produced {} elite U19 prospects.",
            prospects.len()
        ),
        format!("Scouts are circling: {names}."),
    ];
    let mut entities = vec![InboxEntity::club(club_id, club_name)];
    for (player_id, name) in prospects {
        if entities.len() >= MAX_INBOX_ENTITIES {
            break;
        }
        entities.push(InboxEntity::player(player_id, name));
    }
    notify_event(
        game,
        report,
        season,
        WorldEventKind::GoldenGenerationIntake,
        club_id,
        headline,
        body,
        entities,
    );
    true
}

fn apply_fire_sale(
    game: &mut Game,
    season: u16,
    relegated: &HashSet<ClubId>,
    rng: &mut SplitMix64,
    report: &mut DayReport,
) -> bool {
    let candidates = fire_sale_candidates(game, season, relegated);
    let Some(club_id) = pick_club(rng, &candidates) else {
        return false;
    };
    let Some(club) = game.world.club(club_id).cloned() else {
        return false;
    };
    let mut players: Vec<crate::Player> = game
        .world
        .senior_players_of_club(club_id)
        .filter(|player| {
            !game.loans.iter().any(|loan| loan.player_id == player.id)
                && !game
                    .pending_transfers
                    .iter()
                    .any(|pending| pending.player_id == player.id)
        })
        .cloned()
        .collect();
    players.sort_by_key(|player| {
        (
            Reverse(player.wage),
            Reverse(player.hidden.current_ability),
            player.id,
        )
    });
    if players.len() < 2 {
        return false;
    }
    let count = rng.range_usize(2, 3).min(players.len());
    let mut listed: Vec<(u32, String, u8)> = Vec::with_capacity(count);
    for player in players.into_iter().take(count) {
        let discount = rng.range_u8(75, 85);
        game.fire_sale_listings.insert(player.id, discount);
        game.transfer_list.insert(player.id);
        game.season_transfer_listed.insert(player.id);
        listed.push((player.id, player.name, discount));
    }
    let min_discount = listed.iter().map(|(_, _, d)| *d).min().unwrap_or(75);
    let max_discount = listed.iter().map(|(_, _, d)| *d).max().unwrap_or(85);
    let names = listed
        .iter()
        .map(|(_, name, _)| name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let club_name = club.name.clone();
    let headline = format!("Relegation fire sale — {club_name}");
    let body = vec![
        format!("{club_name} have transfer-listed {names} after relegation."),
        format!("Asking prices are set at {min_discount}–{max_discount}% of market value."),
    ];
    let mut entities = vec![InboxEntity::club(club_id, club_name)];
    for (player_id, name, _) in listed {
        if entities.len() >= MAX_INBOX_ENTITIES {
            break;
        }
        entities.push(InboxEntity::player(player_id, name));
    }
    notify_event(
        game,
        report,
        season,
        WorldEventKind::RelegationFireSale,
        club_id,
        headline,
        body,
        entities,
    );
    true
}

fn apply_commercial_shift(
    game: &mut Game,
    season: u16,
    windfall: bool,
    tables: Option<&BTreeMap<LeagueId, LeagueTable>>,
    rng: &mut SplitMix64,
    report: &mut DayReport,
) -> bool {
    let candidates = minor_club_candidates(game, season, tables);
    let Some(club_id) = pick_club(rng, &candidates) else {
        return false;
    };
    let Some(club) = game.world.club(club_id).cloned() else {
        return false;
    };
    let tier = game
        .world
        .league(club.league_id)
        .map_or(2, |league| league.tier);
    let amount = if windfall {
        if tier == 1 {
            i64::from(rng.range_u32(3_000_000, 7_000_000))
        } else {
            i64::from(rng.range_u32(1_000_000, 4_000_000))
        }
    } else if tier == 1 {
        i64::from(rng.range_u32(1_500_000, 4_000_000))
    } else {
        i64::from(rng.range_u32(500_000, 2_000_000))
    };
    let club_name = club.name.clone();
    if windfall {
        if let Some(target) = game.world.clubs.iter_mut().find(|club| club.id == club_id) {
            target.balance = target.balance.saturating_add(amount);
        }
        let ledger = game.ledger_entry(club_id);
        ledger.commercial = ledger.commercial.saturating_add(amount);
        let headline = format!("Commercial windfall — {club_name}");
        let body = vec![
            format!(
                "{club_name} have signed a new commercial deal worth {}.",
                compact_money(amount)
            ),
            "The cash is available now without changing the squad budget.".to_string(),
        ];
        notify_event(
            game,
            report,
            season,
            WorldEventKind::CommercialWindfall,
            club_id,
            headline,
            body,
            vec![InboxEntity::club(club_id, club_name)],
        );
    } else {
        let floor = -5_000_000i64;
        let max_loss = club.balance.saturating_sub(floor);
        if max_loss <= 0 {
            return false;
        }
        let loss = amount.min(max_loss);
        if let Some(target) = game.world.clubs.iter_mut().find(|club| club.id == club_id) {
            target.balance = target.balance.saturating_sub(loss);
        }
        let ledger = game.ledger_entry(club_id);
        ledger.operations = ledger.operations.saturating_add(loss);
        let headline = format!("Financial squeeze — {club_name}");
        let body = vec![
            format!(
                "{club_name} have absorbed a one-off shortfall of {}.",
                compact_money(loss)
            ),
            "The board has covered the gap; the club remains solvent.".to_string(),
        ];
        notify_event(
            game,
            report,
            season,
            WorldEventKind::FinancialSqueeze,
            club_id,
            headline,
            body,
            vec![InboxEntity::club(club_id, club_name)],
        );
    }
    true
}

fn midseason_choices(
    game: &Game,
    season: u16,
    tables: Option<&BTreeMap<LeagueId, LeagueTable>>,
) -> Vec<(WorldEventKind, u32)> {
    let mut choices = Vec::new();
    if !tycoon_on_cooldown(game, season) && !tycoon_candidates(game, season, tables).is_empty() {
        choices.push((WorldEventKind::TycoonTakeover, 30));
    }
    if !minor_club_candidates(game, season, tables).is_empty() {
        choices.push((WorldEventKind::CommercialWindfall, 35));
        choices.push((WorldEventKind::FinancialSqueeze, 35));
    }
    choices
}

fn offseason_choices(
    game: &Game,
    season: u16,
    tables: Option<&BTreeMap<LeagueId, LeagueTable>>,
    relegated: &HashSet<ClubId>,
) -> Vec<(WorldEventKind, u32)> {
    let mut choices = Vec::new();
    if !tycoon_on_cooldown(game, season) && !tycoon_candidates(game, season, tables).is_empty() {
        choices.push((WorldEventKind::TycoonTakeover, 22));
    }
    if !golden_on_cooldown(game, season) && !golden_candidates(game).is_empty() {
        choices.push((WorldEventKind::GoldenGenerationIntake, 22));
    }
    if !fire_sale_candidates(game, season, relegated).is_empty() {
        choices.push((WorldEventKind::RelegationFireSale, 18));
    }
    if !minor_club_candidates(game, season, tables).is_empty() {
        choices.push((WorldEventKind::CommercialWindfall, 20));
        choices.push((WorldEventKind::FinancialSqueeze, 18));
    }
    choices
}

/// Mid-season hook: rolls at most one event and respects the shared global cap.
pub(crate) fn run_midseason_world_events(game: &mut Game, report: &mut DayReport) -> usize {
    let season = game.season_start_year;
    if game.world_event_midseason_season == Some(season) {
        return 0;
    }
    game.world_event_midseason_season = Some(season);
    if game.events_in_season(season) >= WORLD_EVENT_MAX_PER_SEASON {
        return 0;
    }
    let mut rng = SplitMix64::new(
        game.seed ^ 0x574F_524C_4445_564D ^ u64::from(season).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    if !rng.chance(50) {
        return 0;
    }
    let choices = midseason_choices(game, season, None);
    let Some(kind) = pick_weighted(&mut rng, &choices) else {
        return 0;
    };
    let applied = match kind {
        WorldEventKind::TycoonTakeover => apply_tycoon(game, season, None, &mut rng, report),
        WorldEventKind::CommercialWindfall => {
            apply_commercial_shift(game, season, true, None, &mut rng, report)
        }
        WorldEventKind::FinancialSqueeze => {
            apply_commercial_shift(game, season, false, None, &mut rng, report)
        }
        WorldEventKind::GoldenGenerationIntake
        | WorldEventKind::RelegationFireSale
        | WorldEventKind::BroadcastBoom
        | WorldEventKind::TransferCreditCrunch => false,
    };
    usize::from(applied)
}

/// Off-season hook: shares the same per-season global counter as mid-season.
pub(crate) fn run_offseason_world_events(
    game: &mut Game,
    season: u16,
    old_tables: &BTreeMap<LeagueId, LeagueTable>,
    relegated: &HashSet<ClubId>,
    report: &mut DayReport,
) -> usize {
    if game.world_event_offseason_season == Some(season) {
        return 0;
    }
    game.world_event_offseason_season = Some(season);
    if game.events_in_season(season) >= WORLD_EVENT_MAX_PER_SEASON {
        return 0;
    }
    let mut rng = SplitMix64::new(
        game.seed ^ 0x574F_524C_4445_564F ^ u64::from(season).wrapping_mul(0xD6E8_FEB8_6659_FD93),
    );
    if !rng.chance(56) {
        return 0;
    }
    let choices = offseason_choices(game, season, Some(old_tables), relegated);
    let Some(kind) = pick_weighted(&mut rng, &choices) else {
        return 0;
    };
    let applied = match kind {
        WorldEventKind::TycoonTakeover => {
            apply_tycoon(game, season, Some(old_tables), &mut rng, report)
        }
        WorldEventKind::GoldenGenerationIntake => {
            apply_golden_generation(game, season, game.season_start_year, &mut rng, report)
        }
        WorldEventKind::RelegationFireSale => {
            apply_fire_sale(game, season, relegated, &mut rng, report)
        }
        WorldEventKind::CommercialWindfall => {
            apply_commercial_shift(game, season, true, Some(old_tables), &mut rng, report)
        }
        WorldEventKind::FinancialSqueeze => {
            apply_commercial_shift(game, season, false, Some(old_tables), &mut rng, report)
        }
        WorldEventKind::BroadcastBoom | WorldEventKind::TransferCreditCrunch => false,
    };
    usize::from(applied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{DayReport, Game};
    use crate::{GameDate, NewGameConfig};
    use std::collections::BTreeMap;

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn relegated_fixture(game: &Game) -> HashSet<ClubId> {
        let mut relegated = HashSet::new();
        for (league_id, table) in &game.tables {
            let spots = game
                .world
                .league(*league_id)
                .map_or(0, |league| usize::from(league.relegation_spots));
            for row in table.rows.iter().rev().take(spots) {
                relegated.insert(row.club_id);
            }
        }
        relegated
    }

    #[test]
    fn global_event_cap_holds_across_ten_seasons() {
        let mut game = game();
        let mut per_season: BTreeMap<u16, usize> = BTreeMap::new();
        for offset in 0..10u16 {
            let season = 2025 + offset;
            game.season_start_year = season;
            game.world.season_start_year = season;
            game.date = GameDate::new(season, 7, 1).expect("date");
            let mut report = DayReport::new(game.date, game.date);
            run_midseason_world_events(&mut game, &mut report);
            let old_tables = game.tables.clone();
            let relegated = relegated_fixture(&game);
            run_offseason_world_events(&mut game, season, &old_tables, &relegated, &mut report);
            let count = game.events_in_season(season);
            assert!(
                count <= WORLD_EVENT_MAX_PER_SEASON,
                "season {season}: {count}"
            );
            per_season.insert(season, count);
        }
        assert_eq!(
            game.world_event_history.len(),
            per_season.values().sum::<usize>()
        );
        let total: usize = per_season.values().sum();
        let average = total as f64 / 10.0;
        assert!(average <= 1.3, "average events per season {average:.2}");
        assert!(total >= 1, "at least some living-world drama should fire");
    }

    #[test]
    fn tycoon_takeover_respects_global_and_club_cooldowns() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        let mut rng = SplitMix64::new(0x7C00_0A11);
        assert!(apply_tycoon(&mut game, 2025, None, &mut rng, &mut report));
        let record = game
            .world_event_history
            .last()
            .cloned()
            .expect("tycoon record");
        assert_eq!(record.kind, WorldEventKind::TycoonTakeover);
        let club_id = record.club_id;
        assert!(tycoon_on_cooldown(&game, 2026));
        assert!(tycoon_on_cooldown(&game, 2027));
        assert!(!tycoon_on_cooldown(&game, 2028));
        assert!(!tycoon_candidates(&game, 2028, None).contains(&club_id));
        assert!(!tycoon_candidates(&game, 2034, None).contains(&club_id));
        assert!(tycoon_candidates(&game, 2035, None).contains(&club_id));
        let before = game.world.club(club_id).expect("club").balance;
        let mut next_rng = SplitMix64::new(0x7C00_0A12);
        assert!(apply_tycoon(
            &mut game,
            2028,
            None,
            &mut next_rng,
            &mut report
        ));
        let after_record = game.world_event_history.last().expect("record");
        if after_record.club_id == club_id {
            panic!("same club cannot receive a second tycoon within ten seasons");
        }
        let injected = game.world.club(after_record.club_id).expect("club").balance;
        assert!(injected > before || after_record.club_id != club_id);
        assert_eq!(game.events_in_season(2025), 1);
        assert_eq!(game.events_in_season(2028), 1);
    }

    #[test]
    fn golden_generation_adds_two_to_three_high_potential_u19_prospects() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        let mut rng = SplitMix64::new(0x601D_3E4E);
        let before: HashSet<u32> = game.world.players.iter().map(|player| player.id).collect();
        assert!(apply_golden_generation(
            &mut game,
            2025,
            2026,
            &mut rng,
            &mut report
        ));
        let record = game.world_event_history.last().expect("record");
        assert_eq!(record.kind, WorldEventKind::GoldenGenerationIntake);
        let club_id = record.club_id;
        let added: Vec<&crate::Player> = game
            .world
            .players
            .iter()
            .filter(|player| !before.contains(&player.id))
            .collect();
        assert!((2..=3).contains(&added.len()));
        for player in added {
            assert_eq!(player.club_id, Some(club_id));
            assert!(player.age <= 19);
            assert!(
                player.hidden.potential >= 175,
                "potential {}",
                player.hidden.potential
            );
            assert_eq!(player.squad_tier, crate::SquadTier::Academy);
        }
        assert!(golden_on_cooldown(&game, 2026));
        assert!(!golden_on_cooldown(&game, 2027));
    }

    #[test]
    fn financial_event_effects_stay_bounded_and_recoverable() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        let mut rng = SplitMix64::new(0xB0A7_ED00);
        assert!(apply_commercial_shift(
            &mut game,
            2025,
            true,
            None,
            &mut rng,
            &mut report
        ));
        let windfall = game.world_event_history.last().expect("windfall");
        let delta = game.world.club(windfall.club_id).expect("club").balance;
        assert!(game.world.club(windfall.club_id).is_some());
        assert!(delta > 0);

        for offset in 0..30u16 {
            let season = 2025 + offset;
            let before: BTreeMap<ClubId, i64> = game
                .world
                .clubs
                .iter()
                .map(|club| (club.id, club.balance))
                .collect();
            let applied =
                apply_commercial_shift(&mut game, season, false, None, &mut rng, &mut report);
            if applied {
                let record = game.world_event_history.last().expect("squeeze");
                let after = game.world.club(record.club_id).expect("club").balance;
                let loss = before
                    .get(&record.club_id)
                    .copied()
                    .unwrap_or(after)
                    .saturating_sub(after);
                assert!(loss > 0);
                assert!(loss <= 4_000_000, "loss {loss} exceeded the capped shift");
                assert!(after >= -5_000_000, "balance fell to {after}");
            }
            for club in &game.world.clubs {
                assert!(
                    club.balance >= -5_000_000,
                    "club {} balance {}",
                    club.id,
                    club.balance
                );
            }
        }
    }

    #[test]
    fn tycoon_raises_reputation_and_board_expectation() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        let mut rng = SplitMix64::new(0x7C00_0B01);
        assert!(apply_tycoon(&mut game, 2025, None, &mut rng, &mut report));
        let record = game.world_event_history.last().expect("record");
        let club = game.world.club(record.club_id).expect("club");
        assert!(club.reputation >= 8);
        assert!(
            game.board_expectation_boost
                .get(&record.club_id)
                .copied()
                .unwrap_or(0)
                >= 4
        );
        assert!(game.board_expectation_for_club(record.club_id) >= 1);
    }

    #[test]
    fn relegation_fire_sale_lists_two_or_three_high_earners_at_a_discount() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        let club_id = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != game.user_club_id)
            .map(|club| club.id)
            .expect("ai club");
        if let Some(club) = game.world.clubs.iter_mut().find(|club| club.id == club_id) {
            club.balance = 0;
        }
        let mut relegated = HashSet::new();
        relegated.insert(club_id);
        // Make sure even an unusually lean wage bill still looks tight.
        let expected_wages: i64 = game
            .world
            .senior_players_of_club(club_id)
            .map(|player| i64::from(player.wage))
            .sum::<i64>()
            .saturating_mul(52);
        assert!(expected_wages > 0);
        let mut rng = SplitMix64::new(0xF1AE_5A1E);
        assert!(apply_fire_sale(
            &mut game,
            2025,
            &relegated,
            &mut rng,
            &mut report
        ));
        let record = game.world_event_history.last().expect("record");
        assert_eq!(record.kind, WorldEventKind::RelegationFireSale);
        let listed: Vec<(u32, u8)> = game
            .fire_sale_listings
            .iter()
            .map(|(player_id, discount)| (*player_id, *discount))
            .collect();
        assert!((2..=3).contains(&listed.len()));
        for (player_id, discount) in listed {
            assert!((75..=85).contains(&discount));
            assert!(game.transfer_list.contains(&player_id));
            assert!(game.season_transfer_listed.contains(&player_id));
            let player = game.world.player(player_id).expect("player");
            assert_eq!(player.club_id, Some(club_id));
            assert_eq!(player.squad_tier, crate::SquadTier::Senior);
        }
        game.validate().expect("fire sale game valid");
    }

    #[test]
    fn midseason_and_offseason_share_one_global_cap() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        game.world_event_history.push(WorldEventRecord {
            season: 2025,
            kind: WorldEventKind::CommercialWindfall,
            club_id: 2,
            nation_id: None,
        });
        game.world_event_history.push(WorldEventRecord {
            season: 2025,
            kind: WorldEventKind::FinancialSqueeze,
            club_id: 3,
            nation_id: None,
        });
        assert_eq!(run_midseason_world_events(&mut game, &mut report), 0);
        let old_tables = game.tables.clone();
        let relegated = relegated_fixture(&game);
        assert_eq!(
            run_offseason_world_events(&mut game, 2025, &old_tables, &relegated, &mut report),
            0
        );
        assert_eq!(game.events_in_season(2025), WORLD_EVENT_MAX_PER_SEASON);
    }
}
