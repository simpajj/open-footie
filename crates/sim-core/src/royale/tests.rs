use super::*;
use crate::attributes::Position;
use crate::royale::config::{
    BUY_COST, COIN_CAP, FIRST_ROUND_COINS, FREEZE_COST, REFRESH_COST, SELL_REWARD,
    TIER_COPY_LIMITS, TIER_UPGRADE_BASE_COSTS,
};

fn chosen_lobby(seed: u64) -> Lobby {
    let mut lobby = Lobby::new(seed);
    lobby.select_manager(0).expect("select manager");
    lobby
}

fn total_owned_copies(manager: &Manager) -> u32 {
    manager
        .cards
        .values()
        .filter(|card| !card.is_dreg())
        .map(|card| if card.in_form { 3 } else { 1 })
        .sum::<u32>()
        + manager.shop.len() as u32
}

fn conserved_total(lobby: &Lobby) -> u32 {
    lobby.pool.total_remaining() + lobby.managers.iter().map(total_owned_copies).sum::<u32>()
}

#[test]
fn rotating_five_of_eight_active_tribes_filter_the_pool() {
    for seed in [1u64, 7, 42, 99, 12345] {
        let lobby = Lobby::new(seed);
        assert_eq!(lobby.active_tribes.len(), 5);
        assert_eq!(lobby.banned_tribes.len(), 3);
        let mut all: Vec<Tribe> = lobby
            .active_tribes
            .iter()
            .chain(lobby.banned_tribes.iter())
            .copied()
            .collect();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 8);
        assert_eq!(lobby.pool.total_initial(), {
            let active = &lobby.active_tribes;
            CARD_POOL
                .iter()
                .filter(|def| cards::card_in_active_pool(def, active))
                .map(|def| TIER_COPY_LIMITS[usize::from(def.tier - 1)])
                .sum::<u32>()
        });
        for def in CARD_POOL.iter() {
            let expected = if cards::card_in_active_pool(def, &lobby.active_tribes) {
                TIER_COPY_LIMITS[usize::from(def.tier - 1)]
            } else {
                0
            };
            assert_eq!(lobby.pool.initial_copies(def.id), expected, "{}", def.id);
        }
        // No banned tribe card appears in any manager shop.
        for def_id in lobby
            .managers
            .iter()
            .flat_map(|manager| manager.shop.iter())
        {
            let def = card_def(def_id).expect("offer def");
            if let Some(tribe) = def.tribe {
                assert!(lobby.active_tribes.contains(&tribe));
            }
        }
    }
}

#[test]
fn shared_pool_copy_limits_and_returns_on_sell_and_elimination() {
    let mut lobby = chosen_lobby(42);
    let human_idx = lobby.human_index().expect("human");
    assert_eq!(conserved_total(&lobby), lobby.pool.total_initial());
    let owned_cards: u32 = lobby
        .managers
        .iter()
        .map(|manager| {
            manager
                .cards
                .values()
                .filter(|card| !card.is_dreg())
                .map(|card| if card.in_form { 3 } else { 1 })
                .sum::<u32>()
        })
        .sum();
    let shop_offers: u32 = lobby
        .managers
        .iter()
        .map(|manager| manager.shop.len() as u32)
        .sum();
    assert_eq!(
        lobby.pool.total_remaining() + owned_cards + shop_offers,
        lobby.pool.total_initial()
    );

    // Copy limits per tier are present in the initial pool.
    for def in CARD_POOL.iter() {
        if cards::card_in_active_pool(def, &lobby.active_tribes) {
            assert_eq!(
                lobby.pool.initial_copies(def.id),
                TIER_COPY_LIMITS[usize::from(def.tier - 1)]
            );
        }
    }

    // Buy the first offer and then sell it: the copy returns to the pool.
    lobby.managers[human_idx].coins = BUY_COST;
    let offer = lobby.managers[human_idx].shop[0].clone();
    let before_pool = lobby.pool.remaining(&offer);
    lobby
        .buy_card(0, BuyPlacement::Auto)
        .expect("buy first offer");
    assert_eq!(lobby.pool.remaining(&offer), before_pool);
    assert_eq!(conserved_total(&lobby), lobby.pool.total_initial());
    let owned_id = lobby.managers[human_idx]
        .cards
        .values()
        .find(|card| card.def_id == offer)
        .map(|card| card.id)
        .expect("bought card");
    lobby.sell_card(owned_id).expect("sell card");
    assert_eq!(lobby.pool.remaining(&offer), before_pool + 1);
    assert_eq!(lobby.managers[human_idx].coins, SELL_REWARD);
    assert_eq!(conserved_total(&lobby), lobby.pool.total_initial());
    // Starter count is always 11 after selling.
    assert_eq!(lobby.managers[human_idx].starters.len(), 11);

    // Elimination returns every drafted card plus unbought shop offers.
    lobby.managers[human_idx].coins = BUY_COST;
    let offer2 = lobby.managers[human_idx].shop[0].clone();
    lobby.buy_card(0, BuyPlacement::Auto).expect("buy again");
    let before_elim = lobby.pool.remaining(&offer2);
    let shop_count = lobby.managers[human_idx].shop.len() as u32;
    lobby
        .eliminate_manager(human_idx, 8)
        .expect("eliminate manager");
    assert!(!lobby.managers[human_idx].alive);
    assert!(lobby.managers[human_idx].cards.is_empty());
    assert_eq!(
        lobby.pool.remaining(&offer2),
        before_elim
            + 1
            + lobby.managers[human_idx]
                .shop
                .iter()
                .filter(|id| **id == offer2)
                .count() as u32
    );
    assert_eq!(lobby.managers[human_idx].shop.len(), 0);
    // All shop offers from the eliminated manager were returned.
    assert_eq!(
        lobby.pool.total_remaining()
            + lobby
                .managers
                .iter()
                .filter(|manager| manager.alive)
                .map(total_owned_copies)
                .sum::<u32>(),
        lobby.pool.total_initial()
    );
    let _ = shop_count;
}

#[test]
fn exact_duplicate_triple_fuses_in_form_and_offers_tier_plus_one_discover() {
    let mut lobby = chosen_lobby(7);
    let human_idx = lobby.human_index().expect("human");
    // Pick an active Tier-1 card and stage three shop copies of it.
    let def = CARD_POOL
        .iter()
        .find(|def| def.tier == 1 && cards::card_in_active_pool(def, &lobby.active_tribes))
        .expect("tier 1 card");
    let def_id = def.id.to_string();
    let normal = CardInstance::new(9999, def);
    // Clear any already-offered copies to keep pool accounting simple.
    let old_shop = std::mem::take(&mut lobby.managers[human_idx].shop);
    for id in &old_shop {
        lobby.pool.return_copies(id, 1);
    }
    // Stage three copies exactly as if rolled into the shop.
    assert!(lobby.pool.remaining(&def_id) >= 3);
    for _ in 0..3 {
        assert!(lobby.pool.take(&def_id, 1));
        lobby.managers[human_idx].shop.push(def_id.clone());
    }
    lobby.managers[human_idx].coins = 9;
    lobby.buy_card(0, BuyPlacement::Auto).expect("buy copy 1");
    lobby.buy_card(0, BuyPlacement::Auto).expect("buy copy 2");
    assert_eq!(
        lobby.managers[human_idx]
            .cards
            .values()
            .filter(|card| card.def_id == def_id && !card.in_form)
            .count(),
        2
    );
    assert!(lobby.managers[human_idx].pending_discovers.is_empty());

    lobby.buy_card(0, BuyPlacement::Auto).expect("buy copy 3");
    let golden: Vec<_> = lobby.managers[human_idx]
        .cards
        .values()
        .filter(|card| card.def_id == def_id && card.in_form)
        .collect();
    assert_eq!(golden.len(), 1, "triple should fuse into one In-Form card");
    assert_eq!(
        lobby.managers[human_idx]
            .cards
            .values()
            .filter(|card| card.def_id == def_id && !card.in_form)
            .count(),
        0
    );
    let golden = golden[0];
    assert!(golden.overall() > normal.overall());
    for (before, after) in normal
        .attributes
        .values()
        .iter()
        .zip(golden.attributes.values().iter())
    {
        assert!(after >= before);
        assert!(*after <= 20);
    }
    // In-form attribute boost is +3 to every attribute (plus doubled passive).
    let expected_finishing = (normal.attributes.finishing as i16
        + 3
        + def
            .passive_kind
            .attr_bonuses()
            .iter()
            .filter(|(attr, _)| *attr == AttrId::Finishing)
            .map(|(_, amount)| i16::from(*amount))
            .sum::<i16>())
    .min(20) as u8;
    assert_eq!(golden.attributes.finishing, expected_finishing);

    // Triple fusion grants a Discover from min(6, scout_tier + 1) = Tier 2.
    let discover = lobby.managers[human_idx]
        .pending_discovers
        .front()
        .expect("triple discover");
    assert_eq!(discover.source, DiscoverSource::TripleFusion);
    assert_eq!(discover.tier, 2);
    assert_eq!(discover.choices.len(), 3);
    assert!(discover
        .choices
        .iter()
        .all(|id| card_def(id).is_some_and(|def| def.tier == 2)));

    let choice_def = discover.choices[0].clone();
    let before = lobby.pool.remaining(&choice_def);
    lobby.claim_discover(0).expect("claim discover");
    assert_eq!(lobby.pool.remaining(&choice_def), before - 1);
    assert!(lobby.managers[human_idx].pending_discovers.is_empty());
    assert!(lobby.managers[human_idx]
        .cards
        .values()
        .any(|card| card.def_id == choice_def));
}

#[test]
fn flat_economy_and_scout_upgrade_cost_decay() {
    let mut lobby = chosen_lobby(42);
    let human_idx = lobby.human_index().expect("human");
    {
        let manager = &mut lobby.managers[human_idx];
        assert_eq!(manager.coins, FIRST_ROUND_COINS);
        assert_eq!(manager.coins, 3);
        assert_eq!(manager.scout_tier, 1);
        // Base cost T1->T2 is 5.
        assert_eq!(manager.effective_upgrade_cost(), TIER_UPGRADE_BASE_COSTS[1]);
        assert_eq!(manager.shop_frozen, false);
    }
    // Refresh costs 1 coin (unless Wheel-Dealer; pick a seed/hero that isn't).
    if lobby.managers[human_idx].hero != HeroId::WheelDealer {
        lobby.refresh_shop().expect("refresh");
        assert_eq!(lobby.managers[human_idx].coins, 2);
        assert_eq!(REFRESH_COST, 1);
    } else {
        // With Wheel-Dealer the first refresh is free.
        lobby.refresh_shop().expect("free refresh");
        assert_eq!(lobby.managers[human_idx].coins, 3);
    }
    // Freeze/unfreeze cost 0.
    let before = lobby.managers[human_idx].coins;
    lobby.toggle_freeze().expect("freeze");
    assert!(lobby.managers[human_idx].shop_frozen);
    lobby.toggle_freeze().expect("unfreeze");
    assert!(!lobby.managers[human_idx].shop_frozen);
    assert_eq!(lobby.managers[human_idx].coins, before);
    assert_eq!(FREEZE_COST, 0);

    // Buy costs 3 and sell gives 1.
    lobby.managers[human_idx].coins = 3;
    let offer = lobby.managers[human_idx].shop[0].clone();
    lobby.buy_card(0, BuyPlacement::Auto).expect("buy");
    assert_eq!(lobby.managers[human_idx].coins, 0);
    assert_eq!(BUY_COST, 3);
    let card_id = lobby.managers[human_idx]
        .cards
        .values()
        .find(|card| card.def_id == offer)
        .map(|card| card.id)
        .unwrap();
    lobby.sell_card(card_id).expect("sell");
    assert_eq!(lobby.managers[human_idx].coins, 1);
    assert_eq!(SELL_REWARD, 1);

    // Round start decays upgrade cost by 1 and pays escalating income.
    let human = &mut lobby.managers[human_idx];
    human.coins = 0;
    human.upgrade_cost = TIER_UPGRADE_BASE_COSTS[1];
    lobby.advance_to_next_round().expect("advance round");
    assert_eq!(lobby.round, 2);
    assert_eq!(
        lobby.managers[human_idx].effective_upgrade_cost(),
        TIER_UPGRADE_BASE_COSTS[1] - 1
    );
    assert_eq!(lobby.managers[human_idx].coins, round_income(2));
    assert_eq!(round_income(1), 3);
    assert_eq!(round_income(2), 4);
    assert_eq!(round_income(20), COIN_CAP);

    // Upgrading resets to the new tier's base cost; paying uses the decayed cost.
    let cost = lobby.managers[human_idx].effective_upgrade_cost();
    lobby.managers[human_idx].coins = cost;
    lobby.upgrade_scout_tier().expect("upgrade");
    assert_eq!(lobby.managers[human_idx].scout_tier, 2);
    assert_eq!(lobby.managers[human_idx].coins, 0);
    assert_eq!(
        lobby.managers[human_idx].effective_upgrade_cost(),
        TIER_UPGRADE_BASE_COSTS[2]
    );

    // Cost never decays below 0.
    lobby.managers[human_idx].upgrade_cost = 1;
    lobby.advance_to_next_round().expect("advance");
    assert_eq!(lobby.managers[human_idx].upgrade_cost, 0);
    lobby.advance_to_next_round().expect("advance");
    assert_eq!(lobby.managers[human_idx].upgrade_cost, 0);
    assert_eq!(lobby.managers[human_idx].effective_upgrade_cost(), 0);
}

#[test]
fn headless_full_ai_lobby_produces_single_winner() {
    for seed in [1u64, 42] {
        let lobby = simulate_full_ai_lobby(seed);
        assert_eq!(lobby.status, LobbyStatus::Finished, "seed {seed}");
        assert!(lobby.winner_id.is_some(), "seed {seed}");
        let alive: Vec<&Manager> = lobby.managers.iter().filter(|m| m.alive).collect();
        assert_eq!(alive.len(), 1, "seed {seed} should end with one survivor");
        assert_eq!(alive[0].placement, Some(1));
        assert!(alive[0].hp > 0, "seed {seed} winner must have positive HP");
        for manager in lobby.managers.iter().filter(|m| !m.alive) {
            assert!(
                manager.hp <= 0,
                "seed {seed}: {} was eliminated with {} HP",
                manager.name,
                manager.hp
            );
        }
        let winner = lobby
            .managers
            .iter()
            .find(|m| m.id == lobby.winner_id.unwrap())
            .unwrap();
        assert_eq!(winner.placement, Some(1));
        let mut placements: Vec<u32> = lobby
            .managers
            .iter()
            .map(|manager| manager.placement.expect("everyone placed"))
            .collect();
        placements.sort_unstable();
        assert_eq!(placements, vec![1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(lobby.rounds_played >= 1);
        assert!(
            lobby.rounds_played < crate::royale::config::MAX_LOBBY_ROUNDS,
            "seed {seed} should finish naturally before the safety cap"
        );
        // Shared pool conservation holds after the entire run.
        assert_eq!(conserved_total(&lobby), lobby.pool.total_initial());
    }
}

#[test]
fn wonderkid_grows_after_round_and_hero_powers_work() {
    let mut lobby = chosen_lobby(42);
    let human_idx = lobby.human_index().unwrap();
    // Force Youth Guru for deterministic hero-power test.
    lobby.managers[human_idx].hero = HeroId::YouthGuru;
    lobby.managers[human_idx].hero_power_used_this_round = false;
    lobby.managers[human_idx].coins = 3;
    // Find a Wonderkid card and add it directly to the roster.
    let wonder_def = CARD_POOL
        .iter()
        .find(|def| def.tribe == Some(Tribe::Wonderkids))
        .unwrap();
    let card_id = lobby.next_instance_id;
    lobby.next_instance_id += 1;
    let mut card = CardInstance::new(card_id, wonder_def);
    let before = card.attributes;
    lobby.managers[human_idx]
        .cards
        .insert(card_id, card.clone());
    lobby.managers[human_idx].bench[0] = Some(card_id);
    lobby.trigger_hero_power(Some(card_id)).expect("youth guru");
    assert_eq!(lobby.managers[human_idx].coins, 2);
    assert!(lobby.managers[human_idx].hero_power_used_this_round);
    card = lobby.managers[human_idx].cards[&card_id].clone();
    assert_ne!(before, card.attributes);
    assert!(lobby.trigger_hero_power(Some(card_id)).is_err());

    // Wonderkids grow by +1 key attribute after a round kept in the squad.
    let before_growth = card.attributes;
    lobby.advance_to_next_round().expect("advance");
    let after_growth = lobby.managers[human_idx].cards[&card_id].attributes;
    assert!(after_growth
        .values()
        .iter()
        .zip(before_growth.values().iter())
        .any(|(a, b)| a > b));
    assert_eq!(lobby.managers[human_idx].cards[&card_id].growth_level, 1);
}

#[test]
fn card_pool_has_expected_tribes_tiers_and_neutral_keeper_coverage() {
    assert_eq!(CARD_POOL.len(), 90);
    for tribe in Tribe::ALL {
        let cards: Vec<_> = CARD_POOL
            .iter()
            .filter(|def| def.tribe == Some(tribe))
            .collect();
        assert!((10..=12).contains(&cards.len()), "{tribe:?}");
        for tier in 1..=6 {
            assert!(
                cards.iter().any(|def| def.tier == tier),
                "{tribe:?} tier {tier}"
            );
        }
    }
    let neutral: Vec<_> = CARD_POOL.iter().filter(|def| def.tribe.is_none()).collect();
    assert!(neutral.len() >= 8);
    assert!(
        neutral
            .iter()
            .filter(|def| def.position == Position::Goalkeeper)
            .count()
            >= 3
    );
    for def in CARD_POOL.iter() {
        assert!((1..=6).contains(&def.tier));
        assert!(def.base_attributes.first_invalid().is_none());
        assert!(!def.trait_tag.is_empty());
        assert!(!def.passive().is_empty());
        assert!(!def.passive_in_form().is_empty());
    }
}

#[test]
fn freeze_persists_unbought_offers_for_one_round() {
    let mut lobby = chosen_lobby(42);
    let human_idx = lobby.human_index().unwrap();
    let offers_before = lobby.managers[human_idx].shop.clone();
    assert!(!offers_before.is_empty());
    lobby.toggle_freeze().expect("freeze");
    assert!(lobby.managers[human_idx].shop_frozen);
    lobby.advance_to_next_round().expect("advance");
    assert_eq!(lobby.managers[human_idx].shop, offers_before);
    assert!(!lobby.managers[human_idx].shop_frozen);
    assert_eq!(conserved_total(&lobby), lobby.pool.total_initial());
}

#[test]
fn hero_powers_match_their_descriptions() {
    // Gaffer: +5 max HP at lobby start.
    let (gaffer_lobby, gaffer_idx) = (0..200u64)
        .find_map(|seed| {
            let mut lobby = Lobby::new(seed);
            let idx = lobby
                .hero_choices
                .iter()
                .position(|hero| *hero == HeroId::Gaffer)?;
            lobby.select_manager(idx).ok()?;
            let human_idx = lobby.human_index().unwrap();
            Some((lobby, human_idx))
        })
        .expect("some seed offers Gaffer");
    assert_eq!(gaffer_lobby.managers[gaffer_idx].max_hp, 35);
    assert_eq!(gaffer_lobby.managers[gaffer_idx].hp, 35);

    // Wheel-Dealer: first refresh each round is free.
    let mut lobby = chosen_lobby(42);
    let idx = lobby.human_index().unwrap();
    {
        let manager = &mut lobby.managers[idx];
        manager.hero = HeroId::WheelDealer;
        manager.coins = 1;
        manager.free_refresh_used = false;
        manager.shop_frozen = false;
    }
    lobby.refresh_shop().expect("free refresh");
    assert_eq!(lobby.managers[idx].coins, 1);
    assert!(lobby.managers[idx].free_refresh_used);
    lobby.refresh_shop().expect("paid refresh");
    assert_eq!(lobby.managers[idx].coins, 0);

    // Talent Spotter: 4 Discover choices; Boardroom Fixer: 1 Coin cheaper.
    lobby.managers[idx].hero = HeroId::TalentSpotter;
    assert_eq!(lobby.managers[idx].discover_choice_count(), 4);
    lobby.managers[idx].hero = HeroId::BoardroomFixer;
    lobby.managers[idx].upgrade_cost = 5;
    assert_eq!(lobby.managers[idx].effective_upgrade_cost(), 4);

    // Scout Master: 3-Coin Discover from current Scout Tier.
    lobby.managers[idx].hero = HeroId::ScoutMaster;
    lobby.managers[idx].coins = 3;
    lobby.managers[idx].hero_power_used_this_round = false;
    lobby.managers[idx].pending_discovers.clear();
    lobby.trigger_hero_power(None).expect("scout master");
    assert_eq!(lobby.managers[idx].coins, 0);
    let discover = lobby.managers[idx].pending_discovers.front().unwrap();
    assert_eq!(discover.source, DiscoverSource::ScoutMaster);
    assert_eq!(discover.tier, 1);
    assert_eq!(discover.choices.len(), 3);
    lobby.claim_discover(0).expect("claim scout discover");

    // Tactician: swap an owned card for a random card of the same Scout Tier.
    lobby.managers[idx].hero = HeroId::Tactician;
    lobby.managers[idx].coins = 3;
    lobby.managers[idx].shop_frozen = false;
    // Buy a Tier 1 card to have a normal drafted player to swap.
    let tier_one_offer = lobby.managers[idx]
        .shop
        .iter()
        .position(|def_id| card_def(def_id).is_some_and(|def| def.tier == 1))
        .expect("a tier 1 offer exists");
    lobby
        .buy_card(tier_one_offer, BuyPlacement::Auto)
        .expect("buy tier 1");
    let old_id = lobby.managers[idx]
        .cards
        .values()
        .find(|card| !card.is_dreg() && card.tier() == 1 && !card.in_form)
        .map(|card| card.id)
        .expect("drafted tier 1 card");
    lobby.managers[idx].coins = 1;
    lobby.managers[idx].hero_power_used_this_round = false;
    lobby
        .trigger_hero_power(Some(old_id))
        .expect("tactician swap");
    assert_eq!(lobby.managers[idx].coins, 0);
    assert!(!lobby.managers[idx].cards.contains_key(&old_id));
    assert!(lobby.managers[idx]
        .cards
        .values()
        .any(|card| !card.is_dreg() && card.tier() == 1 && card.id != old_id));

    // Hoarder: next sale this round earns 2 Coins.
    lobby.managers[idx].hero = HeroId::Hoarder;
    lobby.managers[idx].coins = 0;
    lobby.managers[idx].hero_power_used_this_round = false;
    lobby.managers[idx].hoarder_armed = false;
    lobby.trigger_hero_power(None).expect("hoarder arm");
    assert!(lobby.managers[idx].hoarder_armed);
    let sell_id = lobby.managers[idx]
        .cards
        .values()
        .find(|card| !card.is_dreg())
        .map(|card| card.id)
        .expect("card to sell");
    lobby.sell_card(sell_id).expect("hoarder sale");
    assert_eq!(lobby.managers[idx].coins, 2);
    assert!(!lobby.managers[idx].hoarder_armed);
}

#[test]
fn sudden_death_damage_escalates_from_round_11() {
    use super::config::{match_damage_for_round, sudden_death_bonus};
    assert_eq!(sudden_death_bonus(10), 0);
    assert_eq!(sudden_death_bonus(11), 1);
    assert_eq!(sudden_death_bonus(15), 5);
    assert_eq!(match_damage_for_round(3, 2, false, 10), 5);
    assert_eq!(match_damage_for_round(3, 2, false, 11), 6);
    assert_eq!(match_damage_for_round(6, 1, false, 14), 11);
    assert_eq!(match_damage_for_round(6, 1, true, 14), 0);
    assert_eq!(match_damage_for_round(6, 1, true, 15), 1);
}
