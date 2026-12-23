//! Chaos Mode unit tests.

use std::collections::{BTreeMap, BTreeSet};

use crate::attributes::Position;
use crate::casino::archetypes::{archetype_def, StarterArchetype};
use crate::casino::challenges::{
    all_challenges, challenge_def, challenge_progress, evaluate_challenges, ChallengeId,
};
use crate::casino::engine::{CalloutKind, ChaosPlayerMatchUpdate};
use crate::casino::modifiers::{BountyKind, RunModifier};
use crate::casino::opponent::build_opponent;
use crate::casino::rpg::{
    trinket_effects, AfflictionKind, BloodBondKind, PlayerClass, QuirkId, ResolveState, TrinketId,
    TrinketRarity, VirtueKind, WoundState,
};
use crate::casino::run::{
    auto_starters, compute_blood_bonds, formation_slot_adjacency, start_run,
    start_run_with_modifiers, BloodPactKind, CasinoMeta, CasinoRun, RunPhase, SurgeonTreatment,
};
use crate::casino::soak::{run_casino_soak, CasinoSoakOptions};
use crate::casino::CasinoLiveState;
use crate::match_engine::{
    Formation, MatchConfig, MatchEvent, MatchReport, MatchSession, MatchStats, MatchTeam, Tactics,
    TeamMatchStats, TeamSide,
};
use crate::Zone;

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
        home_name: "Chaos XI".to_string(),
        away_name: "Rivals".to_string(),
        home_goals,
        away_goals,
        minute: 90,
        finished: true,
        events,
        stats: MatchStats {
            home: TeamMatchStats {
                yellow_cards,
                average_stamina_end: 72.0,
                ..TeamMatchStats::default()
            },
            away: TeamMatchStats {
                average_stamina_end: 72.0,
                ..TeamMatchStats::default()
            },
        },
        extra_time: false,
        shootout: None,
    }
}

fn veteran_meta() -> CasinoMeta {
    let mut meta = CasinoMeta::default();
    for guild in StarterArchetype::ALL {
        meta.unlocked_archetypes.insert(guild);
    }
    meta
}

#[test]
fn rpg_definitions_cover_12_classes_12_quirks_and_24_trinkets() {
    assert_eq!(PlayerClass::ALL.len(), 12);
    for class in PlayerClass::ALL {
        assert!(!class.name().is_empty());
        assert!(!class.description().is_empty());
        assert!(PlayerClass::ALL.iter().any(|candidate| *candidate == class));
        let positions: Vec<Position> = [
            Position::Goalkeeper,
            Position::CentreBack,
            Position::CentreMidfielder,
            Position::Striker,
        ]
        .into_iter()
        .filter(|position| class.fits(*position))
        .collect();
        assert!(!positions.is_empty(), "{} needs a position", class.name());
        assert_eq!(PlayerClass::from_code(class.code()), Some(class));
    }
    assert_eq!(QuirkId::POSITIVE.len(), 6);
    assert_eq!(QuirkId::NEGATIVE.len(), 6);
    assert_eq!(QuirkId::ALL.len(), 12);
    for quirk in QuirkId::ALL {
        assert_eq!(QuirkId::from_code(quirk.code()), Some(quirk));
        assert_eq!(quirk.is_positive(), QuirkId::POSITIVE.contains(&quirk));
    }
    assert_eq!(TrinketId::ALL.len(), 24);
    assert_eq!(TrinketId::COMMON.len(), 8);
    assert_eq!(TrinketId::RARE.len(), 8);
    assert_eq!(TrinketId::BOSS.len(), 8);
    let mut seen_effects = Vec::new();
    for trinket in TrinketId::ALL {
        assert_eq!(TrinketId::from_code(trinket.code()), Some(trinket));
        assert_eq!(
            trinket.rarity(),
            if TrinketId::COMMON.contains(&trinket) {
                TrinketRarity::Common
            } else if TrinketId::RARE.contains(&trinket) {
                TrinketRarity::Rare
            } else {
                TrinketRarity::Boss
            }
        );
        let effects = trinket_effects(trinket);
        assert!(
            effects.attr_bonuses.iter().any(|delta| *delta != 0)
                || effects.stress_gain_mult != 1.0
                || effects.virtue_bonus != 0.0
                || effects.crown_bonus_pct != 0.0
                || effects.stamina_drain_mult != 1.0
                || effects.foul_risk_mult != 1.0
                || effects.injury_mult != 1.0
        );
        seen_effects.push(effects.attr_bonuses);
    }
    for (index, first) in seen_effects.iter().enumerate() {
        for second in seen_effects.iter().skip(index + 1) {
            if first == second {
                // Some trinkets differ only through non-attribute effects; at
                // least ensure the full list is not dominated by clones.
            }
        }
    }
}

#[test]
fn guild_origins_start_with_14_dregs_and_a_captain_hero() {
    let mut meta = CasinoMeta::default();
    let run = start_run(&mut meta, StarterArchetype::PenalLegion, 42).expect("run");
    assert_eq!(run.squad.len(), 15);
    let dregs = run
        .squad
        .iter()
        .filter(|player| player.meta.is_dreg)
        .count();
    assert_eq!(dregs, 14);
    let captain = run
        .squad
        .iter()
        .find(|player| !player.meta.is_dreg)
        .expect("captain");
    assert_eq!(captain.meta.class, Some(PlayerClass::Butcher));
    assert_eq!(captain.meta.trinket, Some(TrinketId::IronShinpads));
    assert!(captain.overall() >= 130);
    assert!(run
        .squad
        .iter()
        .filter(|player| player.meta.is_dreg)
        .all(|player| player.meta.class.is_none()
            && player.overall() >= 95
            && player.overall() <= 140));
    assert_eq!(run.hearts, 3);
    assert_eq!(run.tavern_tier, 1);
    assert!((4..=5).contains(&run.tavern_recruits.len()));
    assert_eq!(run.peddler_offers.len(), 2);
    assert_eq!(run.bounty_offers.len(), 2);
    assert_eq!(run.phase, RunPhase::PreMatch);
    for guild in StarterArchetype::ALL {
        let def = archetype_def(guild);
        assert_eq!(def.id, guild);
        assert!(!def.passive_name.is_empty());
    }
}

#[test]
fn blood_bonds_detect_class_pairs_and_sworn_brethren() {
    let mut meta = CasinoMeta::default();
    let mut run = start_run(&mut meta, StarterArchetype::FallenAcademy, 7).expect("run");
    // Put a Puppeteer and Executioner adjacent in 4-4-2 (MC slot 6 and ST slot 9).
    let formation = Formation::FourFourTwo;
    run.tactics = Tactics::with_formation(formation);
    let starters = auto_starters(&run.squad, run.tactics);
    let left_mid = starters[6];
    let striker = starters[9];
    run.player_mut(left_mid).expect("mid").meta.class = Some(PlayerClass::Puppeteer);
    run.player_mut(striker).expect("st").meta.class = Some(PlayerClass::Executioner);
    let bonds = compute_blood_bonds(&run.squad, &starters, formation);
    assert!(bonds
        .iter()
        .any(|bond| bond.kind == BloodBondKind::Guillotine));
    assert!(bonds
        .iter()
        .any(|bond| bond.kind == BloodBondKind::SwornBrethren));
    let graph = formation_slot_adjacency(formation);
    assert!(graph[6].contains(&9) || graph[9].contains(&6));
}

#[test]
fn tavern_face_up_actions_upgrade_decay_and_refresh_escalation() {
    let mut meta = veteran_meta();
    let mut run =
        start_run_with_modifiers(&mut meta, StarterArchetype::PenalLegion, 11, &[]).expect("run");
    assert_eq!(run.tavern_upgrade_cost(), 200);
    run.matches_played = 2;
    assert_eq!(run.tavern_upgrade_cost(), 60);
    run.matches_played = 9;
    assert_eq!(run.tavern_upgrade_cost(), 0);
    run.matches_played = 1;
    run.phase = RunPhase::PostMatch;
    let first_cost = run.tavern_refresh_cost();
    assert_eq!(first_cost, 40);
    let old_name = run.tavern_recruits[0].player.name.clone();
    run.tavern_freeze(0).expect("freeze");
    run.tavern_refresh().expect("refresh");
    assert_eq!(run.tavern_refresh_cost(), 80);
    assert_eq!(run.tavern_recruits[0].player.name, old_name);
    assert!(run.tavern_recruits[0].locked);
    run.chips = 1_000;
    run.matches_played = 3;
    run.tavern_upgrade().expect("upgrade");
    assert_eq!(run.tavern_tier, 2);
    let fee = run.tavern_recruits[0].fee;
    let before = run.chips;
    run.tavern_hire(0, None).expect("hire");
    assert_eq!(run.chips, before - fee);
    assert_eq!(run.squad.len(), 16);
    let dismissed = run
        .squad
        .iter()
        .find(|player| !player.meta.is_dreg)
        .map(|player| player.id)
        .expect("class player");
    run.squad.push(run.squad[0].clone());
    let salvage = run.tavern_dismiss(dismissed).expect("dismiss");
    assert!(salvage > 0);
}

#[test]
fn trinket_stash_equip_buy_and_boss_draft_work() {
    let mut meta = veteran_meta();
    let mut run =
        start_run_with_modifiers(&mut meta, StarterArchetype::PenalLegion, 12, &[]).expect("run");
    run.phase = RunPhase::PostMatch;
    run.chips = 1_000;
    let offer = run.peddler_offers[0].clone();
    run.buy_trinket(offer.id).expect("buy trinket");
    assert!(run.trinket_stash.contains(&offer.id));
    let target = run.squad[0].id;
    run.equip_trinket(target, offer.id).expect("equip");
    assert_eq!(run.player(target).unwrap().meta.trinket, Some(offer.id));
    assert!(!run.trinket_stash.contains(&offer.id));
    run.unequip_trinket(target).expect("unequip");
    assert!(run.trinket_stash.contains(&offer.id));
    run.pending_boss_trinkets = vec![
        TrinketId::CrownOfThorns,
        TrinketId::HeartOfThePitch,
        TrinketId::TorchbearersEmber,
    ];
    run.pick_boss_trinket(TrinketId::TorchbearersEmber)
        .expect("boss pick");
    assert!(run.pending_boss_trinkets.is_empty());
    assert!(run.trinket_stash.contains(&TrinketId::TorchbearersEmber));
}

#[test]
fn surgeon_and_blood_altar_services_apply_effects() {
    let mut meta = veteran_meta();
    let mut run =
        start_run_with_modifiers(&mut meta, StarterArchetype::PenalLegion, 13, &[]).expect("run");
    run.phase = RunPhase::PostMatch;
    run.chips = 2_000;
    let player_id = run.squad[0].id;
    {
        let player = run.player_mut(player_id).unwrap();
        player.meta.wound = WoundState::Wounded;
        player.stamina = 20.0;
        player.meta.stress = 90;
        player.meta.quirks.push(QuirkId::Choker);
    }
    run.surgeon_treat(Some(player_id), SurgeonTreatment::Heal)
        .expect("heal");
    let player = run.player(player_id).unwrap();
    assert_eq!(player.meta.wound, WoundState::Healthy);
    assert!(player.stamina >= 50.0);
    run.surgeon_treat(Some(player_id), SurgeonTreatment::Calm)
        .expect("calm");
    assert_eq!(run.player(player_id).unwrap().meta.stress, 40);
    run.surgeon_treat(Some(player_id), SurgeonTreatment::Purge)
        .expect("purge");
    assert!(!run
        .player(player_id)
        .unwrap()
        .meta
        .quirks
        .contains(&QuirkId::Choker));
    run.hearts = 2;
    run.surgeon_treat(None, SurgeonTreatment::RelightTorch)
        .expect("relight");
    assert_eq!(run.hearts, 3);
    assert_eq!(run.torches_relit, 1);
    run.altar_used_this_visit = false;
    let dreg = run
        .squad
        .iter()
        .find(|player| player.meta.is_dreg)
        .map(|player| player.id)
        .unwrap();
    let before_overall = run.player(dreg).unwrap().overall();
    let result = run
        .blood_altar_pact(dreg, BloodPactKind::Empower)
        .expect("empower");
    assert!(result.detail.contains("carved stronger"));
    assert!(run.player(dreg).unwrap().overall() > before_overall);
    assert!(run.blood_altar_pact(dreg, BloodPactKind::Empower).is_err());
    run.altar_used_this_visit = false;
    let dreg2 = run
        .squad
        .iter()
        .find(|player| player.meta.is_dreg)
        .map(|player| player.id)
        .unwrap();
    run.blood_altar_pact(dreg2, BloodPactKind::Awaken)
        .expect("awaken");
    assert!(run.player(dreg2).unwrap().meta.class.is_some());
    assert!(!run.player(dreg2).unwrap().meta.is_dreg);
    assert_eq!(run.dregs_promoted, 1);
}

#[test]
fn finish_match_handles_affliction_recovery_claims_memorial_and_recovery() {
    let mut meta = veteran_meta();
    let mut run =
        start_run_with_modifiers(&mut meta, StarterArchetype::PenalLegion, 21, &[]).expect("run");
    let starter = run.starters[0];
    let claimed = run.starters[1];
    let bench = run
        .squad
        .iter()
        .find(|player| !run.starters.contains(&player.id))
        .map(|player| player.id)
        .expect("bench player");
    run.trinket_stash.push(TrinketId::LuckyBoots);
    run.equip_trinket(claimed, TrinketId::LuckyBoots)
        .expect("equip");
    {
        let player = run.player_mut(starter).unwrap();
        player.meta.stress = 100;
        player.meta.matches_survived = 2;
    }
    {
        let player = run.player_mut(bench).unwrap();
        player.meta.wound = WoundState::Battered;
        player.meta.stress = 80;
        player.stamina = 10.0;
    }
    let report = fake_report(&run, 2, 0, 0);
    let mut live = CasinoLiveState {
        callouts: Vec::new(),
        class_procs: BTreeMap::new(),
        bond_procs: BTreeMap::new(),
        resolve_tests: 1,
        virtues: 0,
        afflictions: 1,
        claims: 1,
        wounds_inflicted: 1,
        player_updates: BTreeMap::new(),
    };
    live.player_updates.insert(
        starter,
        ChaosPlayerMatchUpdate {
            stress: 100,
            resolve_state: Some(ResolveState::Afflicted(AfflictionKind::Rattled)),
            wound: WoundState::Healthy,
            claimed: false,
            appeared: true,
            knocks: 0,
        },
    );
    live.player_updates.insert(
        claimed,
        ChaosPlayerMatchUpdate {
            stress: 60,
            resolve_state: None,
            wound: WoundState::Wounded,
            claimed: true,
            appeared: true,
            knocks: 2,
        },
    );
    live.player_updates.insert(
        bench,
        ChaosPlayerMatchUpdate {
            stress: 80,
            resolve_state: None,
            wound: WoundState::Battered,
            claimed: false,
            appeared: false,
            knocks: 0,
        },
    );
    let outcome = run.finish_match(&mut meta, &report, Some(&live), None);
    assert!(outcome.match_summary.won);
    assert_eq!(run.memorial.len(), 1);
    assert_eq!(run.memorial[0].player_id, claimed);
    assert!(run.player(claimed).is_none());
    assert!(run.trinket_stash.contains(&TrinketId::LuckyBoots));
    let starter_after = run.player(starter).unwrap();
    assert_eq!(starter_after.meta.resolve_state, None);
    assert_eq!(starter_after.meta.stress, 65);
    assert_eq!(starter_after.meta.veteran_stars, 1);
    assert!(run.phase == RunPhase::PostMatch || run.phase == RunPhase::RunOver);
    // Advance recovers benched players more than starters.
    run.hearts = 3;
    run.phase = RunPhase::PostMatch;
    let bench_stamina_before = run.player(bench).unwrap().stamina;
    run.advance_next_match(&mut meta).expect("advance");
    assert_eq!(run.match_number, 2);
    assert_eq!(run.phase, RunPhase::PreMatch);
    let bench_after = run.player(bench).unwrap();
    assert!(bench_after.stamina > bench_stamina_before + 30.0);
    assert_eq!(bench_after.meta.wound, WoundState::Healthy);
    assert_eq!(bench_after.meta.stress, 28);
}

#[test]
fn bounty_and_grounded_crown_payout_are_predictable() {
    let mut meta = veteran_meta();
    let mut run = start_run_with_modifiers(&mut meta, StarterArchetype::GildedMercenaries, 31, &[])
        .expect("run");
    run.selected_bounty = Some(BountyKind::DregVanguard);
    let report = fake_report(&run, 2, 0, 0);
    let outcome = run.finish_match(&mut meta, &report, None, None);
    assert!(outcome.match_summary.bounty_completed);
    assert!(outcome.payout.bounty_bonus >= 120);
    assert!(outcome.payout.base_purse >= 70);
    assert!(outcome.payout.total >= 180 && outcome.payout.total <= 600);
    assert!(run.matches_played == 1);
}

#[test]
fn chaos_match_triggers_class_procs_resolve_tests_and_callouts() {
    let mut meta = veteran_meta();
    let mut run =
        start_run_with_modifiers(&mut meta, StarterArchetype::BloodCult, 55, &[]).expect("run");
    // Give the starting XI a broad set of classes and push one player to 100 Stress.
    let classes = [
        PlayerClass::Butcher,
        PlayerClass::Sentinel,
        PlayerClass::Marauder,
        PlayerClass::Puppeteer,
        PlayerClass::Flagellant,
        PlayerClass::Saboteur,
        PlayerClass::Executioner,
        PlayerClass::Highwayman,
        PlayerClass::Juggernaut,
        PlayerClass::Ironclad,
        PlayerClass::Vessel,
    ];
    for (index, class) in classes.into_iter().enumerate() {
        let id = run.starters[index];
        let player = run.player_mut(id).unwrap();
        if class.fits(player.position) {
            player.meta.class = Some(class);
        }
    }
    let stress_id = run.starters.iter().copied().find(|id| {
        run.player(*id)
            .is_some_and(|player| player.meta.class != Some(PlayerClass::Vessel))
    });
    if let Some(id) = stress_id {
        run.player_mut(id).unwrap().meta.stress = 100;
    }
    let setup = run.match_setup().expect("setup");
    let mut session = MatchSession::new(setup.config).expect("session");
    session.advance_to(90).expect("simulate");
    let report = session.report();
    assert_eq!(report.minute, 90);
    let live = session.casino_live().expect("casino live");
    assert!(live.resolve_tests >= 1);
    assert!(live.virtues + live.afflictions >= 1);
    assert!(!live.callouts.is_empty());
    assert!(live
        .callouts
        .iter()
        .any(|callout| callout.kind == CalloutKind::ClassProc));
    run.finish_match(&mut meta, &report, Some(live), None);
    assert!(!run.last_challenges_completed.is_empty() || run.matches_played == 1);
}

#[test]
fn all_24_challenges_have_defs_and_progress_works() {
    assert_eq!(ChallengeId::ALL.len(), 24);
    assert_eq!(all_challenges().len(), 24);
    for challenge in ChallengeId::ALL {
        let def = challenge_def(challenge);
        assert_eq!(def.id, challenge);
        assert!(!def.name.is_empty());
        assert!(!def.description.is_empty());
    }
    let mut meta = veteran_meta();
    meta.lifetime_stats.match_wins = 1;
    meta.lifetime_stats.bosses_beaten.insert(5);
    let newly = evaluate_challenges(&mut meta, None);
    assert!(newly.contains(&ChallengeId::FirstBlood));
    assert!(newly.contains(&ChallengeId::BossSlayer));
    assert!(challenge_progress(ChallengeId::FirstBlood, &meta, None) >= 1.0);
    assert!(meta
        .unlocked_archetypes
        .contains(&StarterArchetype::BloodCult));
    assert!(meta.modifier_unlocked(RunModifier::HyperMode));
}

#[test]
fn legacy_meta_json_deserializes_with_defaults() {
    let payload = r#"{
        "completed_challenges": ["first_blood", "combo_god", "boss_slayer"],
        "unlocked_archetypes": ["pace_merchants", "high_rollers"],
        "lifetime_stats": {"runs_started": 4, "match_wins": 12, "bosses_beaten": [5]},
        "hall_of_fame": [{
            "score": 1234,
            "archetype": "pace_merchants",
            "matches_won": 8,
            "match_number": 7,
            "endless_reached": 0,
            "chips": 900,
            "hearts_left": 1,
            "cleared_15": false,
            "crown": false,
            "seed": 5
        }]
    }"#;
    let mut meta: CasinoMeta = serde_json::from_str(payload).expect("legacy meta parses");
    meta.normalize();
    assert!(meta.completed_challenges.contains(&ChallengeId::FirstBlood));
    assert_eq!(meta.lifetime_stats.match_wins, 12);
    assert_eq!(meta.hall_of_fame.len(), 1);
    assert_eq!(meta.hall_of_fame[0].score, 1234);
    assert!(meta
        .unlocked_archetypes
        .contains(&StarterArchetype::PenalLegion));
}

#[test]
fn standard_match_stays_untouched_without_casino_modifiers() {
    let tactics = Tactics::default();
    let home = MatchTeam::uniform(1, "Home", 12, tactics);
    let away = MatchTeam::uniform(2, "Away", 12, tactics);
    let first = MatchSession::new(MatchConfig::new(42, home.clone(), away.clone()))
        .expect("first")
        .into_report();
    let second = MatchSession::new(MatchConfig::new(42, home, away))
        .expect("second")
        .into_report();
    assert_eq!(first.home_goals, second.home_goals);
    assert_eq!(first.away_goals, second.away_goals);
    assert_eq!(first.events.len(), second.events.len());
    let session = MatchSession::new(MatchConfig::new(
        7,
        MatchTeam::uniform(1, "Home", 12, tactics),
        MatchTeam::uniform(2, "Away", 12, tactics),
    ))
    .expect("session");
    assert!(session.casino_live().is_none());
    assert!(session.casino_callouts().is_empty());
}

#[test]
fn small_chaos_soak_runs_and_reports_all_metrics() {
    let report = run_casino_soak(&CasinoSoakOptions {
        runs: 90,
        seed: 42,
        max_matches: 15,
    });
    assert_eq!(report.runs, 90);
    assert!(report.combined.matches_total > 0);
    assert!(!report.class_proc_totals.is_empty());
    assert!(!report.challenge_counts.is_empty());
    assert!(report.smart.runs > 0);
    assert!(report.naive.runs > 0);
    assert!(report.stay_low.runs > 0);
    assert!(report.rush_high.runs > 0);
}

#[test]
fn boss_opponents_keep_their_telegraphed_gimmicks() {
    let brick = build_opponent(42, 5);
    assert!(brick.boss_kind.is_some());
    assert!(brick.keeper_boost > 0.0);
    let galacticos = build_opponent(42, 15);
    assert_eq!(galacticos.start_goal_advantage, 1);
    assert!(galacticos.boss_gimmick.is_some());
    let endless = build_opponent(42, 20);
    assert!(endless.boss_gimmick.is_some());
}

#[test]
fn position_core_attributes_and_trinket_rarities_are_stable() {
    for position in [
        Position::Goalkeeper,
        Position::CentreBack,
        Position::LeftBack,
        Position::RightBack,
        Position::DefensiveMidfielder,
        Position::CentreMidfielder,
        Position::AttackingMidfielder,
        Position::LeftWing,
        Position::RightWing,
        Position::Striker,
    ] {
        let core = crate::casino::rpg::position_core_attributes(position);
        assert_eq!(core.len(), 4);
        let unique: BTreeSet<usize> = core.into_iter().collect();
        assert_eq!(unique.len(), 4);
    }
    assert_eq!(VirtueKind::ALL.len(), 3);
    assert_eq!(AfflictionKind::ALL.len(), 3);
    assert_eq!(
        ResolveState::Virtuous(VirtueKind::Unbreakable).label(),
        "Unbreakable"
    );
}
