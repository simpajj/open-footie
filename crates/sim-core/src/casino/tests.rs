//! Casino Mode unit tests.

use std::collections::BTreeMap;

use crate::attributes::Position;
use crate::casino::archetypes::archetype_def;
use crate::casino::archetypes::StarterArchetype;
use crate::casino::challenges::{challenge_def, evaluate_challenges, ChallengeId};
use crate::casino::engine::{
    CalloutIntensity, CalloutKind, CasinoRuntime, FEVER_COOLDOWN_MINUTES, FEVER_DURATION_MINUTES,
};
use crate::casino::opponent::{build_opponent, BossKind};
use crate::casino::perks::{
    all_perks, evolution_for_base, perk_def, perk_stats, perk_unlocked, ready_evolutions,
    CasinoMatchModifiers, PerkId, PerkRarity, PerkStats, EVOLUTION_RECIPES,
};
use crate::casino::run::{start_run, CasinoMeta, CasinoRun, PackTier, RunPhase, TonicKind};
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
    for challenge in ChallengeId::ALL {
        let mut meta = CasinoMeta::default();
        match challenge {
            ChallengeId::FirstBlood => meta.lifetime_stats.match_wins = 1,
            ChallengeId::HatTrickHero => meta.lifetime_stats.max_goals_by_player = 3,
            ChallengeId::ComboGod => meta.lifetime_stats.best_peak_combo = 16,
            ChallengeId::DirtyDozen => meta.lifetime_stats.max_yellow_cards_in_win = 4,
            ChallengeId::Goalfest => meta.lifetime_stats.max_user_goals_in_match = 7,
            ChallengeId::ComebackKid => meta.lifetime_stats.wins_after_trailing_two = 1,
            ChallengeId::BrickWall => meta.lifetime_stats.best_clean_sheets_in_run = 3,
            ChallengeId::Evolutionist => meta.lifetime_stats.evolutions_forged = 1,
            ChallengeId::BossSlayer => {
                meta.lifetime_stats.bosses_beaten.insert(5);
            }
            ChallengeId::GiantKiller => {
                meta.lifetime_stats.bosses_beaten.insert(10);
            }
            ChallengeId::HighRoller => meta.lifetime_stats.best_chips_held = 3_000,
            ChallengeId::CasinoChampion => {
                meta.lifetime_stats.bosses_beaten.insert(15);
            }
        }
        let completed = evaluate_challenges(&mut meta, None);
        assert!(completed.contains(&challenge));
        assert!(meta.completed_challenges.contains(&challenge));
        let def = challenge_def(challenge);
        if let Some(perk) = def.unlock_perk {
            assert!(
                perk_unlocked(perk, &meta.completed_challenges),
                "{} reward perch",
                def.name
            );
        }
        if let Some(archetype) = def.unlock_archetype {
            assert!(meta.archetype_available(archetype));
        }
        if def.unlock_free_reroll {
            assert_eq!(meta.free_shop_rerolls(), 1);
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
    let mut run = start_run(&mut meta, StarterArchetype::HighRollers, 9).expect("run");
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

    // Free reroll from Evolutionist completed challenge.
    run.free_rerolls_left = meta.free_shop_rerolls();
    assert_eq!(run.free_rerolls_left, 1);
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
    assert_eq!(report.challenge_counts.len(), 12);
    let printed = format!("{:?}", report.gates());
    assert!(printed.contains("Smart 15-match clear rate"));
}
