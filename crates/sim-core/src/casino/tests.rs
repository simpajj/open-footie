//! Casino Mode unit tests.

use std::collections::BTreeMap;

use crate::attributes::Position;
use crate::casino::archetypes::{archetype_def, StarterArchetype, FIRST_NAMES, LAST_NAMES};
use crate::casino::challenges::{challenge_def, evaluate_challenges, ChallengeId};
use crate::casino::engine::{
    CalloutIntensity, CalloutKind, CasinoRuntime, FEVER_COOLDOWN_MINUTES, FEVER_DURATION_MINUTES,
};
use crate::casino::modifiers::{BoosterKind, RunModifier};
use crate::casino::opponent::{build_opponent, BossKind};
use crate::casino::perks::{
    all_perks, evolution_for_base, perk_def, perk_stats, perk_unlocked, ready_evolutions,
    CasinoMatchModifiers, PerkId, PerkRarity, PerkStats, EVOLUTION_RECIPES,
};
use crate::casino::run::{
    draft_rarity_multiplier, record_hall_of_fame, start_run, start_run_with_modifiers, CasinoMeta,
    CasinoRun, MutationOutcome, PackTier, RunPhase, TonicKind,
};
use crate::casino::soak::{run_casino_soak, CasinoSoakOptions};
use crate::match_engine::{
    Formation, Marking, MatchConfig, MatchEvent, MatchReport, MatchSession, MatchStats, MatchTeam,
    Mentality, PassingStyle, Pressing, Tactics, TeamMatchStats, TeamSide,
};
use crate::Zone;

fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn casino_modifiers(stats: PerkStats, perks: &[(PerkId, u8)]) -> CasinoMatchModifiers {
    CasinoMatchModifiers {
        user_side: TeamSide::Home,
        match_number: 1,
        boss_kind: None,
        boss_gimmick: None,
        boss_start_goal_advantage: 0,
        boss_keeper_boost: 0.0,
        boss_counter_bonus: 0.0,
        stats,
        active_perks: perks.to_vec(),
        u21_player_ids: Vec::new(),
        u21_bonus: stats.u21_all_stats_bonus,
        archetype: None,
        run_modifiers: Default::default(),
        active_booster: None,
    }
}

fn aggressive_tactics() -> Tactics {
    Tactics::with_marking(
        Formation::FourThreeThree,
        Mentality::Overload,
        PassingStyle::Mixed,
        Pressing::High,
        Marking::Mixed,
    )
}

fn merged_stats(perks: &[(PerkId, u8)]) -> PerkStats {
    let mut stats = PerkStats::default();
    for (perk, level) in perks {
        stats.merge(&perk_stats(*perk, *level));
    }
    stats
}

fn fake_report(run: &CasinoRun, home_goals: u8, away_goals: u8, yellow_cards: u16) -> MatchReport {
    let scorer = run.starters.first().copied().unwrap_or(1);
    let mut events = Vec::new();
    if home_goals > 0 {
        events.push(MatchEvent::Goal {
            ctx: crate::match_engine::EventContext::new(10, Zone::KICKOFF, Some(TeamSide::Home)),
            scorer,
            assist: None,
            score: (1, 0),
            xg: 0.5,
        });
    }
    if away_goals > 0 {
        events.push(MatchEvent::Goal {
            ctx: crate::match_engine::EventContext::new(20, Zone::KICKOFF, Some(TeamSide::Away)),
            scorer: 999_999,
            assist: None,
            score: (home_goals.min(1), 1),
            xg: 0.4,
        });
    }
    MatchReport {
        seed: 99,
        home_club_id: 1,
        away_club_id: 2,
        home_name: "Casino XI".to_string(),
        away_name: "Rivals".to_string(),
        home_goals,
        away_goals,
        minute: 90,
        finished: true,
        events,
        stats: MatchStats {
            home: TeamMatchStats {
                yellow_cards,
                average_stamina_end: 78.0,
                ..TeamMatchStats::default()
            },
            away: TeamMatchStats {
                average_stamina_end: 78.0,
                ..TeamMatchStats::default()
            },
        },
        extra_time: false,
        shootout: None,
    }
}

#[test]
fn all_24_base_perks_scale_cleanly_from_level_1_to_5() {
    let base: Vec<PerkId> = PerkId::ALL
        .into_iter()
        .filter(|perk| !perk.is_evolved())
        .collect();
    assert_eq!(base.len(), 24);
    assert_eq!(PerkId::ALL.len(), 32);
    assert_eq!(all_perks().len(), 32);
    for perk in base {
        let def = perk_def(perk);
        assert_eq!(def.max_level, 5, "{} max level", def.name);
        let mut previous = perk_stats(perk, 1);
        assert_ne!(
            previous,
            PerkStats::default(),
            "{} must do something",
            def.name
        );
        for level in 2..=5 {
            let current = perk_stats(perk, level);
            assert_ne!(
                current,
                previous,
                "{} must scale from level {} to {}",
                def.name,
                level - 1,
                level
            );
            assert!(current != PerkStats::default());
            previous = current;
        }
    }
    let evolved: Vec<PerkId> = PerkId::ALL
        .into_iter()
        .filter(|perk| perk.is_evolved())
        .collect();
    assert_eq!(evolved.len(), 8);
    for perk in evolved {
        let def = perk_def(perk);
        assert_eq!(def.max_level, 1);
        assert_eq!(def.rarity, PerkRarity::Evolved);
        assert_ne!(perk_stats(perk, 1), PerkStats::default());
    }
}

#[test]
fn all_8_evolutions_trigger_when_core_is_5_and_catalyst_is_owned() {
    assert_eq!(EVOLUTION_RECIPES.len(), 8);
    for recipe in EVOLUTION_RECIPES {
        assert!(evolution_for_base(recipe.core).is_some());
        assert!(evolution_for_base(recipe.catalyst).is_some());
        let mut levels = BTreeMap::new();
        levels.insert(recipe.core, 4);
        levels.insert(recipe.catalyst, 1);
        assert!(ready_evolutions(&levels).is_empty());
        levels.insert(recipe.core, 5);
        let ready = ready_evolutions(&levels);
        assert!(ready.iter().any(|entry| entry.evolved == recipe.evolved));

        let mut meta = CasinoMeta::default();
        let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 7).expect("run");
        // Fuse only the recipe under test so independent pairs do not collide.
        run.perks.clear();
        run.perks.insert(recipe.core, 5);
        run.perks.insert(recipe.catalyst, 1);
        run.phase = RunPhase::PostMatch;
        run.draft_picked = false;
        run.draft_offers = vec![recipe.evolved];
        run.pick_draft_perk(&mut meta, recipe.evolved)
            .expect("evolution pick succeeds");
        assert!(run.perks.contains_key(&recipe.evolved));
        assert!(!run.perks.contains_key(&recipe.core));
        assert!(!run.perks.contains_key(&recipe.catalyst));
        assert_eq!(run.perks[&recipe.evolved], 1);
        assert_eq!(run.evolutions_forged, 1);
        assert!(meta.discovered_perks.contains(&recipe.evolved));
        assert!(meta
            .completed_challenges
            .contains(&ChallengeId::Evolutionist));
    }
}

#[test]
fn challenge_unlocks_and_codex_discovery_track_correctly() {
    assert!(!perk_unlocked(
        PerkId::VampireFang,
        &CasinoMeta::default().completed_challenges
    ));
    assert_eq!(ChallengeId::ALL.len(), 24);
    for challenge in ChallengeId::ALL {
        let mut meta = CasinoMeta::default();
        match challenge {
            ChallengeId::FirstBlood | ChallengeId::DirtyDozen => unreachable!("legacy"),
            ChallengeId::HatTrickHero => meta.lifetime_stats.max_goals_by_player = 3,
            ChallengeId::ComboGod => meta.lifetime_stats.best_peak_combo = 32,
            ChallengeId::Goalfest => meta.lifetime_stats.max_user_goals_in_match = 8,
            ChallengeId::ComebackKid => meta.lifetime_stats.wins_after_trailing_two = 1,
            ChallengeId::BrickWall => meta.lifetime_stats.best_clean_sheets_in_run = 3,
            ChallengeId::Evolutionist => meta.lifetime_stats.evolutions_forged = 1,
            ChallengeId::BossSlayer => {
                meta.lifetime_stats.bosses_beaten.insert(5);
            }
            ChallengeId::GiantKiller => {
                meta.lifetime_stats.bosses_beaten.insert(10);
            }
            ChallengeId::HighRoller => meta.lifetime_stats.best_chips_held = 5_000,
            ChallengeId::CasinoChampion => {
                meta.lifetime_stats.bosses_beaten.insert(15);
            }
            ChallengeId::PaceMerchantsMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::PaceMerchants);
            }
            ChallengeId::SetPieceBruisersMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::SetPieceBruisers);
            }
            ChallengeId::HighRollersMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::HighRollers);
            }
            ChallengeId::TikiTakaMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::TikiTakaArchitects);
            }
            ChallengeId::ChaosCultMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::ChaosCult);
            }
            ChallengeId::WonderkidFactoryMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::WonderkidFactory);
            }
            ChallengeId::TheFortressMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::TheFortress);
            }
            ChallengeId::SixthManSyndicateMastery => {
                meta.lifetime_stats
                    .cleared_archetypes_15
                    .insert(StarterArchetype::SixthManSyndicate);
            }
            ChallengeId::EvolutionMaster => meta.lifetime_stats.max_evolutions_in_run = 3,
            ChallengeId::EndlessAce => meta.lifetime_stats.best_endless_match = 20,
            ChallengeId::HyperRunner => meta.lifetime_stats.hyper_runs_cleared = 1,
            ChallengeId::HighStakesWinner => meta.lifetime_stats.high_stakes_runs_cleared = 1,
            ChallengeId::FlawlessChampion => meta.lifetime_stats.flawless_15_clears = 1,
            ChallengeId::SuddenDeathHero => meta.lifetime_stats.sudden_death_shootout_wins = 1,
        }
        let completed = evaluate_challenges(&mut meta, None);
        assert!(completed.contains(&challenge));
        assert!(meta.completed_challenges.contains(&challenge));
        let def = challenge_def(challenge);
        if let Some(perk) = def.unlock_perk {
            assert!(
                perk_unlocked(perk, &meta.completed_challenges),
                "{} reward perk",
                def.name
            );
        }
        if let Some(archetype) = def.unlock_archetype {
            assert!(meta.archetype_available(archetype));
        }
        if def.unlock_free_reroll {
            assert!(meta.free_shop_rerolls() >= 1);
        }
    }

    // Codex discovery through starter ownership and draft offers.
    let mut meta = CasinoMeta::default();
    assert!(meta.discovered_perks.is_empty());
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 11).expect("run");
    let starter = archetype_def(StarterArchetype::PaceMerchants).starter_perk;
    assert!(meta.discovered_perks.contains(&starter));
    run.phase = RunPhase::PostMatch;
    run.draft_picked = false;
    run.generate_draft_offers(&mut meta);
    assert!(!run.draft_offers.is_empty());
    for offer in &run.draft_offers {
        assert!(meta.discovered_perks.contains(offer));
    }
    let pick = run.draft_offers[0];
    run.pick_draft_perk(&mut meta, pick).expect("draft pick");
    assert!(meta.discovered_perks.contains(&pick));
}

#[test]
fn standard_match_is_bit_for_bit_stable_and_has_no_casino_state() {
    let home = MatchTeam::uniform(1, "Ashford", 14, Tactics::default());
    let away = MatchTeam::uniform(2, "Bramley", 13, Tactics::default());
    let base = MatchConfig::new(4242, home, away);
    let explicit_none = base.clone().with_casino(None);
    let report = crate::match_engine::simulate_match(base.clone()).expect("match");
    let report_none = crate::match_engine::simulate_match(explicit_none).expect("match");
    assert_eq!(report, report_none);
    let serialized = serde_json::to_string(&report).expect("json");
    let hash = fnv1a(&serialized);
    // Fingerprint captured from the pre-Casino engine; any drift here means
    // standard Career Mode math or RNG consumption changed.
    assert_eq!(
        hash, 2_570_414_181_515_228_823,
        "standard match fingerprint changed: {hash}"
    );
    let mut session = MatchSession::new(base).expect("session");
    assert!(session.casino_live().is_none());
    assert!(session.casino_callouts().is_empty());
    assert_eq!(session.max_substitutions(TeamSide::Home), 5);
    session.advance_to(90).expect("finish");
    assert!(session.casino_live().is_none());
}

fn match_with_casino(
    seed: u64,
    home_rating: u8,
    away_rating: u8,
    modifiers: CasinoMatchModifiers,
) -> MatchReport {
    let home = MatchTeam::uniform(1, "Casino XI", home_rating, aggressive_tactics());
    let away = MatchTeam::uniform(2, "Mugs", away_rating, Tactics::default());
    let config = MatchConfig::new(seed, home, away).with_casino(Some(modifiers));
    crate::match_engine::simulate_match(config).expect("casino match")
}

#[test]
fn ghost_striker_turns_woodwork_into_a_goal() {
    let stats = merged_stats(&[(PerkId::GhostStriker, 5), (PerkId::LongShotCannon, 5)]);
    let modifiers = casino_modifiers(stats, &[(PerkId::GhostStriker, 5)]);
    let mut found = None;
    for seed in 1..=80u64 {
        let report = match_with_casino(seed, 17, 8, modifiers.clone());
        let config = MatchConfig::new(
            seed,
            MatchTeam::uniform(1, "Casino XI", 17, aggressive_tactics()),
            MatchTeam::uniform(2, "Mugs", 8, Tactics::default()),
        )
        .with_casino(Some(modifiers.clone()));
        let mut session = MatchSession::new(config).expect("session");
        session.advance_to(90).expect("finish");
        let live = session.casino_live().expect("casino live");
        if live.woodwork_miracles >= 1 {
            found = Some((report, live.clone()));
            break;
        }
    }
    let (report, live) = found.expect("a woodwork miracle should occur within 80 seeds");
    assert!(live.woodwork_miracles >= 1);
    assert!(live.callouts.iter().any(|callout| {
        callout.kind == CalloutKind::WoodworkMiracle
            && callout.perk_id == Some(PerkId::GhostStriker)
    }));
    assert!(report.home_goals >= 1);
}

#[test]
fn golden_touch_doubles_goals_and_triggers_fever_time() {
    let stats = perk_stats(PerkId::GoldenTouch, 1);
    let modifiers = casino_modifiers(stats, &[(PerkId::GoldenTouch, 1)]);
    let mut found = None;
    for seed in 1..=40u64 {
        let home = MatchTeam::uniform(1, "Casino XI", 17, aggressive_tactics());
        let away = MatchTeam::uniform(2, "Mugs", 8, Tactics::default());
        let config = MatchConfig::new(seed, home, away).with_casino(Some(modifiers.clone()));
        let report = crate::match_engine::simulate_match(config.clone()).expect("match");
        let mut session = MatchSession::new(config).expect("session");
        session.advance_to(90).expect("finish");
        let live = session.casino_live().expect("casino live");
        if live.double_goals >= 1 {
            found = Some((report, live.clone()));
            break;
        }
    }
    let (report, live) = found.expect("Golden Touch should double a goal within 40 seeds");
    assert!(live.double_goals >= 1);
    assert!(live.fever_triggers >= 1);
    assert!(live.callouts.iter().any(|callout| {
        callout.kind == CalloutKind::DoubleGoal && callout.perk_id == Some(PerkId::GoldenTouch)
    }));
    let goal_events = report
        .events
        .iter()
        .filter(|event| matches!(event, MatchEvent::Goal { ctx, .. } if ctx.side == Some(TeamSide::Home)))
        .count() as u8;
    if goal_events > 0 {
        assert!(
            report.home_goals >= goal_events,
            "double goals must land on the scoreboard"
        );
    }
}

#[test]
fn enforcer_bribes_the_ref_for_the_first_red_card() {
    let mut stats = perk_stats(PerkId::TheEnforcer, 1);
    stats.yellow_multiplier = 8.0;
    stats.foul_multiplier = 3.0;
    let modifiers = casino_modifiers(stats, &[(PerkId::TheEnforcer, 1)]);
    let card_tactics = Tactics::with_marking(
        Formation::FourFourTwo,
        Mentality::Overload,
        PassingStyle::Direct,
        Pressing::High,
        Marking::ManMarking,
    );
    let mut found = None;
    for seed in 1..=160u64 {
        let home = MatchTeam::uniform(1, "Casino XI", 13, card_tactics);
        let away = MatchTeam::uniform(2, "Rivals", 12, Tactics::default());
        let config = MatchConfig::new(seed, home, away).with_casino(Some(modifiers.clone()));
        let mut session = MatchSession::new(config).expect("session");
        session.advance_to(90).expect("finish");
        let live = session.casino_live().expect("casino live");
        if live.bribed_refs >= 1 {
            found = Some(live.clone());
            break;
        }
    }
    let live = found.expect("red card should occur and be negated within 160 seeds");
    assert!(live.bribed_refs >= 1);
    assert!(live.callouts.iter().any(|callout| {
        callout.kind == CalloutKind::BribedRef && callout.perk_id == Some(PerkId::TheEnforcer)
    }));
    assert!(*live.proc_counts.get(&PerkId::TheEnforcer).unwrap_or(&0) >= 1);
}

#[test]
fn combo_and_fever_track_through_the_casino_tick_loop() {
    let stats = merged_stats(&[(PerkId::TikiTakaEngine, 5), (PerkId::ComboShield, 1)]);
    let modifiers = casino_modifiers(
        stats,
        &[(PerkId::TikiTakaEngine, 5), (PerkId::ComboShield, 1)],
    );
    let home = MatchTeam::uniform(1, "Casino XI", 15, aggressive_tactics());
    let away = MatchTeam::uniform(2, "Mugs", 8, Tactics::default());
    let config = MatchConfig::new(7, home, away).with_casino(Some(modifiers));
    let mut session = MatchSession::new(config).expect("session");
    session.advance_to(90).expect("finish");
    let live = session.casino_live().expect("casino live");
    assert!(live.peak_combo_multiplier >= 4);
    assert!(live.fever_triggers >= 1);
    assert!(live
        .callouts
        .iter()
        .any(|callout| callout.kind == CalloutKind::ComboMilestone));
    assert!(live
        .callouts
        .iter()
        .any(|callout| callout.kind == CalloutKind::FeverTriggered));
}

#[test]
fn full_15_match_run_progression_bosses_and_endless_continuation() {
    let mut meta = CasinoMeta::default();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 42).expect("run");
    assert_eq!(run.match_number, 1);
    assert_eq!(run.hearts, 3);
    assert_eq!(run.squad.len(), 18);
    assert_eq!(run.starters.len(), 11);
    assert!(run.perks.contains_key(&PerkId::RocketBoots));
    assert!(run.phase == RunPhase::PreMatch);

    for match_number in 1..=15u32 {
        assert_eq!(run.match_number, match_number);
        let expected_boss = matches!(match_number, 5 | 10 | 15);
        let opponent = run.current_opponent();
        assert_eq!(opponent.boss_kind.is_some(), expected_boss);
        if match_number == 5 {
            assert_eq!(opponent.boss_kind, Some(BossKind::BrickWall));
            assert_eq!(opponent.boss_title.as_deref(), Some("The Brick Wall"));
        }
        if match_number == 10 {
            assert_eq!(opponent.boss_kind, Some(BossKind::SpeedDemons));
        }
        if match_number == 15 {
            assert_eq!(opponent.boss_kind, Some(BossKind::Galacticos));
        }
        let report = fake_report(&run, 2, 0, 1);
        let outcome = run.finish_match(&mut meta, &report, None, None);
        assert!(outcome.match_summary.won);
        assert_eq!(outcome.match_summary.is_boss, expected_boss);
        if match_number == 15 {
            assert!(run.cleared_15);
            assert!(meta.completed_challenges.contains(&ChallengeId::BossSlayer));
            assert!(meta
                .completed_challenges
                .contains(&ChallengeId::GiantKiller));
            assert!(meta
                .completed_challenges
                .contains(&ChallengeId::CasinoChampion));
            assert_eq!(run.phase, RunPhase::AwaitingEndlessChoice);
            assert!(run.advance_next_match(&mut meta).is_err());
            continue;
        }
        if run.phase == RunPhase::PostMatch && !run.draft_picked {
            if let Some(offer) = run.draft_offers.first().copied() {
                run.pick_draft_perk(&mut meta, offer).expect("draft");
            }
        }
        run.advance_next_match(&mut meta).expect("advance");
    }
    assert_eq!(run.phase, RunPhase::AwaitingEndlessChoice);
    assert!(run.draft_offers.len() <= 3);

    // Enter Endless path: accept the victory, take the Match 15 draft, shop,
    // and roll into Endless #1 (Match 16).
    run.enter_endless(&mut meta).expect("enter endless");
    assert_eq!(run.phase, RunPhase::PostMatch);
    if !run.draft_picked {
        if let Some(offer) = run.draft_offers.first().copied() {
            run.pick_draft_perk(&mut meta, offer).expect("draft");
        }
    }
    run.advance_next_match(&mut meta)
        .expect("after match 15 shop");
    assert_eq!(run.match_number, 16);
    assert_eq!(run.phase, RunPhase::PreMatch);
    assert!(run.is_endless());
    assert_eq!(run.match_label(), "Endless #1");
    let report = fake_report(&run, 3, 1, 0);
    let outcome = run.finish_match(&mut meta, &report, None, None);
    assert!(outcome.match_summary.is_endless);
    assert!(run.endless_reached >= 16);
    assert!(meta.lifetime_stats.best_endless_match >= 16);

    // Endless boss at Match 20 has an escalating mutant gimmick.
    let endless_boss = build_opponent(42, 20);
    assert_eq!(endless_boss.boss_kind, Some(BossKind::Endless { tier: 2 }));
    assert!(endless_boss.boss_gimmick.is_some());
}

#[test]
fn match_15_victory_can_bank_and_end_run() {
    let mut meta = CasinoMeta::default();
    let mut run = start_run(&mut meta, StarterArchetype::SetPieceBruisers, 77).expect("run");
    for match_number in 1..=15u32 {
        let report = fake_report(&run, 1, 0, 0);
        run.finish_match(&mut meta, &report, None, None);
        if match_number == 15 {
            break;
        }
        if run.phase == RunPhase::PostMatch && !run.draft_picked {
            if let Some(offer) = run.draft_offers.first().copied() {
                run.pick_draft_perk(&mut meta, offer).expect("draft");
            }
        }
        run.advance_next_match(&mut meta).expect("advance");
    }
    assert_eq!(run.phase, RunPhase::AwaitingEndlessChoice);
    assert!(run.cleared_15);
    assert!(meta.hall_of_fame.is_empty());
    assert!(run.pick_draft_perk(&mut meta, PerkId::RocketBoots).is_err());
    assert!(run.buy_pack(&mut meta, PackTier::Bronze).is_err());

    run.bank_and_end(&mut meta).expect("bank victory");
    assert_eq!(run.phase, RunPhase::RunOver);
    assert_eq!(meta.hall_of_fame.len(), 1);
    assert!(meta.hall_of_fame[0].cleared_15);
    assert!(meta.hall_of_fame[0].crown);
    assert_eq!(meta.hall_of_fame[0].matches_won, 15);
    assert_eq!(meta.lifetime_stats.runs_completed, 1);
    assert_eq!(meta.lifetime_stats.runs_cleared_15, 1);
    assert!(run.enter_endless(&mut meta).is_err());
    assert!(run.advance_next_match(&mut meta).is_err());
    assert!(run.bank_and_end(&mut meta).is_err());
}

#[test]
fn fever_cannot_retrigger_while_active_and_respects_cooldown() {
    let mut runtime = CasinoRuntime::new(casino_modifiers(PerkStats::default(), &[]));
    assert!(runtime.can_trigger_fever());
    assert!(runtime.trigger_fever(1, "combo x4", CalloutIntensity::Big));
    assert_eq!(runtime.live.fever_minutes_left, FEVER_DURATION_MINUTES);
    assert_eq!(runtime.live.fever_triggers, 1);
    // Active Fever blocks another combo trigger.
    assert!(!runtime.trigger_fever(2, "combo x8", CalloutIntensity::Big));
    assert_eq!(runtime.live.fever_triggers, 1);
    for _ in 0..FEVER_DURATION_MINUTES {
        runtime.tick_fever();
    }
    assert_eq!(runtime.live.fever_minutes_left, 0);
    assert_eq!(runtime.fever_cooldown_minutes(), FEVER_COOLDOWN_MINUTES);
    assert!(!runtime.can_trigger_fever());
    assert!(!runtime.trigger_fever(20, "still cooling", CalloutIntensity::Big));
    assert_eq!(runtime.live.fever_triggers, 1);
    for _ in 0..FEVER_COOLDOWN_MINUTES {
        runtime.tick_fever();
    }
    assert_eq!(runtime.fever_cooldown_minutes(), 0);
    assert!(runtime.can_trigger_fever());
    assert!(runtime.trigger_fever(30, "back again", CalloutIntensity::Big));
    assert_eq!(runtime.live.fever_triggers, 2);

    // Golden Touch is special: refreshes active Fever without double counting,
    // and can start Fever even out of cooldown.
    let mut golden = CasinoRuntime::new(casino_modifiers(PerkStats::default(), &[]));
    assert!(golden.trigger_fever(1, "combo", CalloutIntensity::Big));
    for _ in 0..4 {
        golden.tick_fever();
    }
    let before = golden.live.fever_minutes_left;
    golden.trigger_fever_special(5, "Golden Touch", CalloutIntensity::Jackpot);
    assert_eq!(golden.live.fever_minutes_left, FEVER_DURATION_MINUTES);
    assert!(golden.live.fever_minutes_left > before);
    assert_eq!(golden.live.fever_triggers, 1);
    for _ in 0..FEVER_DURATION_MINUTES {
        golden.tick_fever();
    }
    assert_eq!(golden.fever_cooldown_minutes(), FEVER_COOLDOWN_MINUTES);
    golden.trigger_fever_special(20, "Golden Touch", CalloutIntensity::Jackpot);
    assert!(golden.fever_active());
    assert_eq!(golden.live.fever_triggers, 2);
    assert_eq!(golden.fever_cooldown_minutes(), 0);
}

#[test]
fn structured_shootout_detail_matches_final_score_deterministically() {
    let modifiers = casino_modifiers(PerkStats::default(), &[(PerkId::TheOctopus, 1)]);
    let home = MatchTeam::uniform(1, "Casino XI", 12, Tactics::default());
    let away = MatchTeam::uniform(2, "Rivals", 12, Tactics::default());
    let mut found = None;
    for seed in 1..=120u64 {
        let config =
            MatchConfig::new(seed, home.clone(), away.clone()).with_casino(Some(modifiers.clone()));
        let report = crate::match_engine::simulate_match(config.clone()).expect("match");
        if report.shootout.is_some() {
            let replay = crate::match_engine::simulate_match(config).expect("replay");
            assert_eq!(report, replay);
            found = Some(report);
            break;
        }
    }
    let report = found.expect("a casino draw should reach a shootout within 120 seeds");
    let shootout = report.shootout.as_ref().expect("shootout");
    let detail = shootout.detail.as_ref().expect("casino shootout detail");
    assert_eq!(detail.kicks.len(), shootout.kicks.len());
    assert_eq!(detail.home_penalties, shootout.home_penalties);
    assert_eq!(detail.away_penalties, shootout.away_penalties);
    assert_eq!(detail.winner, shootout.winner);
    let mut home_goals = 0u8;
    let mut away_goals = 0u8;
    for (index, (kick, raw)) in detail.kicks.iter().zip(&shootout.kicks).enumerate() {
        assert_eq!(kick.side, raw.side);
        assert!(!kick.kicker_name.is_empty());
        assert!(!kick.keeper_name.is_empty());
        assert_eq!(
            kick.outcome == crate::match_engine::PenaltyKickOutcome::Goal,
            raw.scored
        );
        if raw.scored {
            match kick.side {
                TeamSide::Home => home_goals = home_goals.saturating_add(1),
                TeamSide::Away => away_goals = away_goals.saturating_add(1),
            }
        }
        assert_eq!(kick.home_score_after, home_goals);
        assert_eq!(kick.away_score_after, away_goals);
        assert!(kick.round >= 1);
        if index > 0 {
            assert!(kick.round >= detail.kicks[index - 1].round);
        }
        if kick.is_sudden_death {
            assert!(kick.round > 5);
        }
    }
    assert_eq!(home_goals, shootout.home_penalties);
    assert_eq!(away_goals, shootout.away_penalties);
    assert_eq!(
        detail.sudden_death,
        detail.kicks.iter().any(|kick| kick.is_sudden_death)
    );
}

#[test]
fn pack_replacement_preview_matches_actual_squad_mutation() {
    let mut meta = CasinoMeta::default();
    let mut run = start_run(&mut meta, StarterArchetype::HighRollers, 99).expect("run");
    run.phase = RunPhase::PostMatch;
    run.draft_picked = true;
    run.chips = 2_000;
    run.buy_pack(&mut meta, PackTier::Gold).expect("pack");
    let pack = run.pending_pack.clone().expect("pending pack");
    let incoming = pack.players[0].clone();
    let preview = run.replacement_preview_for(&incoming);
    let old_squad = run.squad.clone();
    let old_starters = run.starters.clone();
    let old_player = preview
        .replaces_player_id
        .and_then(|id| old_squad.iter().find(|player| player.id == id).cloned());
    run.pick_pack_player(0).expect("pick");
    assert!(!preview.fills_bench);
    assert_eq!(preview.new_overall, incoming.overall());
    let replaced = old_player.expect("full squad replacement preview targets a player");
    assert_eq!(
        preview.replaces_name.as_deref(),
        Some(replaced.name.as_str())
    );
    assert_eq!(preview.replaces_position, Some(replaced.position));
    assert_eq!(preview.replaces_overall, Some(replaced.overall()));
    assert_eq!(
        preview.replaces_is_starter,
        old_starters.contains(&replaced.id)
    );
    assert_eq!(
        preview.overall_delta,
        i16::from(incoming.overall()) - i16::from(replaced.overall())
    );
    assert!(!run.squad.iter().any(|player| player.id == replaced.id));
    let signed = run
        .squad
        .iter()
        .find(|player| player.id == incoming.id)
        .expect("new player signed");
    assert_eq!(signed.overall(), preview.new_overall);
    assert_eq!(run.squad.len(), 18);
    if preview.replaces_is_starter {
        assert!(run.starters.contains(&incoming.id));
    } else {
        assert!(!run.starters.contains(&incoming.id));
    }

    // Removing a bench player opens a slot: preview must say ADDS TO BENCH.
    let bench_id = run
        .squad
        .iter()
        .find(|player| !run.starters.contains(&player.id))
        .map(|player| player.id)
        .expect("bench player");
    run.squad.retain(|player| player.id != bench_id);
    assert_eq!(run.squad.len(), 17);
    run.buy_pack(&mut meta, PackTier::Bronze).expect("pack");
    let pack = run.pending_pack.clone().expect("pending pack");
    let incoming = pack.players[0].clone();
    let preview = run.replacement_preview_for(&incoming);
    assert!(preview.fills_bench);
    assert!(preview.replaces_player_id.is_none());
    run.pick_pack_player(0).expect("pick bench player");
    assert_eq!(run.squad.len(), 18);
    assert!(run.squad.iter().any(|player| player.id == incoming.id));
}

#[test]
fn boss_fixtures_apply_their_telegraphed_gimmicks() {
    let wall = build_opponent(7, 5);
    assert_eq!(wall.boss_kind, Some(BossKind::BrickWall));
    let wall_gk = wall
        .team
        .players
        .iter()
        .find(|player| player.position == Position::Goalkeeper)
        .expect("gk");
    assert_eq!(wall_gk.attributes.goalkeeping, 20);
    assert_eq!(wall.team.tactics.pressing, Pressing::Low);
    assert_eq!(wall.team.tactics.mentality, Mentality::Defensive);
    assert!(wall.keeper_boost > 0.0);

    let speed = build_opponent(7, 10);
    assert_eq!(speed.boss_kind, Some(BossKind::SpeedDemons));
    assert!(speed
        .team
        .players
        .iter()
        .take(11)
        .all(|player| player.attributes.pace == 20));
    assert_eq!(speed.team.tactics.passing, PassingStyle::Direct);

    let galacticos = build_opponent(7, 15);
    assert_eq!(galacticos.boss_kind, Some(BossKind::Galacticos));
    assert_eq!(galacticos.start_goal_advantage, 1);
    for player in &galacticos.team.players {
        let attrs = player.attributes;
        assert!(attrs.finishing >= 18);
        assert!(attrs.passing >= 18);
        assert!(attrs.tackling >= 18);
        assert!(attrs.pace >= 18);
        assert!(attrs.goalkeeping >= 18);
    }
}

#[test]
fn losing_matches_costs_hearts_and_run_over_records_hall_of_fame() {
    let mut meta = CasinoMeta::default();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 9).expect("run");
    for expected_hearts in [2u8, 1] {
        let report = fake_report(&run, 0, 1, 0);
        let outcome = run.finish_match(&mut meta, &report, None, None);
        assert!(!outcome.match_summary.won);
        assert_eq!(run.hearts, expected_hearts);
        assert_eq!(run.phase, RunPhase::PostMatch);
        if !run.draft_picked {
            if let Some(offer) = run.draft_offers.first().copied() {
                run.pick_draft_perk(&mut meta, offer).expect("draft");
            }
        }
        run.advance_next_match(&mut meta).expect("advance");
    }
    let report = fake_report(&run, 0, 1, 0);
    let outcome = run.finish_match(&mut meta, &report, None, None);
    assert!(!outcome.match_summary.won);
    assert_eq!(run.hearts, 0);
    assert_eq!(run.phase, RunPhase::RunOver);
    assert!(outcome.run_over);
    assert_eq!(meta.lifetime_stats.runs_completed, 1);
    assert_eq!(meta.hall_of_fame.len(), 1);
    assert!(!meta.hall_of_fame[0].crown);
    assert!(run.advance_next_match(&mut meta).is_err());
}

#[test]
fn draft_offers_guarantee_ready_evolutions_and_shop_loop_works() {
    let mut meta = CasinoMeta::default();
    for challenge in ChallengeId::ALL {
        meta.completed_challenges.insert(challenge);
    }
    meta.normalize();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 21).expect("run");
    run.perks.clear();
    run.perks.insert(PerkId::RocketBoots, 5);
    run.perks.insert(PerkId::OverclockedLungs, 1);
    run.phase = RunPhase::PostMatch;
    run.draft_picked = false;
    run.generate_draft_offers(&mut meta);
    assert_eq!(run.draft_offers[0], PerkId::LightspeedBlitz);

    // Free reroll from completed challenges, then paid reroll at 180.
    run.free_rerolls_left = 1;
    assert_eq!(meta.free_shop_rerolls(), 3);
    run.reroll_draft(&mut meta).expect("free reroll");
    assert_eq!(run.draft_offers[0], PerkId::LightspeedBlitz);
    let second_quote = run.shop_reroll_quote();
    assert!(!second_quote.0);
    assert_eq!(second_quote.1, 180);

    run.pick_draft_perk(&mut meta, PerkId::LightspeedBlitz)
        .expect("evolution pick");
    assert!(run.draft_picked);
    assert_eq!(run.evolutions_forged, 1);

    // Shop: pack, pick, mutation, tonic, advance.
    run.chips = 2_500;
    let before = run.chips;
    run.buy_pack(&mut meta, PackTier::Bronze).expect("pack");
    assert!(run.chips < before);
    assert!(run.pending_pack.is_some());
    run.pick_pack_player(0).expect("pick pack player");
    assert!(run.pending_pack.is_none());
    assert_eq!(run.squad.len(), 18);

    let target = run.squad[0].id;
    let mutation = run.spin_mutation(&mut meta, target).expect("mutation");
    assert_eq!(mutation.player_id, target);
    assert!(run.last_mutation.is_some());

    for player in &mut run.squad {
        player.stamina = 25.0;
    }
    run.buy_tonic(&mut meta, TonicKind::Stamina).expect("tonic");
    assert!(run
        .squad
        .iter()
        .all(|player| (player.stamina - player.max_stamina).abs() < 0.01));

    let hearts_before = run.hearts;
    run.hearts = 2;
    run.buy_tonic(&mut meta, TonicKind::Heart).expect("heart");
    assert_eq!(run.hearts, 3);
    let _ = hearts_before;

    run.advance_next_match(&mut meta).expect("advance");
    assert_eq!(run.match_number, 2);
    assert_eq!(run.phase, RunPhase::PreMatch);
}

#[test]
fn match_setup_sets_galacticos_handicap_and_casino_penalties_at_90() {
    let mut meta = CasinoMeta::default();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 123).expect("run");
    run.match_number = 15;
    let setup = run.match_setup().expect("setup");
    assert!(setup.is_boss);
    assert!(setup.boss_gimmick.is_some());
    let config = setup.config.clone();
    let mut session = MatchSession::new(config).expect("session");
    assert_eq!(session.max_minute(), 90);
    assert_eq!(session.score(), (0, 1));
    session.advance_to(90).expect("finish");
    let report = session.report();
    assert!(report.minute <= 90);
    if report.home_goals == report.away_goals {
        assert!(report.shootout.is_some());
        assert!(!report.extra_time);
    }
}

#[test]
fn small_casino_soak_runs_and_reports_all_metrics() {
    let report = run_casino_soak(&CasinoSoakOptions {
        runs: 12,
        seed: 42,
        max_matches: 10,
    });
    assert_eq!(report.runs, 12);
    assert!(report.perk_audit.len() == 32);
    assert_eq!(report.challenge_counts.len(), 24);
    let printed = format!("{:?}", report.gates());
    assert!(printed.contains("Smart 15-match clear rate"));
}

fn veteran_test_meta() -> CasinoMeta {
    let mut meta = CasinoMeta::default();
    for challenge in ChallengeId::ALL {
        meta.completed_challenges.insert(challenge);
    }
    meta.normalize();
    for archetype in StarterArchetype::ALL {
        meta.unlocked_archetypes.insert(archetype);
        meta.lifetime_stats.cleared_archetypes_15.insert(archetype);
    }
    meta.lifetime_stats.max_evolutions_in_run = 2;
    meta.lifetime_stats.bosses_beaten.insert(5);
    meta.lifetime_stats.bosses_beaten.insert(15);
    meta
}

#[test]
fn match_1_payout_bounds_and_pack_scaling_prevent_early_snowball() {
    assert_eq!(PackTier::Bronze.cost(), 250);
    assert_eq!(PackTier::Gold.cost(), 650);
    assert_eq!(PackTier::Mythic.cost(), 1_500);

    let mut meta = CasinoMeta::default();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 42).expect("run");
    assert_eq!(run.chips, 250);
    let setup = run.match_setup().expect("setup");
    let mut session = MatchSession::new(setup.config).expect("session");
    session.advance_to(90).expect("finish");
    let report = session.report();
    let live = session.casino_live().cloned();
    let states = session.player_states(TeamSide::Home);
    let outcome = run.finish_match(&mut meta, &report, live.as_ref(), Some(&states));
    assert!(outcome.match_summary.won, "seed 42 opener should win");
    assert!(
        (350..=550).contains(&outcome.payout.total),
        "Match 1 payout {} outside 350-550: {:?}",
        outcome.payout.total,
        outcome.payout
    );
    assert!(
        run.chips < 2 * PackTier::Mythic.cost(),
        "Match 1 must never fund two Mythic packs"
    );

    // Match 2 uses the same early-stage curve.
    if let Some(offer) = run.draft_offers.first().copied() {
        run.pick_draft_perk(&mut meta, offer).expect("draft");
    }
    run.advance_next_match(&mut meta).expect("advance to M2");
    let setup = run.match_setup().expect("M2 setup");
    let mut session = MatchSession::new(setup.config).expect("M2 session");
    session.advance_to(90).expect("M2 finish");
    let report = session.report();
    let live = session.casino_live().cloned();
    let states = session.player_states(TeamSide::Home);
    let outcome = run.finish_match(&mut meta, &report, live.as_ref(), Some(&states));
    if outcome.match_summary.won {
        assert!(
            (350..=550).contains(&outcome.payout.total),
            "Match 2 payout {} outside 350-550: {:?}",
            outcome.payout.total,
            outcome.payout
        );
    }

    // Repeat markup on extra packs in one shop visit.
    run.phase = RunPhase::PostMatch;
    run.draft_picked = true;
    run.pending_pack = None;
    run.chips = 10_000;
    assert_eq!(run.pack_cost(PackTier::Bronze), 250);
    run.buy_pack(&mut meta, PackTier::Bronze).expect("pack");
    run.pick_pack_player(0).expect("pick");
    assert_eq!(run.pack_cost(PackTier::Bronze), 300);

    // Stage-bounded Mythic OVR windows.
    let mut rng = crate::rng::SplitMix64::new(7);
    let mut next_id = 19;
    for match_number in 1..=3u32 {
        for _ in 0..8 {
            for player in super::run::generate_pack_players(
                &mut rng,
                PackTier::Mythic,
                match_number,
                &mut next_id,
            ) {
                assert!(
                    (138..=152).contains(&player.overall()),
                    "M{match_number} Mythic OVR {} outside 138-152",
                    player.overall()
                );
            }
        }
    }
    for match_number in 10..=15u32 {
        for _ in 0..8 {
            for player in super::run::generate_pack_players(
                &mut rng,
                PackTier::Mythic,
                match_number,
                &mut next_id,
            ) {
                assert!(
                    (180..=196).contains(&player.overall()),
                    "M{match_number} Mythic OVR {} outside 180-196",
                    player.overall()
                );
            }
        }
    }
}

#[test]
fn draft_rarity_is_gated_early_and_unlocks_epics_later() {
    assert_eq!(draft_rarity_multiplier(PerkRarity::Epic, 0, 1), 0.0);
    assert_eq!(draft_rarity_multiplier(PerkRarity::Epic, 0, 3), 0.0);
    assert!(
        draft_rarity_multiplier(PerkRarity::Common, 0, 1)
            > 6.0 * draft_rarity_multiplier(PerkRarity::Rare, 0, 1)
    );
    assert!(draft_rarity_multiplier(PerkRarity::Epic, 0, 4) > 0.0);
    assert!(
        draft_rarity_multiplier(PerkRarity::Epic, 0, 10)
            > draft_rarity_multiplier(PerkRarity::Epic, 0, 4)
    );

    let mut meta = veteran_test_meta();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 9).expect("run");
    run.match_number = 1;
    run.phase = RunPhase::PostMatch;
    run.draft_picked = false;
    for _ in 0..50 {
        run.generate_draft_offers(&mut meta);
        for offer in &run.draft_offers {
            let level = run.perks.get(offer).copied().unwrap_or(0);
            if level == 0 {
                assert_ne!(
                    perk_def(*offer).rarity,
                    PerkRarity::Epic,
                    "unowned Epic leaked into a Match 1 draft"
                );
            }
        }
    }
}

#[test]
fn late_game_chip_sinks_and_one_match_boosters_work() {
    let mut meta = veteran_test_meta();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 5).expect("run");
    run.phase = RunPhase::PostMatch;
    run.draft_picked = true;
    run.chips = 25_000;
    run.perks.insert(PerkId::RocketBoots, 1);

    // Perk Upgrade Terminal: 600 -> 900 -> 1250 escalation.
    let before = run.chips;
    run.buy_perk_level(&mut meta, PerkId::RocketBoots)
        .expect("perk level");
    assert_eq!(run.perks[&PerkId::RocketBoots], 2);
    assert_eq!(before - run.chips, 600);
    assert_eq!(run.perk_upgrade_cost(), 900);
    run.buy_perk_level(&mut meta, PerkId::RocketBoots)
        .expect("perk level 2");
    assert_eq!(run.perks[&PerkId::RocketBoots], 3);
    assert_eq!(run.perk_upgrade_cost(), 1_250);

    // Targeted Stat Clinic: +2 to the 3 key attributes, capped at 20.
    let clinic_player = run.squad[0].clone();
    let key_attrs = super::run::key_attributes(clinic_player.position);
    let result = run
        .buy_stat_clinic(&mut meta, clinic_player.id)
        .expect("clinic");
    assert_eq!(result.cost, 500);
    assert_eq!(result.changes.len(), 3);
    for (index, change) in result.changes.iter().enumerate() {
        let attr = key_attrs[index];
        let before_val = super::run::attribute_name(attr);
        assert_eq!(change.attribute, before_val);
        assert_eq!(change.after, (change.before + 2).min(20));
    }
    assert!(run
        .player(clinic_player.id)
        .unwrap()
        .mutation_label
        .is_none());
    assert_eq!(run.stat_clinic_cost(), 750);

    // Cleanse Curse restores max stamina and clears Cursed Knees.
    let curse_id = run.squad[0].id;
    run.squad[0].max_stamina = 81.0;
    run.squad[0].stamina = 70.0;
    run.squad[0].mutation_label = Some("Cursed Knees".to_string());
    let cleanse = run.cleanse_curse(&mut meta, curse_id).expect("cleanse");
    assert_eq!(cleanse.outcome, MutationOutcome::CleanseCurse);
    assert_eq!(cleanse.cost, 350);
    assert_eq!(run.squad[0].max_stamina, 100.0);
    assert!(run.squad[0].mutation_label.is_none());

    // Insured Spin costs 250 and can never roll Cursed Knees.
    let spin_target = run.squad[1].id;
    for _ in 0..24 {
        let before = run.chips;
        let result = run
            .spin_mutation_insured(&mut meta, spin_target)
            .expect("insured spin");
        assert_ne!(result.outcome, MutationOutcome::CursedKnees);
        assert_eq!(result.cost, 250);
        assert_eq!(before - run.chips, 250);
    }

    // One-match booster purchase (max one active).
    let offers = run.booster_offers();
    assert!((2..=3).contains(&offers.len()));
    let boost_kind = offers[0];
    let boost_cost = run.booster_cost(boost_kind);
    let before = run.chips;
    run.buy_booster(&mut meta, boost_kind).expect("booster");
    assert_eq!(run.active_booster, Some(boost_kind));
    assert_eq!(before - run.chips, boost_cost);
    assert!(run.buy_booster(&mut meta, boost_kind).is_err());

    // Booster effects apply to the next match.
    for kind in BoosterKind::ALL {
        let mut meta = veteran_test_meta();
        let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 21).expect("run");
        run.active_booster = Some(kind);
        let setup = run.match_setup().expect("setup");
        let config = setup.config.clone();
        assert_eq!(config.casino.as_ref().unwrap().active_booster, Some(kind));
        let mut session = MatchSession::new(setup.config).expect("session");
        match kind {
            BoosterKind::HotStart => {
                assert_eq!(session.casino_live().unwrap().combo_multiplier, 4);
            }
            BoosterKind::OverdriveSerum => {
                session.advance_to(60).expect("advance");
                let live = session.casino_live().unwrap();
                assert!(live.fever_triggers >= 1);
                assert!(live.fever_minutes_left > 0);
            }
            BoosterKind::BossBreaker => {
                // Structural check + match plays cleanly with boosted attributes.
                assert_eq!(
                    config.casino.as_ref().unwrap().active_booster,
                    Some(BoosterKind::BossBreaker)
                );
                session.advance_to(15).expect("advance");
            }
        }
    }
    let report = fake_report(&run, 1, 0, 0);
    run.active_booster = Some(BoosterKind::HotStart);
    run.finish_match(&mut meta, &report, None, None);
    assert!(
        run.active_booster.is_none(),
        "booster consumed after fixture"
    );
}

#[test]
fn all_eight_archetypes_have_distinct_passives_and_signature_perks() {
    let mut seen_passives = std::collections::BTreeSet::new();
    let mut seen_perks = std::collections::BTreeSet::new();
    for archetype in StarterArchetype::ALL {
        let def = archetype_def(archetype);
        assert!(!def.passive_name.is_empty());
        assert!(!def.passive_description.is_empty());
        assert!(seen_passives.insert(def.passive_name));
        assert!(seen_perks.insert(def.starter_perk));
        let mut meta = veteran_test_meta();
        let run = start_run(&mut meta, archetype, 33).expect("run");
        assert!(run.perks.contains_key(&def.starter_perk));
        if archetype == StarterArchetype::HighRollers {
            assert_eq!(run.hearts, 2);
        } else {
            assert_eq!(run.hearts, 3);
        }
    }

    // High-Rollers: free shop reroll + 20% chip payout passive.
    let mut meta = veteran_test_meta();
    let high = start_run(&mut meta, StarterArchetype::HighRollers, 44).expect("run");
    assert_eq!(high.free_rerolls_for(&meta), meta.free_shop_rerolls() + 1);
    let high_stats = high.effective_perk_stats();
    assert!((high_stats.chip_multiplier - 1.32).abs() < 1e-4);

    // Tiki-Taka Architects: -10% stamina drain + +35% short pass Combo.
    let tiki = start_run(&mut meta, StarterArchetype::TikiTakaArchitects, 44).expect("run");
    assert!((tiki.effective_perk_stats().stamina_drain_mult - 0.9).abs() < 1e-4);
    let tiki_tactics = Tactics::with_marking(
        Formation::FourThreeThree,
        Mentality::Balanced,
        PassingStyle::Short,
        Pressing::Normal,
        Marking::Mixed,
    );
    let home = MatchTeam::uniform(1, "Tiki", 14, tiki_tactics);
    let away = MatchTeam::uniform(2, "Rivals", 14, Tactics::default());
    let mut tiki_mods = casino_modifiers(PerkStats::default(), &[]);
    tiki_mods.archetype = Some(StarterArchetype::TikiTakaArchitects);
    let mut base_mods = tiki_mods.clone();
    base_mods.archetype = None;
    let mut tiki_session = MatchSession::new(
        MatchConfig::new(55, home.clone(), away.clone()).with_casino(Some(tiki_mods)),
    )
    .expect("session");
    let mut base_session =
        MatchSession::new(MatchConfig::new(55, home, away).with_casino(Some(base_mods)))
            .expect("session");
    let mut tiki_max = 0;
    let mut base_max = 0;
    for minute in 1..=90u8 {
        tiki_session.advance_to(minute).expect("advance");
        base_session.advance_to(minute).expect("advance");
        tiki_max = tiki_max.max(tiki_session.casino_live().unwrap().combo_points);
        base_max = base_max.max(base_session.casino_live().unwrap().combo_points);
    }
    assert!(
        tiki_max > base_max,
        "Tiki short passing should build more combo"
    );

    // Pace Merchants: counter-attack combo gets +25%.
    let pace = start_run(&mut meta, StarterArchetype::PaceMerchants, 44).expect("run");
    let pace_mods = CasinoMatchModifiers::from_run(&pace, None, None, 0, 0.0, 0.0);
    let mut pace_runtime = CasinoRuntime::new(pace_mods.clone());
    pace_runtime.pace_counter_active = true;
    pace_runtime.gain_combo(4, 10);
    let mut plain_runtime = CasinoRuntime::new(pace_mods);
    plain_runtime.gain_combo(4, 10);
    assert_eq!(pace_runtime.live.combo_points, 5);
    assert_eq!(plain_runtime.live.combo_points, 4);

    // Wonderkid Factory: U21 players grow +1 random attribute after every win.
    let mut meta = veteran_test_meta();
    let mut wonder = start_run(&mut meta, StarterArchetype::WonderkidFactory, 17).expect("run");
    let u21_before: u32 = wonder
        .squad
        .iter()
        .filter(|player| player.is_u21())
        .map(|player| {
            player
                .attributes
                .entries()
                .iter()
                .map(|(_, value)| u32::from(*value))
                .sum::<u32>()
        })
        .sum();
    let report = fake_report(&wonder, 2, 0, 0);
    wonder.finish_match(&mut meta, &report, None, None);
    let u21_after: u32 = wonder
        .squad
        .iter()
        .filter(|player| player.is_u21())
        .map(|player| {
            player
                .attributes
                .entries()
                .iter()
                .map(|(_, value)| u32::from(*value))
                .sum::<u32>()
        })
        .sum();
    assert!(u21_after > u21_before);

    // The Fortress: clean sheet grants a Perk Level-Up token (or +400 chips).
    let mut meta = veteran_test_meta();
    let mut fortress = start_run(&mut meta, StarterArchetype::TheFortress, 18).expect("run");
    assert_eq!(fortress.perk_level_tokens, 0);
    let report = fake_report(&fortress, 1, 0, 0);
    fortress.finish_match(&mut meta, &report, None, None);
    assert_eq!(fortress.perk_level_tokens, 1);
    assert_eq!(
        fortress.last_payout.as_ref().unwrap().fortress_bonus_chips,
        0
    );

    let mut meta = veteran_test_meta();
    let mut fortress = start_run(&mut meta, StarterArchetype::TheFortress, 19).expect("run");
    fortress.perks.clear();
    fortress.perks.insert(PerkId::BrickWallGk, 5);
    let report = fake_report(&fortress, 1, 0, 0);
    fortress.finish_match(&mut meta, &report, None, None);
    assert!(fortress.last_payout.as_ref().unwrap().fortress_bonus_chips > 0);

    // Sixth-Man Syndicate: 7 substitutions and mini-Fever on every sub.
    let mut meta = veteran_test_meta();
    let sixth = start_run(&mut meta, StarterArchetype::SixthManSyndicate, 20).expect("run");
    assert!(sixth.effective_perk_stats().sub_slots_bonus >= 2);
    let setup = sixth.match_setup().expect("setup");
    let mut session = MatchSession::new(setup.config).expect("session");
    assert_eq!(session.max_substitutions(TeamSide::Home), 7);
    session.advance_to(15).expect("advance");
    let states = session.player_states(TeamSide::Home);
    let off = states
        .iter()
        .find(|state| state.on_pitch && !state.sent_off && !state.injured)
        .expect("starter")
        .player_id;
    let on = states
        .iter()
        .find(|state| state.on_bench && !state.sent_off && !state.injured)
        .expect("bench")
        .player_id;
    session
        .substitute(TeamSide::Home, off, on)
        .expect("substitution");
    let live = session.casino_live().unwrap();
    assert!(live.fever_minutes_left >= 5 || live.fever_triggers >= 1);

    // Chaos Cult: cards dealt to either team pay Chips and add Combo.
    let mut meta = veteran_test_meta();
    let mut chaos = start_run(&mut meta, StarterArchetype::ChaosCult, 1).expect("run");
    let card_tactics = Tactics::with_marking(
        Formation::FourFourTwo,
        Mentality::Overload,
        PassingStyle::Direct,
        Pressing::High,
        Marking::ManMarking,
    );
    chaos
        .update_lineup_tactics(Some(card_tactics), None)
        .expect("tactics");
    let mut found_card_chips = false;
    for seed in 1..=60u64 {
        chaos.seed = seed;
        let setup = chaos.match_setup().expect("setup");
        let mut session = MatchSession::new(setup.config).expect("session");
        session.advance_to(90).expect("finish");
        let live = session.casino_live().unwrap();
        if live
            .callouts
            .iter()
            .any(|callout| callout.title.contains("CARD OFFERING"))
        {
            found_card_chips = true;
            break;
        }
    }
    assert!(found_card_chips, "Chaos Cult card offering should trigger");

    // Set-Piece Bruisers: set-piece goal pays +100 bonus Chips.
    let mut meta = veteran_test_meta();
    let mut bruisers = start_run(&mut meta, StarterArchetype::SetPieceBruisers, 1).expect("run");
    bruisers.perks.insert(PerkId::PinpointDelivery, 5);
    bruisers.perks.insert(PerkId::ToweringPresence, 5);
    let mut found_set_piece = false;
    for seed in 1..=80u64 {
        bruisers.seed = seed;
        let setup = bruisers.match_setup().expect("setup");
        let mut session = MatchSession::new(setup.config).expect("session");
        session.advance_to(90).expect("finish");
        let live = session.casino_live().unwrap();
        if live
            .callouts
            .iter()
            .any(|callout| callout.title.contains("SET-PIECE BONUS"))
        {
            found_set_piece = true;
            break;
        }
    }
    assert!(found_set_piece, "Set-Piece Bruisers bonus should trigger");
}

#[test]
fn all_five_run_modifiers_unlock_and_apply() {
    let mut meta = veteran_test_meta();
    for modifier in RunModifier::ALL {
        assert!(meta.modifier_unlocked(modifier));
    }
    let base_rating = build_opponent(77, 1).rating;
    for modifier in RunModifier::ALL {
        let run =
            start_run_with_modifiers(&mut meta, StarterArchetype::PaceMerchants, 77, &[modifier])
                .expect("run");
        assert!(run.run_modifiers.contains(&modifier));
        assert!((run.score_multiplier() - modifier.score_multiplier()).abs() < 1e-4);
        if modifier.opponent_ovr_bonus() > 0.0 {
            assert!(run.current_opponent().rating > base_rating);
        } else {
            assert!((run.current_opponent().rating - base_rating).abs() < 1e-4);
        }
    }

    // Hyper: +35% combo gain, +25% chips.
    let hyper = start_run_with_modifiers(
        &mut meta,
        StarterArchetype::PaceMerchants,
        88,
        &[RunModifier::HyperMode],
    )
    .expect("hyper");
    let mods = CasinoMatchModifiers::from_run(&hyper, None, None, 0, 0.0, 0.0);
    assert!((mods.stats.chip_multiplier - 1.25).abs() < 1e-4);
    let mut runtime = CasinoRuntime::new(mods);
    runtime.gain_combo(10, 10);
    assert_eq!(runtime.live.combo_points, 14);

    // High Stakes: start -1 Heart (min 1), +1 free reroll, +2.5 OVR.
    let high_stakes = start_run_with_modifiers(
        &mut meta,
        StarterArchetype::HighRollers,
        88,
        &[RunModifier::HighStakes],
    )
    .expect("high stakes");
    assert_eq!(high_stakes.hearts, 1);
    assert!(high_stakes.free_rerolls_for(&meta) >= meta.free_shop_rerolls() + 1);
    assert!((high_stakes.opponent_ovr_bonus() - 2.5).abs() < 1e-4);

    // Greed: +40% chips, shop prices +25%.
    let greed = start_run_with_modifiers(
        &mut meta,
        StarterArchetype::PaceMerchants,
        88,
        &[RunModifier::GreedMode],
    )
    .expect("greed");
    assert_eq!(greed.pack_cost(PackTier::Bronze), 313);
    assert_eq!(greed.mutation_cost(), 125);
    assert!((greed.effective_perk_stats().chip_multiplier - 1.4).abs() < 1e-4);

    // Chaos Overdrive flows into the match config.
    let chaos = start_run_with_modifiers(
        &mut meta,
        StarterArchetype::PaceMerchants,
        88,
        &[RunModifier::ChaosOverdrive],
    )
    .expect("chaos");
    let setup = chaos.match_setup().expect("setup");
    assert!(setup
        .config
        .casino
        .as_ref()
        .unwrap()
        .has_modifier(RunModifier::ChaosOverdrive));

    // No Safety Net disables Medical Hearts.
    let mut meta = veteran_test_meta();
    let mut no_safety = start_run_with_modifiers(
        &mut meta,
        StarterArchetype::PaceMerchants,
        88,
        &[RunModifier::NoSafetyNet],
    )
    .expect("no safety");
    no_safety.phase = RunPhase::PostMatch;
    no_safety.draft_picked = true;
    no_safety.hearts = 2;
    no_safety.chips = 10_000;
    assert!(no_safety.buy_tonic(&mut meta, TonicKind::Heart).is_err());

    // Toggles combine multiplicatively.
    let combined = start_run_with_modifiers(
        &mut veteran_test_meta(),
        StarterArchetype::PaceMerchants,
        88,
        &RunModifier::ALL,
    )
    .expect("combined");
    assert_eq!(combined.run_modifiers.len(), 5);
    let expected_score: f32 = RunModifier::ALL
        .iter()
        .map(|modifier| modifier.score_multiplier())
        .product();
    assert!((combined.score_multiplier() - expected_score).abs() < 1e-4);
    assert!((combined.opponent_ovr_bonus() - 5.5).abs() < 1e-4);

    // Locked modifiers are rejected on a fresh save.
    let mut fresh = CasinoMeta::default();
    assert!(start_run_with_modifiers(
        &mut fresh,
        StarterArchetype::PaceMerchants,
        88,
        &[RunModifier::HyperMode]
    )
    .is_err());
}

#[test]
fn name_generator_is_unique_and_large_enough() {
    assert!(FIRST_NAMES.len() >= 100);
    assert!(LAST_NAMES.len() >= 120);
    let unique_first: std::collections::BTreeSet<&str> = FIRST_NAMES.iter().copied().collect();
    let unique_last: std::collections::BTreeSet<&str> = LAST_NAMES.iter().copied().collect();
    assert_eq!(unique_first.len(), FIRST_NAMES.len());
    assert_eq!(unique_last.len(), LAST_NAMES.len());

    for index in 0..100usize {
        let archetype = StarterArchetype::ALL[index % StarterArchetype::ALL.len()];
        let squad = super::archetypes::generate_starter_squad(archetype, 1000 + index as u64);
        let surnames: std::collections::BTreeSet<&str> = squad
            .iter()
            .filter_map(|player| player.name.split_whitespace().last())
            .collect();
        assert_eq!(surnames.len(), 18, "duplicate surname in squad {index}");
        let starters = super::run::auto_starters(&squad, Tactics::default());
        let starter_first_names: std::collections::BTreeSet<&str> = starters
            .iter()
            .filter_map(|id| squad.iter().find(|player| player.id == *id))
            .filter_map(|player| player.name.split_whitespace().next())
            .collect();
        assert_eq!(
            starter_first_names.len(),
            starters.len(),
            "duplicate first name in starting XI {index}"
        );
    }

    let mut rng = crate::rng::SplitMix64::new(4242);
    let mut next_id = 100;
    let existing = super::archetypes::generate_starter_squad(StarterArchetype::PaceMerchants, 7);
    let existing_last: std::collections::BTreeSet<String> = existing
        .iter()
        .filter_map(|player| player.name.split_whitespace().last())
        .map(str::to_string)
        .collect();
    for _ in 0..40 {
        let pack = super::run::generate_pack_players_for_squad(
            &mut rng,
            PackTier::Mythic,
            8,
            &mut next_id,
            &existing,
        );
        let pack_last: std::collections::BTreeSet<&str> = pack
            .iter()
            .filter_map(|player| player.name.split_whitespace().last())
            .collect();
        assert_eq!(pack_last.len(), pack.len(), "duplicate pack surname");
        assert!(
            pack_last.iter().all(|name| !existing_last.contains(*name)),
            "pack surname collided with squad surname"
        );
    }
}

#[test]
fn legacy_casino_payloads_upgrade_with_serde_defaults() {
    let mut meta = veteran_test_meta();
    let mut run = start_run(&mut meta, StarterArchetype::PaceMerchants, 4).expect("run");
    let report = fake_report(&run, 1, 0, 0);
    run.finish_match(&mut meta, &report, None, None);
    let mut run_value = serde_json::to_value(&run).expect("run json");
    if let Some(object) = run_value.as_object_mut() {
        for key in [
            "run_modifiers",
            "packs_bought_this_shop",
            "perk_upgrades_bought",
            "clinics_bought",
            "active_booster",
            "perk_level_tokens",
            "hearts_lost",
            "last_clinic",
        ] {
            object.remove(key);
        }
        if let Some(payout) = object
            .get_mut("last_payout")
            .and_then(|v| v.as_object_mut())
        {
            payout.remove("fortress_bonus_chips");
        }
    }
    let upgraded_run: CasinoRun = serde_json::from_value(run_value).expect("legacy run");
    assert!(upgraded_run.run_modifiers.is_empty());
    assert_eq!(upgraded_run.packs_bought_this_shop, 0);
    assert_eq!(upgraded_run.hearts_lost, 0);
    assert!(upgraded_run.active_booster.is_none());
    assert_eq!(
        upgraded_run
            .last_payout
            .as_ref()
            .unwrap()
            .fortress_bonus_chips,
        0
    );

    let mut stats_value = serde_json::to_value(&meta.lifetime_stats).expect("lifetime stats json");
    if let Some(object) = stats_value.as_object_mut() {
        for key in [
            "max_evolutions_in_run",
            "cleared_archetypes_15",
            "hyper_runs_cleared",
            "high_stakes_runs_cleared",
            "flawless_15_clears",
            "sudden_death_shootout_wins",
        ] {
            object.remove(key);
        }
    }
    let upgraded_stats: super::run::CasinoLifetimeStats =
        serde_json::from_value(stats_value).expect("legacy stats");
    assert_eq!(upgraded_stats.max_evolutions_in_run, 0);
    assert!(upgraded_stats.cleared_archetypes_15.is_empty());
    assert_eq!(upgraded_stats.hyper_runs_cleared, 0);

    record_hall_of_fame(&mut meta, &upgraded_run);
    let entry = meta.hall_of_fame[0].clone();
    let mut entry_value = serde_json::to_value(&entry).expect("entry json");
    if let Some(object) = entry_value.as_object_mut() {
        object.remove("run_modifiers");
        object.remove("score_multiplier");
    }
    let upgraded_entry: super::run::CasinoHallOfFameEntry =
        serde_json::from_value(entry_value).expect("legacy entry");
    assert!(upgraded_entry.run_modifiers.is_empty());
    assert_eq!(upgraded_entry.score_multiplier, 1.0);
}
