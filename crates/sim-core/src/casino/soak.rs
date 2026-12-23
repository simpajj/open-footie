//! Parallel Chaos Mode balance soak with three automated manager bots.

use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;

use crate::match_engine::{
    Formation, Marking, MatchPlayerState, MatchReport, MatchSession, Mentality, PassingStyle,
    Pressing, Tactics, TeamSide,
};
use crate::rng::SplitMix64;

use super::archetypes::StarterArchetype;
use super::challenges::{challenge_def, ChallengeId};
use super::engine::CasinoLiveState;
use super::modifiers::BountyKind;
use super::rpg::{trinket_effects, BloodBondKind, PlayerClass, QuirkId, TrinketId, WoundState};
use super::run::{
    start_run_with_modifiers, BloodPactKind, CasinoMeta, CasinoRun, RunPhase, SurgeonTreatment,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotProfile {
    Naive,
    StayLow,
    RushHigh,
}

impl BotProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::Naive => "Naive",
            Self::StayLow => "Stay-Low (Brotherhood)",
            Self::RushHigh => "Rush-High (Mercenary)",
        }
    }

    pub fn is_smart(self) -> bool {
        !matches!(self, Self::Naive)
    }
}

#[derive(Debug, Clone)]
pub struct CasinoSoakOptions {
    pub runs: usize,
    pub seed: u64,
    pub max_matches: u32,
}

impl Default for CasinoSoakOptions {
    fn default() -> Self {
        Self {
            runs: 500,
            seed: 42,
            max_matches: 15,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RunStats {
    pub profile: Option<BotProfile>,
    pub cleared_15: bool,
    pub matches_played: u32,
    pub wins: u32,
    pub goals_total: u32,
    pub claims: u32,
    pub resolve_tests: u32,
    pub virtues: u32,
    pub afflictions: u32,
    pub wounds: u32,
    pub chips_earned: u64,
    pub chips_spent: u64,
    pub tavern_tier: u8,
    pub dregs_promoted: u32,
    pub bounties_completed: u32,
    pub class_procs: BTreeMap<PlayerClass, u32>,
    pub bond_procs: BTreeMap<BloodBondKind, u32>,
    pub achieved: BTreeSet<ChallengeId>,
}

#[derive(Debug, Clone, Default)]
pub struct Aggregate {
    pub runs: u32,
    pub cleared: u32,
    pub matches_total: u32,
    pub wins: u32,
    pub goals_total: u32,
    pub claims_total: u32,
    pub resolve_tests: u32,
    pub virtues: u32,
    pub afflictions: u32,
    pub wounds: u32,
    pub chips_earned: u64,
    pub chips_spent: u64,
    pub tavern_tier_sum: u64,
    pub dregs_promoted: u32,
    pub bounties_completed: u32,
    pub class_procs: BTreeMap<PlayerClass, u32>,
    pub bond_procs: BTreeMap<BloodBondKind, u32>,
    pub challenge_runs: BTreeMap<ChallengeId, u32>,
    pub challenge_runs_total: u32,
    pub tavern_tier_on_clear_sum: u64,
    pub cleared_count_tier: u32,
}

impl Aggregate {
    pub fn add(&mut self, stats: &RunStats) {
        self.runs += 1;
        if stats.cleared_15 {
            self.cleared += 1;
            self.tavern_tier_on_clear_sum += u64::from(stats.tavern_tier);
            self.cleared_count_tier += 1;
        }
        self.matches_total += stats.matches_played;
        self.wins += stats.wins;
        self.goals_total += stats.goals_total;
        self.claims_total += stats.claims;
        self.resolve_tests += stats.resolve_tests;
        self.virtues += stats.virtues;
        self.afflictions += stats.afflictions;
        self.wounds += stats.wounds;
        self.chips_earned += stats.chips_earned;
        self.chips_spent += stats.chips_spent;
        self.tavern_tier_sum += u64::from(stats.tavern_tier);
        self.dregs_promoted += stats.dregs_promoted;
        self.bounties_completed += stats.bounties_completed;
        for (&class, &count) in &stats.class_procs {
            *self.class_procs.entry(class).or_insert(0) += count;
        }
        for (&bond, &count) in &stats.bond_procs {
            *self.bond_procs.entry(bond).or_insert(0) += count;
        }
        self.challenge_runs_total += 1;
        for challenge in &stats.achieved {
            *self.challenge_runs.entry(*challenge).or_insert(0) += 1;
        }
    }

    pub fn merge(&mut self, other: &Aggregate) {
        self.runs += other.runs;
        self.cleared += other.cleared;
        self.matches_total += other.matches_total;
        self.wins += other.wins;
        self.goals_total += other.goals_total;
        self.claims_total += other.claims_total;
        self.resolve_tests += other.resolve_tests;
        self.virtues += other.virtues;
        self.afflictions += other.afflictions;
        self.wounds += other.wounds;
        self.chips_earned += other.chips_earned;
        self.chips_spent += other.chips_spent;
        self.tavern_tier_sum += other.tavern_tier_sum;
        self.dregs_promoted += other.dregs_promoted;
        self.bounties_completed += other.bounties_completed;
        self.challenge_runs_total += other.challenge_runs_total;
        self.tavern_tier_on_clear_sum += other.tavern_tier_on_clear_sum;
        self.cleared_count_tier += other.cleared_count_tier;
        for (&class, &count) in &other.class_procs {
            *self.class_procs.entry(class).or_insert(0) += count;
        }
        for (&bond, &count) in &other.bond_procs {
            *self.bond_procs.entry(bond).or_insert(0) += count;
        }
        for (&challenge, &count) in &other.challenge_runs {
            *self.challenge_runs.entry(challenge).or_insert(0) += count;
        }
    }

    pub fn clear_rate(&self) -> f64 {
        if self.runs == 0 {
            0.0
        } else {
            self.cleared as f64 / self.runs as f64
        }
    }

    pub fn claims_per_run(&self) -> f64 {
        if self.runs == 0 {
            0.0
        } else {
            self.claims_total as f64 / self.runs as f64
        }
    }

    pub fn resolve_per_match(&self) -> f64 {
        if self.matches_total == 0 {
            0.0
        } else {
            self.resolve_tests as f64 / self.matches_total as f64
        }
    }

    pub fn virtue_rate(&self) -> f64 {
        if self.resolve_tests == 0 {
            0.0
        } else {
            self.virtues as f64 / self.resolve_tests as f64
        }
    }

    pub fn avg_tavern_tier(&self) -> f64 {
        if self.runs == 0 {
            0.0
        } else {
            self.tavern_tier_sum as f64 / self.runs as f64
        }
    }

    pub fn avg_tavern_tier_on_clear(&self) -> f64 {
        if self.cleared_count_tier == 0 {
            0.0
        } else {
            self.tavern_tier_on_clear_sum as f64 / self.cleared_count_tier as f64
        }
    }
}

#[derive(Debug, Clone)]
pub struct CasinoSoakReport {
    pub runs: usize,
    pub seed: u64,
    pub naive: Aggregate,
    pub stay_low: Aggregate,
    pub rush_high: Aggregate,
    pub smart: Aggregate,
    pub combined: Aggregate,
    pub challenge_counts: BTreeMap<ChallengeId, (u32, f64)>,
    pub class_proc_totals: BTreeMap<PlayerClass, u32>,
    pub zero_proc_classes: Vec<PlayerClass>,
    pub missing_challenges: Vec<ChallengeId>,
}

impl CasinoSoakReport {
    pub fn print(&self) {
        println!("Chaos Mode balance soak");
        println!("  seed          {}", self.seed);
        println!("  runs          {}", self.runs);
        println!();
        println!("CLEAR RATES & SKILL EXPRESSION");
        for (label, agg) in [
            ("Naive", &self.naive),
            ("Stay-Low", &self.stay_low),
            ("Rush-High", &self.rush_high),
        ] {
            println!(
                "  {:<10} clear {:5.1}%  ·  matches {:<5} ·  avg Tavern Tier {:.2} (on clear {:.2})  ·  avg Crowns earned {:.0}",
                label,
                agg.clear_rate() * 100.0,
                agg.matches_total,
                agg.avg_tavern_tier(),
                agg.avg_tavern_tier_on_clear(),
                if agg.runs == 0 { 0.0 } else { agg.chips_earned as f64 / agg.runs as f64 },
            );
        }
        println!(
            "  Smart gap     Stay-Low vs Rush-High {:+.1} pp  ·  Avg Smart {:5.1}% vs Naive {:5.1}% (lift {:+.1} pp)",
            (self.stay_low.clear_rate() - self.rush_high.clear_rate()) * 100.0,
            self.smart.clear_rate() * 100.0,
            self.naive.clear_rate() * 100.0,
            (self.smart.clear_rate() - self.naive.clear_rate()) * 100.0,
        );
        println!();
        println!("MORTALITY & STRESS");
        println!(
            "  Claims/run    Naive {:.2}  ·  Stay-Low {:.2}  ·  Rush-High {:.2}  ·  Smart {:.2}",
            self.naive.claims_per_run(),
            self.stay_low.claims_per_run(),
            self.rush_high.claims_per_run(),
            self.smart.claims_per_run(),
        );
        for (label, agg) in [
            ("Naive", &self.naive),
            ("Stay-Low", &self.stay_low),
            ("Rush-High", &self.rush_high),
            ("Smart", &self.smart),
        ] {
            println!(
                "  {:<10} Resolve tests/match {:.2}  ·  Virtue rate {:5.1}%  ·  Virtues {} / Afflictions {}",
                label,
                agg.resolve_per_match(),
                agg.virtue_rate() * 100.0,
                agg.virtues,
                agg.afflictions,
            );
        }
        println!();
        println!("CLASS PROC AUDIT (all runs)");
        for class in PlayerClass::ALL {
            let count = self.class_proc_totals.get(&class).copied().unwrap_or(0);
            let flag = if count == 0 { "  [ZERO PROC]" } else { "" };
            println!("  {:<14} {:>8} procs{flag}", class.name(), count);
        }
        println!();
        println!("CHALLENGE ACHIEVABILITY (24 active)");
        for challenge in ChallengeId::ALL {
            let def = challenge_def(challenge);
            let (count, pct) = self
                .challenge_counts
                .get(&challenge)
                .copied()
                .unwrap_or((0, 0.0));
            let flag = if count == 0 { "  [MISSING]" } else { "" };
            println!(
                "  {:<22} {:>4} runs {:>5.1}%  → {}{}",
                def.name, count, pct, def.reward_label, flag
            );
        }
        println!();
        println!("SANITY GATES");
        for (label, passed) in self.gates() {
            println!("  {:<62} {}", label, if passed { "PASS" } else { "FAIL" });
        }
    }

    pub fn gates(&self) -> Vec<(String, bool)> {
        let stay = self.stay_low.clear_rate() * 100.0;
        let rush = self.rush_high.clear_rate() * 100.0;
        let smart = self.smart.clear_rate() * 100.0;
        let naive = self.naive.clear_rate() * 100.0;
        let smart_claims = self.smart.claims_per_run();
        let stay_claims = self.stay_low.claims_per_run();
        let rush_claims = self.rush_high.claims_per_run();
        let naive_claims = self.naive.claims_per_run();
        let smart_resolve = self.smart.resolve_per_match();
        let stay_resolve = self.stay_low.resolve_per_match();
        let rush_resolve = self.rush_high.resolve_per_match();
        let smart_virtue = self.smart.virtue_rate() * 100.0;
        vec![
            (
                "Stay-Low clear rate in 50–80%".to_string(),
                (50.0..=80.0).contains(&stay),
            ),
            (
                "Rush-High clear rate in 50–80%".to_string(),
                (50.0..=80.0).contains(&rush),
            ),
            (
                "Smart clear-rate gap <= 18 pp".to_string(),
                (stay - rush).abs() <= 18.0,
            ),
            (
                "Average Smart clear rate beats Naive by >= +25 pp".to_string(),
                smart - naive >= 25.0,
            ),
            (
                "Both Smart squads claims per run in 0.2–1.2".to_string(),
                (0.2..=1.2).contains(&stay_claims)
                    && (0.2..=1.2).contains(&rush_claims)
                    && (0.2..=1.2).contains(&smart_claims),
            ),
            (
                "Naive Bot claims per run >= 2.0".to_string(),
                naive_claims >= 2.0,
            ),
            (
                "Both Smart squads Resolve tests/match in 0.4–1.5".to_string(),
                (0.4..=1.5).contains(&stay_resolve)
                    && (0.4..=1.5).contains(&rush_resolve)
                    && (0.4..=1.5).contains(&smart_resolve),
            ),
            ("Smart Virtue rate >= 38%".to_string(), smart_virtue >= 38.0),
            (
                "All 12 Classes record > 0 match procs".to_string(),
                self.zero_proc_classes.is_empty(),
            ),
            (
                "All 24 Challenges record >= 1 completion".to_string(),
                self.missing_challenges.is_empty(),
            ),
        ]
    }

    pub fn passes_gates(&self) -> bool {
        self.gates().iter().all(|(_, passed)| *passed)
    }
}

pub fn run_casino_soak(options: &CasinoSoakOptions) -> CasinoSoakReport {
    let runs = options.runs.max(3);
    let plans: Vec<(usize, BotProfile)> = (0..runs)
        .map(|index| {
            let profile = match index % 3 {
                0 => BotProfile::Naive,
                1 => BotProfile::StayLow,
                _ => BotProfile::RushHigh,
            };
            (index, profile)
        })
        .collect();
    let main_stats: Vec<RunStats> = plans
        .par_iter()
        .map(|(index, profile)| {
            let seed = options
                .seed
                .wrapping_add((*index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
                .wrapping_add(1);
            play_run(*profile, *index, seed, options.max_matches)
                .expect("chaos soak run should not fail")
        })
        .collect();

    let mut naive = Aggregate::default();
    let mut stay_low = Aggregate::default();
    let mut rush_high = Aggregate::default();
    let mut combined = Aggregate::default();
    for stats in &main_stats {
        combined.add(stats);
        match stats.profile {
            Some(BotProfile::Naive) => naive.add(stats),
            Some(BotProfile::StayLow) => stay_low.add(stats),
            Some(BotProfile::RushHigh) => rush_high.add(stats),
            None => {}
        }
    }
    let mut smart = Aggregate::default();
    smart.merge(&stay_low);
    smart.merge(&rush_high);

    let mut challenge_counts = BTreeMap::new();
    let mut missing_challenges = Vec::new();
    let denom = combined.challenge_runs_total.max(1);
    for challenge in ChallengeId::ALL {
        let count = combined
            .challenge_runs
            .get(&challenge)
            .copied()
            .unwrap_or(0);
        if count == 0 {
            missing_challenges.push(challenge);
        }
        challenge_counts.insert(challenge, (count, count as f64 / denom as f64 * 100.0));
    }
    let mut class_proc_totals = BTreeMap::new();
    let mut zero_proc_classes = Vec::new();
    for class in PlayerClass::ALL {
        let count = combined.class_procs.get(&class).copied().unwrap_or(0);
        if count == 0 {
            zero_proc_classes.push(class);
        }
        class_proc_totals.insert(class, count);
    }

    CasinoSoakReport {
        runs,
        seed: options.seed,
        naive,
        stay_low,
        rush_high,
        smart,
        combined,
        challenge_counts,
        class_proc_totals,
        zero_proc_classes,
        missing_challenges,
    }
}

fn soak_meta() -> CasinoMeta {
    let mut meta = CasinoMeta::default();
    for guild in StarterArchetype::ALL {
        meta.unlocked_archetypes.insert(guild);
    }
    meta
}

fn play_run(
    profile: BotProfile,
    run_index: usize,
    seed: u64,
    max_matches: u32,
) -> Result<RunStats, String> {
    let mut meta = soak_meta();
    let guild = StarterArchetype::ALL[(run_index / 3) % StarterArchetype::ALL.len()];
    let mut run = start_run_with_modifiers(&mut meta, guild, seed, &[])?;
    let mut stats = RunStats {
        profile: Some(profile),
        ..RunStats::default()
    };
    let mut guard = 0u32;
    while run.phase != RunPhase::RunOver && run.matches_played < max_matches && guard < 40 {
        guard += 1;
        match run.phase {
            RunPhase::PreMatch => {
                let tactics = if profile.is_smart() {
                    smart_tactics(&run)
                } else {
                    run.tactics
                };
                let lineup = pick_lineup(&run, profile.is_smart());
                run.update_lineup_tactics(Some(tactics), Some(lineup))?;
                if profile.is_smart() {
                    let choice = choose_bounty(&run, profile);
                    run.select_bounty(choice)?;
                }
                let (report, live, states) = simulate_bot_match(&mut run, profile)?;
                let outcome = run.finish_match(&mut meta, &report, live.as_ref(), Some(&states));
                let summary = &outcome.match_summary;
                stats.matches_played += 1;
                if summary.won {
                    stats.wins += 1;
                }
                stats.goals_total +=
                    u32::from(summary.user_goals) + u32::from(summary.opponent_goals);
                stats.resolve_tests += summary.resolve_tests;
                stats.virtues += summary.virtues;
                stats.afflictions += summary.afflictions;
                stats.wounds += summary.wounds_inflicted;
                if summary.match_number == 15 && summary.won {
                    stats.cleared_15 = true;
                }
                if run.phase == RunPhase::RunOver {
                    break;
                }
                if run.phase == RunPhase::AwaitingEndlessChoice {
                    run.bank_and_end(&mut meta)?;
                    break;
                }
                if run.matches_played >= max_matches {
                    break;
                }
                bot_post_match(&mut run, &mut meta, profile, run_index)?;
                if run.phase == RunPhase::PostMatch {
                    run.advance_next_match(&mut meta)?;
                }
            }
            RunPhase::PostMatch => {
                bot_post_match(&mut run, &mut meta, profile, run_index)?;
                if run.phase == RunPhase::PostMatch {
                    run.advance_next_match(&mut meta)?;
                }
            }
            RunPhase::AwaitingEndlessChoice => {
                run.bank_and_end(&mut meta)?;
                break;
            }
            RunPhase::RunOver => break,
        }
    }
    stats.claims = run.memorial.len() as u32;
    stats.chips_earned = u64::from(run.chips_earned);
    stats.chips_spent = u64::from(run.chips_spent);
    stats.tavern_tier = run.tavern_tier;
    stats.dregs_promoted = run.dregs_promoted;
    stats.bounties_completed = run.bounties_completed;
    stats.class_procs = run.class_proc_totals.clone();
    stats.bond_procs = run.bond_proc_totals.clone();
    stats.achieved = meta.completed_challenges.clone();
    if run.cleared_15 {
        stats.cleared_15 = true;
    }
    Ok(stats)
}

fn simulate_bot_match(
    run: &mut CasinoRun,
    profile: BotProfile,
) -> Result<(MatchReport, Option<CasinoLiveState>, Vec<MatchPlayerState>), String> {
    let setup = run.match_setup()?;
    let mut session = MatchSession::new(setup.config).map_err(|error| error.to_string())?;
    let mut switched = false;
    while !session.is_finished() {
        let next = (session.minute() + 5).min(session.max_minute());
        session
            .advance_to(next)
            .map_err(|error| error.to_string())?;
        if profile.is_smart() && !session.is_finished() {
            let minute = session.minute();
            if session.substitutions_left(TeamSide::Home) > 0 && try_smart_sub(&mut session, minute)
            {
                // keep rotating on the next five-minute window
            }
            if minute >= 60 && !switched {
                let (user, opponent) = session.score();
                if opponent > user {
                    let current = session.tactics(TeamSide::Home);
                    let chase = Tactics::with_marking(
                        current.formation,
                        Mentality::Overload,
                        PassingStyle::Direct,
                        Pressing::High,
                        Marking::ManMarking,
                    );
                    let _ = session.apply_tactics(TeamSide::Home, chase);
                    switched = true;
                }
            }
        }
    }
    let report = session.report();
    let live = session.casino_live().cloned();
    let states = session.player_states(TeamSide::Home);
    Ok((report, live, states))
}

fn try_smart_sub(session: &mut MatchSession, minute: u8) -> bool {
    let states = session.player_states(TeamSide::Home);
    let updates = session
        .casino_live()
        .map(|live| live.player_updates.clone())
        .unwrap_or_default();
    let stamina_threshold = if minute >= 50 {
        68.0
    } else if minute >= 30 {
        58.0
    } else {
        48.0
    };
    let mut candidates: Vec<(u8, f32, u32)> = states
        .iter()
        .filter(|state| state.on_pitch && !state.sent_off && !state.injured)
        .filter_map(|state| {
            let wound = updates
                .get(&state.player_id)
                .map(|update| update.wound)
                .unwrap_or(WoundState::Healthy);
            let wound_rank = wound.rank();
            if wound_rank >= 2 || state.stamina < stamina_threshold {
                Some((wound_rank, state.stamina, state.player_id))
            } else {
                None
            }
        })
        .collect();
    candidates.sort_by(|first, second| {
        second
            .0
            .cmp(&first.0)
            .then_with(|| {
                first
                    .1
                    .partial_cmp(&second.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| first.2.cmp(&second.2))
    });
    let Some((_, _, off_id)) = candidates.first().copied() else {
        return false;
    };
    let bench: Vec<(f32, u32)> = states
        .iter()
        .filter(|state| state.on_bench && !state.sent_off && !state.injured)
        .filter_map(|state| {
            let wound = updates
                .get(&state.player_id)
                .map(|update| update.wound)
                .unwrap_or(WoundState::Healthy);
            if wound == WoundState::Wounded {
                None
            } else {
                Some((
                    state.stamina
                        - if wound == WoundState::Battered {
                            10.0
                        } else {
                            0.0
                        },
                    state.player_id,
                ))
            }
        })
        .collect();
    let Some((_, on_id)) = bench
        .iter()
        .max_by(|first, second| {
            first
                .0
                .partial_cmp(&second.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| second.1.cmp(&first.1))
        })
        .copied()
    else {
        return false;
    };
    session.substitute(TeamSide::Home, off_id, on_id).is_ok()
}

fn pick_lineup(run: &CasinoRun, avoid_wounded: bool) -> Vec<u32> {
    let slots = run.tactics.formation.slots();
    let mut remaining: Vec<usize> = (0..run.squad.len()).collect();
    let mut starters = Vec::with_capacity(11);
    for slot in slots {
        let best = remaining
            .iter()
            .copied()
            .max_by(|first, second| {
                let score = |index: usize| -> f32 {
                    let player = &run.squad[index];
                    let fit = slot.positional_fit(player.position);
                    let ability = f32::from(player.overall());
                    let base = if avoid_wounded {
                        let wound_penalty = match player.meta.wound {
                            WoundState::Healthy => 0.0,
                            WoundState::Battered => 22.0,
                            WoundState::Wounded => 400.0,
                        };
                        let stamina_bonus = player.stamina * 0.85;
                        let tired_penalty = if player.stamina < 55.0 {
                            (55.0 - player.stamina) * 3.0
                        } else {
                            0.0
                        };
                        let stress_penalty = f32::from(player.meta.stress) * 0.08;
                        ability + stamina_bonus - tired_penalty - wound_penalty - stress_penalty
                    } else {
                        ability
                    };
                    fit.powi(2) * (base + 1.0)
                };
                score(*first)
                    .partial_cmp(&score(*second))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| run.squad[*second].id.cmp(&run.squad[*first].id))
            })
            .or_else(|| remaining.first().copied());
        let Some(index) = best else {
            break;
        };
        remaining.retain(|candidate| *candidate != index);
        starters.push(run.squad[index].id);
    }
    starters
}

fn smart_tactics(run: &CasinoRun) -> Tactics {
    use super::opponent::BossKind;
    if let Some(kind) = run.current_opponent().boss_kind {
        return match kind {
            BossKind::BrickWall | BossKind::Endless { tier: 2 } => Tactics::with_marking(
                Formation::FourFourTwo,
                Mentality::Overload,
                PassingStyle::Direct,
                Pressing::High,
                Marking::ManMarking,
            ),
            BossKind::SpeedDemons => Tactics::with_marking(
                Formation::FourThreeThree,
                Mentality::Attacking,
                PassingStyle::Short,
                Pressing::Normal,
                Marking::Zonal,
            ),
            BossKind::Galacticos => Tactics::with_marking(
                Formation::FourThreeThree,
                Mentality::Balanced,
                PassingStyle::Direct,
                Pressing::High,
                Marking::ManMarking,
            ),
            BossKind::Endless { tier } => match tier % 3 {
                1 => Tactics::with_marking(
                    Formation::FourThreeThree,
                    Mentality::Attacking,
                    PassingStyle::Short,
                    Pressing::Normal,
                    Marking::Zonal,
                ),
                2 => Tactics::with_marking(
                    Formation::FourFourTwo,
                    Mentality::Overload,
                    PassingStyle::Direct,
                    Pressing::High,
                    Marking::ManMarking,
                ),
                _ => Tactics::with_marking(
                    Formation::FourThreeThree,
                    Mentality::Balanced,
                    PassingStyle::Short,
                    Pressing::Normal,
                    Marking::Zonal,
                ),
            },
        };
    }
    let has_juggernaut = run
        .squad
        .iter()
        .any(|player| player.meta.class == Some(PlayerClass::Juggernaut));
    let has_puppeteer = run
        .squad
        .iter()
        .any(|player| player.meta.class == Some(PlayerClass::Puppeteer));
    let formation = if has_juggernaut {
        Formation::FourFourTwo
    } else if has_puppeteer {
        Formation::FourTwoThreeOne
    } else {
        Formation::FourThreeThree
    };
    let possession = run
        .squad
        .iter()
        .filter(|player| {
            matches!(
                player.meta.class,
                Some(PlayerClass::Puppeteer | PlayerClass::Flagellant | PlayerClass::Saboteur)
            )
        })
        .count();
    let direct = run
        .squad
        .iter()
        .filter(|player| {
            matches!(
                player.meta.class,
                Some(
                    PlayerClass::Highwayman
                        | PlayerClass::Juggernaut
                        | PlayerClass::Executioner
                        | PlayerClass::Marauder
                )
            )
        })
        .count();
    let passing = if possession > direct {
        PassingStyle::Short
    } else if direct > possession {
        PassingStyle::Direct
    } else {
        PassingStyle::Mixed
    };
    let marking = if run.match_number >= 10 {
        Marking::ManMarking
    } else {
        Marking::Mixed
    };
    Tactics::with_marking(
        formation,
        Mentality::Attacking,
        passing,
        Pressing::Normal,
        marking,
    )
}

fn choose_bounty(run: &CasinoRun, _profile: BotProfile) -> Option<usize> {
    if run.bounty_offers.is_empty() {
        return None;
    }
    let dreg_starters = run
        .starters
        .iter()
        .filter(|id| run.player(**id).is_some_and(|player| player.meta.is_dreg))
        .count();
    let has_dreg = run
        .bounty_offers
        .iter()
        .position(|bounty| *bounty == BountyKind::DregVanguard);
    if let Some(index) = has_dreg {
        if dreg_starters >= 3 {
            return Some(index);
        }
    }
    if let Some(index) = run
        .bounty_offers
        .iter()
        .position(|bounty| *bounty == BountyKind::CleanSheet)
    {
        return Some(index);
    }
    if let Some(index) = run
        .bounty_offers
        .iter()
        .position(|bounty| *bounty == BountyKind::GoalFest)
    {
        return Some(index);
    }
    Some(0)
}

fn bot_post_match(
    run: &mut CasinoRun,
    _meta: &mut CasinoMeta,
    profile: BotProfile,
    run_index: usize,
) -> Result<(), String> {
    if !run.pending_boss_trinkets.is_empty() {
        let choice = match profile {
            BotProfile::Naive => {
                let mut rng = SplitMix64::new(
                    run.seed ^ u64::from(run.match_number).wrapping_mul(0x9E37_79B9_7F4A_7C15),
                );
                run.pending_boss_trinkets[rng.range_usize(0, run.pending_boss_trinkets.len() - 1)]
            }
            _ => choose_best_boss_trinket(run),
        };
        run.pick_boss_trinket(choice)?;
    }
    if !run.in_hub() {
        return Ok(());
    }
    match profile {
        BotProfile::Naive => {
            let mut rng = SplitMix64::new(
                run.seed
                    ^ (u64::from(run.match_number) + (run_index as u64) * 31)
                        .wrapping_mul(0xBF58_476D_1CE4_E5B9),
            );
            if rng.chance(50) {
                let affordable: Vec<usize> = run
                    .tavern_recruits
                    .iter()
                    .enumerate()
                    .filter(|(_, recruit)| recruit.fee <= run.chips)
                    .map(|(index, _)| index)
                    .collect();
                if let Some(index) = (!affordable.is_empty())
                    .then(|| affordable[rng.range_usize(0, affordable.len() - 1)])
                {
                    let dismiss = if run.squad.len() >= 18 {
                        let index = rng.range_usize(0, run.squad.len() - 1);
                        Some(run.squad[index].id)
                    } else {
                        None
                    };
                    let _ = run.tavern_hire(index, dismiss);
                }
            }
            if rng.chance(18) {
                let _ = run.tavern_refresh();
            }
            if rng.chance(10) && run.peddler_offers.len() > 0 {
                let offers: Vec<(TrinketId, u32)> = run
                    .peddler_offers
                    .iter()
                    .map(|offer| (offer.id, offer.cost))
                    .collect();
                for (id, cost) in offers {
                    if run.chips >= cost {
                        let _ = run.buy_trinket(id);
                        break;
                    }
                }
            }
        }
        BotProfile::StayLow | BotProfile::RushHigh => {
            let rush = profile == BotProfile::RushHigh;
            // Care for Wounded players before discretionary spending.
            handle_surgeon(run, profile, true);
            equip_stash(run);
            // Tavern upgrade pacing.
            if run.tavern_tier < 4 {
                let cost = run.tavern_upgrade_cost();
                let reserve = if rush { 20 } else { 60 };
                let wants_upgrade = if rush {
                    run.chips >= cost + if run.tavern_tier == 1 { 80 } else { 240 }
                } else {
                    cost == 0 || cost <= if run.matches_played <= 1 { 60 } else { 40 }
                };
                if wants_upgrade && run.chips >= cost + reserve {
                    let _ = run.tavern_upgrade();
                }
            }
            // Refresh if the wagon is poor and there is surplus.
            if run.refresh_count_this_visit == 0 && run.chips > 160 {
                let refresh_cost = run.tavern_refresh_cost();
                let reserve = if rush { 120 } else { 80 };
                let has_good = run.tavern_recruits.iter().any(|recruit| {
                    recruit.fee <= run.chips.saturating_sub(reserve)
                        && recruit.player.overall() >= 128
                });
                if !has_good && run.chips >= refresh_cost + reserve {
                    let _ = run.tavern_refresh();
                }
            }
            // Hire recruits, up to two per visit for Rush-High.
            let hires = if rush { 2 } else { 1 };
            for _ in 0..hires {
                if let Some((index, dismiss_id)) = choose_hire(run, profile) {
                    let fee = run.tavern_recruits[index].fee;
                    let reserve = if rush { 0 } else { 20 };
                    if run.chips >= fee + reserve {
                        run.tavern_hire(index, dismiss_id)?;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            // Blood Altar: awaken one or two Dregs early.
            if !run.altar_used_this_visit && run.dregs_promoted < 2 {
                if let Some(dreg) = run
                    .squad
                    .iter()
                    .filter(|player| player.meta.is_dreg)
                    .max_by_key(|player| (player.overall(), player.matches_survived_score()))
                {
                    let id = dreg.id;
                    let _ = run.blood_altar_pact(id, BloodPactKind::Awaken);
                }
            }
            // Trinket peddler purchase and equip.
            if run.chips > 200 {
                let offer = run
                    .peddler_offers
                    .iter()
                    .filter(|offer| run.chips >= offer.cost + 140)
                    .min_by_key(|offer| offer.cost)
                    .map(|offer| offer.id);
                if let Some(id) = offer {
                    let _ = run.buy_trinket(id);
                }
            }
            equip_stash(run);
            handle_surgeon(run, profile, false);
        }
    }
    Ok(())
}

trait ScoreExt {
    fn matches_survived_score(&self) -> u16;
}

impl ScoreExt for super::run::CasinoPlayer {
    fn matches_survived_score(&self) -> u16 {
        self.meta.matches_survived
    }
}

fn choose_best_boss_trinket(run: &CasinoRun) -> TrinketId {
    let mut best = run.pending_boss_trinkets[0];
    let mut best_score = f32::MIN;
    for &id in &run.pending_boss_trinkets {
        let effects = trinket_effects(id);
        let mut score = effects.virtue_bonus * 50.0
            + effects.stress_gain_mult * -10.0
            + (effects.stress_gain_mult - 1.0) * -20.0
            + effects.stamina_drain_mult * -5.0
            + effects.crown_bonus_pct * 100.0
            + effects.virtue_bonus * 100.0;
        let attr_sum: i32 = effects
            .attr_bonuses
            .iter()
            .map(|delta| i32::from(*delta))
            .sum();
        score += attr_sum as f32 * 1.5;
        if score > best_score {
            best_score = score;
            best = id;
        }
    }
    best
}

fn choose_hire(run: &CasinoRun, profile: BotProfile) -> Option<(usize, Option<u32>)> {
    let reserve = match profile {
        BotProfile::RushHigh => 0,
        BotProfile::StayLow => 20,
        BotProfile::Naive => 0,
    };
    let rush = profile == BotProfile::RushHigh;
    let weakest = run
        .squad
        .iter()
        .filter(|_player| true)
        .min_by(|first, second| {
            let score = |player: &super::run::CasinoPlayer| -> i32 {
                let mut value = i32::from(player.overall());
                if player.meta.is_dreg {
                    value -= 25;
                }
                if player.meta.class.is_some() {
                    value += 20;
                }
                value += i32::from(player.meta.veteran_stars) * 8;
                value
            };
            score(first).cmp(&score(second))
        });
    let weakest_score = weakest.map_or(0, |player| {
        let mut value = i32::from(player.overall());
        if player.meta.is_dreg {
            value -= 25;
        }
        if player.meta.class.is_some() {
            value += 20;
        }
        value += i32::from(player.meta.veteran_stars) * 8;
        value
    });
    let full = run.squad.len() >= 18;
    let mut best: Option<(usize, f32)> = None;
    for (index, recruit) in run.tavern_recruits.iter().enumerate() {
        if recruit.fee > run.chips.saturating_sub(reserve) {
            continue;
        }
        let player = &recruit.player;
        let mut score = f32::from(player.overall());
        if player.meta.class == Some(PlayerClass::Vessel) {
            score += if rush { 6.0 } else { 34.0 };
        }
        for quirk in &player.meta.quirks {
            if quirk.is_positive() {
                score += 5.0;
            } else if *quirk == QuirkId::GlassBones {
                score -= if rush { 55.0 } else { 38.0 };
            } else {
                score -= 38.0;
            }
        }
        if matches!(
            player.meta.class,
            Some(PlayerClass::Executioner | PlayerClass::Juggernaut)
        ) {
            score += 14.0;
        }
        if player.age <= 21 {
            score += if rush { 0.0 } else { 8.0 };
        }
        for existing in &run.squad {
            let pair = (existing.meta.class, player.meta.class);
            let bonded = matches!(
                pair,
                (Some(PlayerClass::Puppeteer), Some(PlayerClass::Executioner))
                    | (Some(PlayerClass::Executioner), Some(PlayerClass::Puppeteer))
                    | (Some(PlayerClass::Butcher), Some(PlayerClass::Sentinel))
                    | (Some(PlayerClass::Sentinel), Some(PlayerClass::Butcher))
                    | (Some(PlayerClass::Marauder), Some(PlayerClass::Juggernaut))
                    | (Some(PlayerClass::Juggernaut), Some(PlayerClass::Marauder))
                    | (Some(PlayerClass::Flagellant), Some(PlayerClass::Saboteur))
                    | (Some(PlayerClass::Saboteur), Some(PlayerClass::Flagellant))
            );
            if bonded {
                score += 18.0;
                break;
            }
        }
        if run
            .squad
            .iter()
            .filter(|existing| existing.nation == player.nation)
            .count()
            >= 5
        {
            score += 4.0;
        }
        if full && score + 2.0 < weakest_score as f32 {
            continue;
        }
        if best.is_none_or(|(_, current)| score > current) {
            best = Some((index, score));
        }
    }
    let (index, score) = best?;
    if !full {
        let weakest_player_value = weakest.map_or(0.0, |player| {
            let mut value = f32::from(player.overall());
            if player.meta.class.is_some() {
                value += 20.0;
            }
            if player.meta.is_dreg {
                value -= 25.0;
            }
            value
        });
        if run.squad.len() >= 16 && score < weakest_player_value + 4.0 {
            return None;
        }
        return Some((index, None));
    }
    let dismiss = weakest
        .filter(|player| Some(player.id) != run.captain_id)
        .map(|player| player.id);
    Some((index, dismiss))
}

fn equip_stash(run: &mut CasinoRun) {
    let mut guard = 0;
    while !run.trinket_stash.is_empty() && guard < 8 {
        guard += 1;
        let trinket = run.trinket_stash[0];
        let target = run
            .squad
            .iter()
            .filter(|player| player.meta.trinket.is_none())
            .max_by_key(|player| (run.starters.contains(&player.id), player.overall()))
            .map(|player| player.id);
        let Some(target) = target else {
            break;
        };
        if run.equip_trinket(target, trinket).is_err() {
            break;
        }
    }
}

fn handle_surgeon(run: &mut CasinoRun, profile: BotProfile, urgent: bool) {
    let rush = profile == BotProfile::RushHigh;
    if urgent && run.hearts == 1 && run.torches_relit == 0 {
        let cost = run.surgeon_cost(SurgeonTreatment::RelightTorch);
        if run.chips >= cost + 80 {
            let _ = run.surgeon_treat(None, SurgeonTreatment::RelightTorch);
        }
    }
    // A Wounded player is one bad hit from being Claimed. Heal them first.
    let mut wounded: Vec<(u8, u32)> = run
        .squad
        .iter()
        .filter(|player| player.meta.wound == WoundState::Wounded)
        .map(|player| (player.overall(), player.id))
        .collect();
    wounded.sort_by(|first, second| second.cmp(first));
    let reserve = if rush { 0 } else { 60 };
    for (_overall, id) in wounded {
        let cost = run.surgeon_cost(SurgeonTreatment::Heal);
        if run.chips >= cost + reserve {
            let _ = run.surgeon_treat(Some(id), SurgeonTreatment::Heal);
        }
    }
    if urgent {
        // Calm only the truly desperate when immediate danger is handled.
        let stressed: Vec<(u8, u32)> = run
            .squad
            .iter()
            .filter(|player| player.meta.stress >= 92)
            .map(|player| (player.meta.stress, player.id))
            .collect();
        for (_stress, id) in stressed {
            let cost = run.surgeon_cost(SurgeonTreatment::Calm);
            if run.chips >= cost + 120 {
                let _ = run.surgeon_treat(Some(id), SurgeonTreatment::Calm);
            }
        }
        return;
    }
    if run.matches_played < 2 {
        return;
    }
    let stressed: Vec<(u8, u32)> = run
        .squad
        .iter()
        .filter(|player| player.meta.stress >= 85)
        .map(|player| (player.meta.stress, player.id))
        .collect();
    for (stress, id) in stressed {
        let cost = run.surgeon_cost(SurgeonTreatment::Calm);
        if stress >= 85 && run.chips >= cost + 100 {
            let _ = run.surgeon_treat(Some(id), SurgeonTreatment::Calm);
        }
    }
    let purge_reserve = if rush { 100 } else { 200 };
    let candidates: Vec<(u8, u32)> = run
        .squad
        .iter()
        .filter(|player| {
            player.meta.quirks.iter().any(|quirk| {
                matches!(
                    quirk,
                    QuirkId::GlassBones | QuirkId::HotHead | QuirkId::Choker | QuirkId::FrailLungs
                )
            })
        })
        .map(|player| (player.overall(), player.id))
        .collect();
    for (_overall, id) in candidates {
        let cost = run.surgeon_cost(SurgeonTreatment::Purge);
        if run.chips >= cost + purge_reserve {
            let _ = run.surgeon_treat(Some(id), SurgeonTreatment::Purge);
        }
    }
}
