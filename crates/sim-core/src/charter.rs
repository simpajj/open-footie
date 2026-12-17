//! Asymmetric club charters: persistent identity rules and perks for a small
//! set of clubs across the world.
//!
//! Charters are optional on legacy saves and v1 world packs. When absent from
//! every club, [`seed_world_charters`] deterministically seeds eight distinct
//! clubs (2–3 per nation, spanning both tiers) using the world seed.

use serde::{Deserialize, Serialize};

use crate::operations::MAX_FACILITY_LEVEL;
use crate::rng::SplitMix64;
use crate::world::{Club, ClubId, NationId, World};

/// A persistent club charter. Charters are inheritable: if the manager takes
/// over a chartered club, its rules and perks follow the club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClubCharter {
    /// Only signs players of the club's own nationality; +1 effective youth
    /// level for annual intakes; stronger home morale resilience.
    DomesticOnly,
    /// Prefers selling U23 stars when bids reach 1.8× market value; slight
    /// youth intake potential and U21 development boost.
    AcademyFactory,
    /// Locked to Low/Standard ticket pricing; higher attendance fill (+7%);
    /// small home morale cushion.
    FanOwned,
    /// +8% commercial draw; stricter top-3 / title board expectations.
    GalacticoAmbition,
}

impl ClubCharter {
    pub const ALL: [Self; 4] = [
        Self::DomesticOnly,
        Self::AcademyFactory,
        Self::FanOwned,
        Self::GalacticoAmbition,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::DomesticOnly => "domestic_only",
            Self::AcademyFactory => "academy_factory",
            Self::FanOwned => "fan_owned",
            Self::GalacticoAmbition => "galactico_ambition",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DomesticOnly => "Domestic Only",
            Self::AcademyFactory => "Academy Factory",
            Self::FanOwned => "Fan Owned",
            Self::GalacticoAmbition => "Galactico Ambition",
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::DomesticOnly => {
                "Signs only domestic players, runs a +1 youth academy for intakes, and holds home morale in poor runs."
            }
            Self::AcademyFactory => {
                "Will sell U23 stars for 1.8× value or more; youth intakes and U21 development get a small boost."
            }
            Self::FanOwned => {
                "Locked to Low or Standard ticket pricing; +7% home attendance fill and a small home morale cushion."
            }
            Self::GalacticoAmbition => {
                "+8% commercial draw, but the board demands top-3 or title-level results."
            }
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "domestic_only" => Some(Self::DomesticOnly),
            "academy_factory" => Some(Self::AcademyFactory),
            "fan_owned" => Some(Self::FanOwned),
            "galactico_ambition" => Some(Self::GalacticoAmbition),
            _ => None,
        }
    }
}

pub const ACADEMY_FACTORY_SALE_THRESHOLD: f64 = 1.8;
pub const ACADEMY_FACTORY_INTAKE_MULTIPLIER: f64 = 1.08;
pub const ACADEMY_FACTORY_U21_DEVELOPMENT_MULTIPLIER: f64 = 1.12;
pub const FAN_OWNED_FILL_BONUS_PERCENT: i32 = 7;
pub const GALACTICO_COMMERCIAL_MULTIPLIER: f64 = 1.08;

/// DomesticOnly's +1 effective youth academy level for annual intakes, capped
/// at the facility maximum.
pub fn effective_youth_level(club: &Club, base_level: u8) -> u8 {
    if club.charter == Some(ClubCharter::DomesticOnly) {
        base_level.saturating_add(1).min(MAX_FACILITY_LEVEL)
    } else {
        base_level
    }
}

/// Slight youth intake quality boost for Academy Factory clubs.
pub fn youth_intake_quality_multiplier(club: &Club) -> f64 {
    if club.charter == Some(ClubCharter::AcademyFactory) {
        ACADEMY_FACTORY_INTAKE_MULTIPLIER
    } else {
        1.0
    }
}

/// Slight U21 development boost for Academy Factory clubs.
pub fn u21_development_multiplier(club: &Club, age: u8) -> f64 {
    if club.charter == Some(ClubCharter::AcademyFactory) && age <= 21 {
        ACADEMY_FACTORY_U21_DEVELOPMENT_MULTIPLIER
    } else {
        1.0
    }
}

/// Extra percentage points of stadium fill for Fan Owned clubs.
pub fn attendance_fill_bonus(club: &Club) -> i32 {
    if club.charter == Some(ClubCharter::FanOwned) {
        FAN_OWNED_FILL_BONUS_PERCENT
    } else {
        0
    }
}

/// Morale dip multiplier for a match. DomesticOnly and FanOwned clubs enjoy a
/// stronger cushion in home matches.
pub fn home_morale_dip_multiplier(club: &Club, is_home: bool) -> f32 {
    if !is_home {
        return 1.0;
    }
    match club.charter {
        Some(ClubCharter::DomesticOnly) => 0.80,
        Some(ClubCharter::FanOwned) => 0.88,
        _ => 1.0,
    }
}

/// Commercial draw multiplier applied to baseline commercial income.
pub fn commercial_draw_multiplier(club: &Club) -> f64 {
    if club.charter == Some(ClubCharter::GalacticoAmbition) {
        GALACTICO_COMMERCIAL_MULTIPLIER
    } else {
        1.0
    }
}

/// Galactico Ambition expectations: top-3 pressure, or title pressure for
/// established elite clubs (reputation 16+).
pub fn board_expectation_cap(club: &Club) -> Option<u16> {
    if club.charter != Some(ClubCharter::GalacticoAmbition) {
        return None;
    }
    Some(if club.reputation >= 16 { 1 } else { 3 })
}

/// True when a club's charter permits signing a player of `player_nation_id`.
pub fn signing_nationality_allowed(club: &Club, player_nation_id: NationId) -> bool {
    match club.charter {
        Some(ClubCharter::DomesticOnly) => club.nation_id == player_nation_id,
        _ => true,
    }
}

/// A player qualifies for the Domestic Only emergency fallback when he shares
/// the club's nationality.
pub fn domestic_only_emergency_nation(club: &Club) -> NationId {
    club.nation_id
}

/// Backfill regen quality for legacy worlds. Zero is the legacy sentinel and
/// mirrors the nation's starting reputation.
pub fn backfill_nation_regen_quality(world: &mut World) {
    for nation in &mut world.nations {
        if nation.regen_quality == 0 {
            nation.regen_quality = nation.reputation.clamp(1, 20);
        }
    }
}

/// Deterministically seed 6–8 distinct clubs across the world's nations with
/// all four charter types represented. Idempotent: worlds where at least one
/// club already carries a charter are left untouched.
pub fn seed_world_charters(world: &mut World) {
    if world.clubs.iter().any(|club| club.charter.is_some()) {
        return;
    }
    if world.clubs.is_empty() {
        return;
    }

    let mut rng = SplitMix64::new(world.seed ^ 0x4348_4152_5445_5253);
    let mut nation_ids: Vec<NationId> = world.nations.iter().map(|nation| nation.id).collect();
    nation_ids.sort_unstable();
    if nation_ids.is_empty() {
        return;
    }

    // Target 8 clubs for the standard three-nation world; smaller custom packs
    // still get a sensible 2 per nation where possible.
    let target_total = world.clubs.len().min(8).max(1);
    let mut per_nation: Vec<usize> = vec![0; nation_ids.len()];
    let base = (target_total / nation_ids.len()).max(1);
    for slot in per_nation.iter_mut() {
        *slot = base;
    }
    let mut remainder = target_total.saturating_sub(base * nation_ids.len());
    let mut index = 0usize;
    while remainder > 0 {
        if per_nation[index] < 3 {
            per_nation[index] += 1;
            remainder -= 1;
        }
        index = (index + 1) % nation_ids.len();
        if per_nation.iter().all(|count| *count >= 3) {
            break;
        }
    }

    let mut selected: Vec<ClubId> = Vec::new();
    for (nation_index, nation_id) in nation_ids.iter().enumerate() {
        let mut tier_one: Vec<ClubId> = world
            .clubs
            .iter()
            .filter(|club| {
                club.nation_id == *nation_id
                    && world
                        .league(club.league_id)
                        .is_some_and(|league| league.tier == 1)
            })
            .map(|club| club.id)
            .collect();
        let mut tier_two: Vec<ClubId> = world
            .clubs
            .iter()
            .filter(|club| {
                club.nation_id == *nation_id
                    && world
                        .league(club.league_id)
                        .is_some_and(|league| league.tier >= 2)
            })
            .map(|club| club.id)
            .collect();
        tier_one.sort_unstable();
        tier_two.sort_unstable();
        let desired = per_nation[nation_index];
        if desired == 0 {
            continue;
        }
        // Guarantee representation from both tiers where the nation has them.
        if !tier_one.is_empty() {
            let pick = tier_one[rng.range_usize(0, tier_one.len() - 1)];
            selected.push(pick);
            tier_one.retain(|id| *id != pick);
        }
        if selected.len() < target_total && !tier_two.is_empty() {
            let pick = tier_two[rng.range_usize(0, tier_two.len() - 1)];
            selected.push(pick);
            tier_two.retain(|id| *id != pick);
        }
        while selected
            .iter()
            .filter(|id| {
                world
                    .club(**id)
                    .is_some_and(|club| club.nation_id == *nation_id)
            })
            .count()
            < desired
            && selected.len() < target_total
        {
            let mut pool = tier_one.clone();
            pool.extend(tier_two.iter().copied());
            pool.sort_unstable();
            if pool.is_empty() {
                break;
            }
            let pick = pool[rng.range_usize(0, pool.len() - 1)];
            selected.push(pick);
            tier_one.retain(|id| *id != pick);
            tier_two.retain(|id| *id != pick);
        }
    }
    selected.sort_unstable();
    selected.dedup();

    let mut charters: Vec<ClubCharter> = ClubCharter::ALL
        .into_iter()
        .cycle()
        .take(selected.len())
        .collect();
    // Deterministic Fisher-Yates shuffle so seeds vary which club gets which
    // charter while all four types are always represented.
    let mut shuffle_rng = SplitMix64::new(world.seed ^ 0x5348_5546_464C_4522);
    for index in (1..charters.len()).rev() {
        let swap = shuffle_rng.range_usize(0, index);
        charters.swap(index, swap);
    }
    for (club_id, charter) in selected.into_iter().zip(charters) {
        if let Some(club) = world.clubs.iter_mut().find(|club| club.id == club_id) {
            club.charter = Some(charter);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_world;
    use crate::WorldGenConfig;
    use std::collections::HashSet;

    #[test]
    fn world_generation_seeds_six_to_eight_charters_across_nations_and_tiers() {
        let world = generate_world(&WorldGenConfig::default());
        let chartered: Vec<&Club> = world
            .clubs
            .iter()
            .filter(|club| club.charter.is_some())
            .collect();
        assert!((6..=8).contains(&chartered.len()), "{}", chartered.len());
        let kinds: HashSet<ClubCharter> =
            chartered.iter().filter_map(|club| club.charter).collect();
        assert_eq!(kinds.len(), 4);
        for nation in &world.nations {
            let nation_clubs: Vec<&Club> = chartered
                .iter()
                .copied()
                .filter(|club| club.nation_id == nation.id)
                .collect();
            assert!(
                (2..=3).contains(&nation_clubs.len()),
                "nation {} has {} chartered clubs",
                nation.name,
                nation_clubs.len()
            );
            let tiers: HashSet<u8> = nation_clubs
                .iter()
                .filter_map(|club| world.league(club.league_id).map(|league| league.tier))
                .collect();
            assert!(tiers.contains(&1) && tiers.contains(&2));
        }
    }

    #[test]
    fn domestic_only_and_charter_helpers_are_capped_and_stable() {
        let mut club = generate_world(&WorldGenConfig::default())
            .clubs
            .into_iter()
            .next()
            .expect("club");
        club.charter = Some(ClubCharter::DomesticOnly);
        assert_eq!(effective_youth_level(&club, 10), 10);
        assert_eq!(effective_youth_level(&club, 4), 5);
        club.charter = Some(ClubCharter::AcademyFactory);
        assert!((youth_intake_quality_multiplier(&club) - 1.08).abs() < 1e-9);
        assert!((u21_development_multiplier(&club, 20) - 1.12).abs() < 1e-9);
        assert_eq!(u21_development_multiplier(&club, 24), 1.0);
        club.charter = Some(ClubCharter::FanOwned);
        assert_eq!(attendance_fill_bonus(&club), 7);
        assert!(home_morale_dip_multiplier(&club, true) < 1.0);
        club.charter = Some(ClubCharter::GalacticoAmbition);
        assert!((commercial_draw_multiplier(&club) - 1.08).abs() < 1e-9);
        assert!(board_expectation_cap(&club).is_some());
    }

    #[test]
    fn v1_world_packs_backfill_charters_deterministically() {
        let world = generate_world(&WorldGenConfig::default());
        let mut legacy = serde_json::to_value(world.to_pack()).expect("pack json");
        let clubs = legacy["world"]["clubs"]
            .as_array_mut()
            .expect("clubs array");
        for club in clubs {
            club.as_object_mut().expect("club object").remove("charter");
        }
        let nations = legacy["world"]["nations"]
            .as_array_mut()
            .expect("nations array");
        for nation in nations {
            nation
                .as_object_mut()
                .expect("nation object")
                .remove("regen_quality");
        }
        let json = serde_json::to_string(&legacy).expect("legacy json");
        let first = World::from_json(&json).expect("v1 pack loads");
        let second = World::from_json(&json).expect("v1 pack loads deterministically");
        assert_eq!(first, second);
        assert!(first.nations.iter().all(|nation| nation.regen_quality >= 1));
        assert!((6..=8).contains(
            &first
                .clubs
                .iter()
                .filter(|club| club.charter.is_some())
                .count()
        ));
        first.validate().expect("backfilled world valid");
    }

    #[test]
    fn domestic_only_blocks_foreign_signings_and_uses_domestic_emergency_fallback() {
        use crate::career::{DayReport, TransferNegotiation, TransferNegotiationStatus};
        use crate::market::{SquadRole, SquadShape};
        use crate::TransferTerms;
        use crate::{Game, NewGameConfig};

        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let user_club_id = game.user_club_id;
        if let Some(club) = game.world.clubs.iter_mut().find(|c| c.id == user_club_id) {
            club.charter = Some(ClubCharter::DomesticOnly);
            club.balance = 500_000_000;
            club.wage_budget = 100_000_000;
        }
        let club_nation = game.user_club().nation_id;
        let foreign = game
            .world
            .players
            .iter()
            .find(|player| player.nation_id != club_nation && player.club_id.is_none())
            .cloned()
            .expect("foreign free agent");
        let negotiation = TransferNegotiation {
            id: 1,
            player_id: foreign.id,
            player_name: foreign.name.clone(),
            from_club_id: None,
            from_club_name: "Free agent".to_string(),
            to_club_id: user_club_id,
            submitted_on: game.date,
            decision_on: game.date,
            status: TransferNegotiationStatus::Pending,
            terms: TransferTerms {
                fee: 0,
                wage: 20_000,
                contract_years: 2,
                role: SquadRole::Rotation,
                sell_on_pct: 0,
                release_clause: None,
            },
            counter_terms: None,
            message: String::new(),
            pre_contract: false,
        };
        let verdict = game.evaluate_transfer_request(&negotiation, &foreign);
        match verdict {
            crate::career::TransferVerdict::Reject(message) => {
                assert!(message.to_lowercase().contains("domestic only"))
            }
            other => panic!("expected domestic-only rejection, got {other:?}"),
        }
        let _ = DayReport::new(game.date, game.date);

        // Strip an AI DomesticOnly club bare, then confirm the emergency
        // fallback restores a domestic squad without foreign imports.
        let ai_club_id = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != user_club_id)
            .map(|club| club.id)
            .expect("ai club");
        let ai_nation = game
            .world
            .club(ai_club_id)
            .map(|club| club.nation_id)
            .expect("club");
        if let Some(club) = game.world.clubs.iter_mut().find(|c| c.id == ai_club_id) {
            club.charter = Some(ClubCharter::DomesticOnly);
        }
        game.world
            .players
            .retain(|player| player.club_id != Some(ai_club_id));
        game.ensure_roster_minimums();
        let shape = SquadShape::from_world(&game.world, ai_club_id);
        assert!(shape.goalkeepers >= 2, "keepers {}", shape.goalkeepers);
        assert!(shape.size >= 16, "squad size {}", shape.size);
        assert!(game
            .world
            .players_of_club(ai_club_id)
            .all(|player| player.nation_id == ai_nation));
        game.validate().expect("domestic fallback state valid");
        let _ = SquadRole::KeyPlayer;
    }

    #[test]
    fn academy_factory_favours_u23_sales_at_1_8x_value() {
        use crate::career::{TransferNegotiation, TransferNegotiationStatus};
        use crate::market::{contract_demand, player_value, SquadRole};
        use crate::TransferTerms;
        use crate::{Game, NewGameConfig};

        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let seller_id = 2u32;
        let seller = game.world.club(seller_id).expect("seller").clone();
        if let Some(club) = game.world.clubs.iter_mut().find(|c| c.id == seller_id) {
            club.charter = Some(ClubCharter::AcademyFactory);
            club.reputation = 15;
        }
        if let Some(user) = game
            .world
            .clubs
            .iter_mut()
            .find(|c| c.id == game.user_club_id)
        {
            user.balance = 500_000_000;
            user.wage_budget = 100_000_000;
            user.reputation = 18;
        }
        let seller_nation = seller.nation_id;
        let player = game
            .world
            .senior_players_of_club(seller_id)
            .filter(|player| player.age <= 23)
            .find(|player| player.nation_id == seller_nation)
            .cloned()
            .expect("u23 seller player");
        let value = player_value(&player).max(1);
        let demand = contract_demand(&player, game.user_club(), SquadRole::KeyPlayer);
        let negotiation = TransferNegotiation {
            id: 1,
            player_id: player.id,
            player_name: player.name.clone(),
            from_club_id: Some(seller_id),
            from_club_name: seller.name.clone(),
            to_club_id: game.user_club_id,
            submitted_on: game.date,
            decision_on: game.date,
            status: TransferNegotiationStatus::Pending,
            terms: TransferTerms {
                fee: (value as f64 * 1.5).round() as i64,
                wage: demand.max(1_000),
                contract_years: 3,
                role: SquadRole::KeyPlayer,
                sell_on_pct: 0,
                release_clause: None,
            },
            counter_terms: None,
            message: String::new(),
            pre_contract: false,
        };
        let verdict = game.evaluate_transfer_request(&negotiation, &player);
        match verdict {
            crate::career::TransferVerdict::Reject(message) => {
                assert!(
                    message.contains("far below") || message.contains("interest"),
                    "lowball should be rejected or countered, got {message}"
                );
            }
            crate::career::TransferVerdict::Counter(terms, _) => {
                assert!(terms.fee as f64 >= value as f64 * 1.7);
            }
            crate::career::TransferVerdict::Accept => {
                panic!("academy factory should not accept 1.5x value for a U23 star")
            }
        }
        // Helper constants confirm the intake and U21 development boosts.
        let mut factory_club = seller;
        factory_club.charter = Some(ClubCharter::AcademyFactory);
        assert!(youth_intake_quality_multiplier(&factory_club) > 1.0);
        assert!(u21_development_multiplier(&factory_club, 20) > 1.0);
        assert_eq!(u21_development_multiplier(&factory_club, 24), 1.0);
    }

    #[test]
    fn fan_owned_locks_premium_pricing_and_boosts_attendance() {
        use crate::finance::{attendance_for_fixture, TicketPricingPolicy};
        use crate::{Game, NewGameConfig};
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let user_club_id = game.user_club_id;
        if let Some(club) = game.world.clubs.iter_mut().find(|c| c.id == user_club_id) {
            club.charter = Some(ClubCharter::FanOwned);
        }
        game.set_ticket_pricing(TicketPricingPolicy::Premium)
            .expect_err("fan owned clubs cannot pick premium");
        assert_eq!(game.ticket_pricing(), TicketPricingPolicy::Standard);
        game.set_ticket_pricing(TicketPricingPolicy::Low)
            .expect("low pricing allowed");
        assert_eq!(game.ticket_pricing(), TicketPricingPolicy::Low);

        let home = game.user_club().clone();
        let away = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != home.id)
            .cloned()
            .expect("away club");
        let mut plain = home.clone();
        plain.charter = None;
        let fan_attendance =
            attendance_for_fixture(&home, &away, 42, TicketPricingPolicy::Standard);
        let plain_attendance =
            attendance_for_fixture(&plain, &away, 42, TicketPricingPolicy::Standard);
        assert!(fan_attendance > plain_attendance);
        assert!(home_morale_dip_multiplier(&home, true) < 1.0);
    }

    #[test]
    fn galactico_commercial_and_board_pressure_are_stricter() {
        use crate::{Game, NewGameConfig};
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let club_id = 40u32; // lower-reputation top-flight club
        let mut club = game.world.club(club_id).expect("club").clone();
        club.charter = None;
        let baseline = crate::finance::annual_commercial_baseline(&game.world, &club);
        club.charter = Some(ClubCharter::GalacticoAmbition);
        let boosted = crate::finance::annual_commercial_baseline(&game.world, &club);
        let ratio = boosted as f64 / baseline as f64;
        assert!((ratio - 1.08).abs() < 0.01, "ratio {ratio}");
        assert!(board_expectation_cap(&club).is_some());
        let cap = board_expectation_cap(&club).expect("cap");
        let table_club = game
            .world
            .clubs
            .iter_mut()
            .find(|c| c.id == club_id)
            .expect("club");
        table_club.charter = Some(ClubCharter::GalacticoAmbition);
        let expected = game.board_expectation_for_club(club_id);
        assert!(expected <= cap);
    }
}
