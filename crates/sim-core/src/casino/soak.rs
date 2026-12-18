//! Parallel Casino balance and challenge soak.
//!
//! Runs a batch of full Casino runs across two automated manager profiles:
//! Naive (random drafts, default tactics, chaotic spending) and Smart (targets
//! evolutions, aligns tactics, upgrades weak squad slots, buys tonics).
//! A small targeted pass with aggressive/card-heavy/defensive builds ensures
//! niche challenges are exercised through the real engine.

use std::collections::{BTreeMap, BTreeSet};

use rayon::prelude::*;

use crate::match_engine::{
    Formation, Marking, MatchSession, Mentality, PassingStyle, Pressing, Tactics, TeamSide,
};
use crate::rng::SplitMix64;

use super::archetypes::StarterArchetype;
use super::challenges::{challenge_def, ChallengeId};
use super::perks::{perk_def, EvolutionRecipe, PerkId, EVOLUTION_RECIPES};
use super::run::{start_run, CasinoMeta, CasinoRun, PackTier, RunPhase, TonicKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotProfile {
    Naive,
    Smart,
}

impl BotProfile {
    pub fn label(self) -> &'static str {
        match self {
            Self::Naive => "Naive",
            Self::Smart => "Smart",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CasinoSoakOptions {
    pub runs: usize,
    pub seed: u64,
    /// Hard cap on matches per run, including Endless. Keeps very strong
    /// endless builds bounded in the soak.
    pub max_matches: u32,
}

impl Default for CasinoSoakOptions {
    fn default() -> Self {
        Self {
            runs: 500,
            seed: 42,
            max_matches: 35,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct RunStats {
    pub profile: Option<BotProfile>,
    pub cleared_15: bool,
    pub hearts_after_15: Option<u8>,
    pub matches_played: u32,
    pub wins: u32,
    pub goals_total: u32,
    pub evolutions_forged: u32,
    pub endless_reached: u32,
    pub clean_sheets: u32,
    pub max_chips_held: u32,
    pub chips_earned: u64,
    pub chips_spent: u64,
    pub peak_combo: u32,
    pub peak_combo_sum: u64,
    pub fever_triggers: u32,
    pub matches_early: u32,
    pub goals_early: u32,
    pub matches_late: u32,
    pub goals_late: u32,
    pub boss5_played: bool,
    pub boss5_won: bool,
    pub boss10_played: bool,
    pub boss10_won: bool,
    pub boss15_played: bool,
    pub boss15_won: bool,
    pub overall_match_apps: u32,
    pub overall_match_wins: u32,
    pub perk_apps: BTreeMap<PerkId, u32>,
    pub perk_wins: BTreeMap<PerkId, u32>,
    pub proc_totals: BTreeMap<PerkId, u32>,
    pub achieved: BTreeSet<ChallengeId>,
}

#[derive(Debug, Clone, Default)]
pub struct Aggregate {
    pub runs: u32,
    cleared: u32,
    cleared_with_evolution: u32,
    evolutions_on_clear: u32,
    hearts_on_clear_sum: u64,
    hearts_on_clear_count: u32,
    endless_sum: u64,
    endless_max: u32,
    endless_count: u32,
    boss5_played: u32,
    boss5_won: u32,
    boss10_played: u32,
    boss10_won: u32,
    boss15_played: u32,
    boss15_won: u32,
    matches_total: u32,
    goals_total: u32,
    matches_early: u32,
    goals_early: u32,
    matches_late: u32,
    goals_late: u32,
    fever_triggers: u64,
    peak_combo_sum: u64,
    chips_earned: u64,
    chips_spent: u64,
    overall_match_apps: u32,
    overall_match_wins: u32,
    perk_apps: BTreeMap<PerkId, u32>,
    perk_wins: BTreeMap<PerkId, u32>,
    proc_totals: BTreeMap<PerkId, u32>,
    challenge_runs: BTreeMap<ChallengeId, u32>,
    challenge_runs_total: u32,
}

impl Aggregate {
    pub fn add(&mut self, stats: &RunStats) {
        self.runs += 1;
        if stats.cleared_15 {
            self.cleared += 1;
            self.evolutions_on_clear += stats.evolutions_forged;
            if stats.evolutions_forged >= 1 {
                self.cleared_with_evolution += 1;
            }
            if let Some(hearts) = stats.hearts_after_15 {
                self.hearts_on_clear_sum += u64::from(hearts);
                self.hearts_on_clear_count += 1;
            }
            self.endless_sum += u64::from(stats.endless_reached);
            self.endless_max = self.endless_max.max(stats.endless_reached);
            self.endless_count += 1;
        }
        if stats.boss5_played {
            self.boss5_played += 1;
            if stats.boss5_won {
                self.boss5_won += 1;
            }
        }
        if stats.boss10_played {
            self.boss10_played += 1;
            if stats.boss10_won {
                self.boss10_won += 1;
            }
        }
        if stats.boss15_played {
            self.boss15_played += 1;
            if stats.boss15_won {
                self.boss15_won += 1;
            }
        }
        self.matches_total += stats.matches_played;
        self.goals_total += stats.goals_total;
        self.matches_early += stats.matches_early;
        self.goals_early += stats.goals_early;
        self.matches_late += stats.matches_late;
        self.goals_late += stats.goals_late;
        self.fever_triggers += u64::from(stats.fever_triggers);
        self.peak_combo_sum += stats.peak_combo_sum;
        self.chips_earned += stats.chips_earned;
        self.chips_spent += stats.chips_spent;
        self.overall_match_apps += stats.overall_match_apps;
        self.overall_match_wins += stats.overall_match_wins;
        for (&perk, &count) in &stats.perk_apps {
            *self.perk_apps.entry(perk).or_insert(0) += count;
        }
        for (&perk, &count) in &stats.perk_wins {
            *self.perk_wins.entry(perk).or_insert(0) += count;
        }
        for (&perk, &count) in &stats.proc_totals {
            *self.proc_totals.entry(perk).or_insert(0) += count;
        }
        self.challenge_runs_total += 1;
        for challenge in &stats.achieved {
            *self.challenge_runs.entry(*challenge).or_insert(0) += 1;
        }
    }

    fn clear_rate(&self) -> f64 {
        if self.runs == 0 {
            0.0
        } else {
            self.cleared as f64 / self.runs as f64
        }
    }

    fn boss_rate(&self, played: u32, won: u32) -> f64 {
        if played == 0 {
            0.0
        } else {
            won as f64 / played as f64
        }
    }
}

#[derive(Debug, Clone)]
pub struct PerkAuditRow {
    pub perk: PerkId,
    pub name: &'static str,
    pub procs_per_match: f64,
    pub win_lift_pp: f64,
    pub appearances: u32,
}

#[derive(Debug, Clone)]
pub struct CasinoSoakReport {
    pub runs: usize,
    pub seed: u64,
    pub naive: Aggregate,
    pub smart: Aggregate,
    pub combined: Aggregate,
    pub perk_audit: Vec<PerkAuditRow>,
    pub top_perks: Vec<PerkAuditRow>,
    pub bottom_perks: Vec<PerkAuditRow>,
    pub challenge_counts: BTreeMap<ChallengeId, (u32, f64)>,
    pub zero_proc_perks: Vec<PerkId>,
    pub smart_avg_goals_early: f64,
    pub smart_avg_goals_late: f64,
    pub smart_avg_fever_per_match: f64,
    pub smart_avg_peak_combo: f64,
    pub smart_avg_evolutions_per_win: f64,
    pub smart_avg_chips_earned_per_match: f64,
    pub smart_avg_chips_spent_per_match: f64,
    pub smart_avg_hearts_on_clear: f64,
    pub smart_avg_endless: f64,
    pub smart_max_endless: u32,
    pub smart_evolution_rate_on_wins: f64,
}

impl CasinoSoakReport {
    pub fn print(&self) {
        println!("Casino Mode balance soak");
        println!("  seed          {}", self.seed);
        println!("  runs          {}", self.runs);
        println!();
        println!("CLEAR RATES & PACING");
        println!(
            "  15-match clear rate    Naive {:.1}%  /  Smart {:.1}%  (lift {:+.1} pp)",
            self.naive.clear_rate() * 100.0,
            self.smart.clear_rate() * 100.0,
            (self.smart.clear_rate() - self.naive.clear_rate()) * 100.0
        );
        for (label, agg) in [("Naive", &self.naive), ("Smart", &self.smart)] {
            println!(
                "  {label} boss survival      M5 {:.1}% ({}/{})  ·  M10 {:.1}% ({}/{})  ·  M15 {:.1}% ({}/{})",
                agg.boss_rate(agg.boss5_played, agg.boss5_won) * 100.0,
                agg.boss5_won,
                agg.boss5_played,
                agg.boss_rate(agg.boss10_played, agg.boss10_won) * 100.0,
                agg.boss10_won,
                agg.boss10_played,
                agg.boss_rate(agg.boss15_played, agg.boss15_won) * 100.0,
                agg.boss15_won,
                agg.boss15_played,
            );
        }
        println!(
            "  Smart avg hearts on clear {:.2}  ·  avg evolutions/win {:.2}  ·  evolution in winning runs {:.1}%",
            self.smart_avg_hearts_on_clear,
            self.smart_avg_evolutions_per_win,
            self.smart_evolution_rate_on_wins * 100.0
        );
        println!(
            "  Smart Endless         avg {:.2}  ·  max Endless #{}",
            self.smart_avg_endless, self.smart_max_endless
        );
        println!();
        println!("SPECTACLE & ECONOMY (Smart Bot)");
        println!(
            "  avg goals/match       M1-5 {:.2}  ·  M11-15 {:.2}",
            self.smart_avg_goals_early, self.smart_avg_goals_late
        );
        println!(
            "  avg Fever triggers    {:.2} per match",
            self.smart_avg_fever_per_match
        );
        println!("  avg peak combo        x{:.1}", self.smart_avg_peak_combo);
        println!(
            "  avg Chips             earned {:.0} / spent {:.0} per match",
            self.smart_avg_chips_earned_per_match, self.smart_avg_chips_spent_per_match
        );
        println!();
        println!("PERK AUDIT");
        println!("  Top 5 win-rate-lift perks:");
        for row in &self.top_perks {
            println!(
                "    {:<22} lift {:+.1} pp  ·  {:.2} procs/match  ·  {} apps",
                row.name, row.win_lift_pp, row.procs_per_match, row.appearances
            );
        }
        println!("  Bottom 5 lowest-impact perks:");
        for row in &self.bottom_perks {
            println!(
                "    {:<22} lift {:+.1} pp  ·  {:.2} procs/match  ·  {} apps",
                row.name, row.win_lift_pp, row.procs_per_match, row.appearances
            );
        }
        println!("  Perk proc audit:");
        for row in &self.perk_audit {
            let flag = if row.procs_per_match <= 0.0 {
                "  [ZERO PROCS]"
            } else {
                ""
            };
            println!(
                "    {:<22} {:.2} procs/match  ·  lift {:+.1} pp{flag}",
                row.name, row.procs_per_match, row.win_lift_pp
            );
        }
        println!();
        println!("CHALLENGE ACHIEVABILITY (main + targeted pass)");
        for challenge in ChallengeId::ALL {
            let def = challenge_def(challenge);
            let (count, pct) = self
                .challenge_counts
                .get(&challenge)
                .copied()
                .unwrap_or((0, 0.0));
            println!(
                "  {:<18} {:>4} runs  {:>5.1}%  → {}",
                def.name, count, pct, def.reward_label
            );
        }
        println!();
        println!("SANITY GATES");
        for (label, passed) in self.gates() {
            println!("  {:<52} {}", label, if passed { "PASS" } else { "FAIL" });
        }
    }

    pub fn gates(&self) -> Vec<(String, bool)> {
        let smart_rate = self.smart.clear_rate() * 100.0;
        let naive_rate = self.naive.clear_rate() * 100.0;
        let all_challenges = ChallengeId::ALL.iter().all(|challenge| {
            self.challenge_counts
                .get(challenge)
                .is_some_and(|(count, _)| *count >= 1)
        });
        vec![
            (
                "Smart 15-match clear rate in 55%-85%".to_string(),
                (55.0..=85.0).contains(&smart_rate),
            ),
            (
                "Smart beats Naive by >= +20 pp".to_string(),
                smart_rate - naive_rate >= 20.0,
            ),
            (
                "Smart forges >=1 Evolution in >=60% of winning runs".to_string(),
                self.smart_evolution_rate_on_wins >= 0.60,
            ),
            (
                "All 12 challenges record >=1 verified completion".to_string(),
                all_challenges,
            ),
            (
                "Late-run M11-15 avg goals/match >= 3.8".to_string(),
                self.smart_avg_goals_late >= 3.8,
            ),
            (
                "Fever triggers in clean 2-5 per match range".to_string(),
                (2.0..=5.0).contains(&self.smart_avg_fever_per_match),
            ),
            (
                "Every perk (24 base + 8 evolved) has >0 procs".to_string(),
                self.zero_proc_perks.is_empty(),
            ),
        ]
    }

    pub fn passes_gates(&self) -> bool {
        self.gates().iter().all(|(_, passed)| *passed)
    }
}

/// Run a full Casino soak. Deterministic for a given seed and run count.
pub fn run_casino_soak(options: &CasinoSoakOptions) -> CasinoSoakReport {
    let runs = options.runs.max(2);
    let naive_runs = runs / 2;
    let plans: Vec<(usize, BotProfile)> = (0..runs)
        .map(|index| {
            let profile = if index < naive_runs {
                BotProfile::Naive
            } else {
                BotProfile::Smart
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
            let target = if *profile == BotProfile::Smart {
                Some(EVOLUTION_RECIPES[*index % EVOLUTION_RECIPES.len()])
            } else {
                None
            };
            play_run(
                *profile,
                *index,
                seed,
                options.max_matches,
                None,
                None,
                None,
                target,
            )
            .expect("casino soak run should not fail")
        })
        .collect();

    let mut naive = Aggregate::default();
    let mut smart = Aggregate::default();
    let mut combined = Aggregate::default();
    for stats in &main_stats {
        combined.add(stats);
        match stats.profile {
            Some(BotProfile::Naive) => naive.add(stats),
            Some(BotProfile::Smart) => smart.add(stats),
            None => {}
        }
    }

    // Targeted pass for niche challenges and under-picked builds.
    let targeted_plans = targeted_plans();
    let targeted_stats: Vec<RunStats> = targeted_plans
        .par_iter()
        .enumerate()
        .map(|(index, scenario)| {
            let seed = options
                .seed
                .wrapping_add(0xCA51_4000u64)
                .wrapping_add((index as u64).wrapping_mul(0xD1B5_4A32_D192_ED03));
            play_run(
                BotProfile::Smart,
                10_000 + index,
                seed,
                options.max_matches.min(20),
                Some(scenario.perks.clone()),
                Some(scenario.tactics),
                Some(scenario.archetype),
                scenario.target,
            )
            .expect("targeted casino soak run should not fail")
        })
        .collect();
    for stats in &targeted_stats {
        combined.add(stats);
    }

    // Perk audit comes from all simulated runs so the 32-perk proc gate is
    // based on genuine engine procs, not targeted injections alone.
    let total_matches = combined.matches_total.max(1);
    let overall_win_rate = if combined.overall_match_apps == 0 {
        0.0
    } else {
        combined.overall_match_wins as f64 / combined.overall_match_apps as f64
    };
    let mut perk_audit = Vec::new();
    let mut zero_proc_perks = Vec::new();
    for perk in PerkId::ALL {
        let procs = combined.proc_totals.get(&perk).copied().unwrap_or(0);
        if procs == 0 {
            zero_proc_perks.push(perk);
        }
        let apps = combined.perk_apps.get(&perk).copied().unwrap_or(0);
        let wins = combined.perk_wins.get(&perk).copied().unwrap_or(0);
        let win_rate = if apps == 0 {
            overall_win_rate
        } else {
            wins as f64 / apps as f64
        };
        let lift = (win_rate - overall_win_rate) * 100.0;
        perk_audit.push(PerkAuditRow {
            perk,
            name: perk_def(perk).name,
            procs_per_match: procs as f64 / total_matches as f64,
            win_lift_pp: lift,
            appearances: apps,
        });
    }
    let mut sorted_by_lift = perk_audit.clone();
    sorted_by_lift.sort_by(|first, second| {
        second
            .win_lift_pp
            .partial_cmp(&first.win_lift_pp)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| first.perk.cmp(&second.perk))
    });
    let top_perks: Vec<PerkAuditRow> = sorted_by_lift.iter().take(5).cloned().collect();
    let mut bottom_sorted = sorted_by_lift.clone();
    bottom_sorted.reverse();
    let bottom_perks: Vec<PerkAuditRow> = bottom_sorted.iter().take(5).cloned().collect();

    let mut challenge_counts = BTreeMap::new();
    let denom = combined.challenge_runs_total.max(1);
    for challenge in ChallengeId::ALL {
        let count = combined
            .challenge_runs
            .get(&challenge)
            .copied()
            .unwrap_or(0);
        let pct = count as f64 / denom as f64 * 100.0;
        challenge_counts.insert(challenge, (count, pct));
    }

    let smart_avg_goals_early = ratio(smart.goals_early, smart.matches_early);
    let smart_avg_goals_late = ratio(smart.goals_late, smart.matches_late);
    let smart_avg_fever_per_match = ratio_u64(smart.fever_triggers, smart.matches_total);
    let smart_avg_peak_combo = ratio_u64(smart.peak_combo_sum, smart.matches_total);
    let smart_avg_evolutions_per_win = ratio(smart.evolutions_on_clear, smart.cleared);
    let smart_avg_chips_earned_per_match = ratio_u64(smart.chips_earned, smart.matches_total);
    let smart_avg_chips_spent_per_match = ratio_u64(smart.chips_spent, smart.matches_total);
    let smart_avg_hearts_on_clear =
        ratio_u64_u32(smart.hearts_on_clear_sum, smart.hearts_on_clear_count);
    let smart_avg_endless = ratio_u64_u32(smart.endless_sum, smart.endless_count);
    let smart_evolution_rate_on_wins = if smart.cleared == 0 {
        0.0
    } else {
        smart.cleared_with_evolution as f64 / smart.cleared as f64
    };

    let smart_max_endless = smart.endless_max;
    CasinoSoakReport {
        runs,
        seed: options.seed,
        naive,
        smart,
        combined,
        perk_audit,
        top_perks,
        bottom_perks,
        challenge_counts,
        zero_proc_perks,
        smart_avg_goals_early,
        smart_avg_goals_late,
        smart_avg_fever_per_match,
        smart_avg_peak_combo,
        smart_avg_evolutions_per_win,
        smart_avg_chips_earned_per_match,
        smart_avg_chips_spent_per_match,
        smart_avg_hearts_on_clear,
        smart_avg_endless,
        smart_max_endless,
        smart_evolution_rate_on_wins,
    }
}

fn ratio(numerator: u32, denominator: u32) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

fn ratio_u64(numerator: u64, denominator: u32) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

fn ratio_u64_u32(numerator: u64, denominator: u32) -> f64 {
    if denominator == 0 {
        0.0
    } else {
        numerator as f64 / denominator as f64
    }
}

struct TargetedScenario {
    archetype: StarterArchetype,
    perks: BTreeMap<PerkId, u8>,
    tactics: Tactics,
    target: Option<EvolutionRecipe>,
}

fn perk_map(entries: &[(PerkId, u8)]) -> BTreeMap<PerkId, u8> {
    entries.iter().copied().collect()
}

fn scenario_recipe(evolved: PerkId) -> Option<EvolutionRecipe> {
    EVOLUTION_RECIPES
        .iter()
        .copied()
        .find(|recipe| recipe.evolved == evolved)
}

fn targeted_plans() -> Vec<TargetedScenario> {
    let mut plans = Vec::new();
    // Card-heavy: 4+ yellow cards in a win (Dirty Dozen).
    let card_perks = perk_map(&[
        (PerkId::ChaosReferee, 5),
        (PerkId::AnkleBreaker, 5),
        (PerkId::CardShark, 5),
        (PerkId::ComboShield, 3),
        (PerkId::TikiTakaEngine, 3),
        (PerkId::GlassCannon, 3),
    ]);
    let card_tactics = Tactics::with_marking(
        Formation::FourFourTwo,
        Mentality::Overload,
        PassingStyle::Direct,
        Pressing::High,
        Marking::ManMarking,
    );
    for _ in 0..16 {
        plans.push(TargetedScenario {
            archetype: StarterArchetype::ChaosCult,
            perks: card_perks.clone(),
            tactics: card_tactics,
            target: scenario_recipe(PerkId::TheEnforcer),
        });
    }
    // High-risk offence: Goalfest, Hat-Trick, Comeback Kid, High Roller.
    let offence_perks = perk_map(&[
        (PerkId::GlassCannon, 5),
        (PerkId::UnderdogGrit, 5),
        (PerkId::LastMinuteDrama, 5),
        (PerkId::HighRoller, 5),
        (PerkId::LoadedDice, 1),
        (PerkId::TikiTakaEngine, 5),
        (PerkId::VampireFang, 5),
    ]);
    let offence_tactics = Tactics::with_marking(
        Formation::FourThreeThree,
        Mentality::Overload,
        PassingStyle::Direct,
        Pressing::High,
        Marking::ManMarking,
    );
    for _ in 0..16 {
        plans.push(TargetedScenario {
            archetype: StarterArchetype::HighRollers,
            perks: offence_perks.clone(),
            tactics: offence_tactics,
            target: scenario_recipe(PerkId::GoldenTouch),
        });
    }
    // Defensive: Brick Wall clean sheets + Octopus/Siege evolutions.
    let defence_perks = perk_map(&[
        (PerkId::BrickWallGk, 5),
        (PerkId::ClutchComposure, 1),
        (PerkId::CleanSheetVault, 5),
        (PerkId::ToweringPresence, 5),
        (PerkId::PinpointDelivery, 5),
    ]);
    let defence_tactics = Tactics::with_marking(
        Formation::FourFourTwo,
        Mentality::Attacking,
        PassingStyle::Mixed,
        Pressing::Normal,
        Marking::Zonal,
    );
    for _ in 0..8 {
        plans.push(TargetedScenario {
            archetype: StarterArchetype::SetPieceBruisers,
            perks: defence_perks.clone(),
            tactics: defence_tactics,
            target: scenario_recipe(PerkId::TheOctopus),
        });
    }
    // Rich tiki-taka: High Roller 3000 Chips, Combo God, Tiki-Taka Jackpot.
    let tiki_perks = perk_map(&[
        (PerkId::TikiTakaEngine, 5),
        (PerkId::ComboShield, 1),
        (PerkId::HighRoller, 5),
        (PerkId::VampireFang, 5),
        (PerkId::YouthSurge, 5),
    ]);
    let tiki_tactics = Tactics::with_marking(
        Formation::FourThreeThree,
        Mentality::Attacking,
        PassingStyle::Short,
        Pressing::Normal,
        Marking::Mixed,
    );
    for _ in 0..8 {
        plans.push(TargetedScenario {
            archetype: StarterArchetype::WonderkidFactory,
            perks: tiki_perks.clone(),
            tactics: tiki_tactics,
            target: scenario_recipe(PerkId::TikiTakaJackpot),
        });
    }
    plans
}

fn veteran_meta() -> CasinoMeta {
    let mut meta = CasinoMeta::default();
    for challenge in ChallengeId::ALL {
        meta.completed_challenges.insert(challenge);
    }
    meta.normalize();
    for archetype in StarterArchetype::ALL {
        meta.unlocked_archetypes.insert(archetype);
    }
    meta
}

#[allow(clippy::too_many_arguments)]
fn play_run(
    profile: BotProfile,
    run_index: usize,
    seed: u64,
    max_matches: u32,
    forced_perks: Option<BTreeMap<PerkId, u8>>,
    forced_tactics: Option<Tactics>,
    forced_archetype: Option<StarterArchetype>,
    target: Option<EvolutionRecipe>,
) -> Result<RunStats, String> {
    let mut meta = veteran_meta();
    let archetype = forced_archetype.unwrap_or_else(|| match profile {
        BotProfile::Smart => match run_index % 5 {
            0 => StarterArchetype::PaceMerchants,
            1 => StarterArchetype::SetPieceBruisers,
            2 => StarterArchetype::HighRollers,
            3 => StarterArchetype::ChaosCult,
            _ => StarterArchetype::WonderkidFactory,
        },
        BotProfile::Naive => match run_index % 3 {
            0 => StarterArchetype::PaceMerchants,
            1 => StarterArchetype::SetPieceBruisers,
            _ => StarterArchetype::HighRollers,
        },
    });
    let mut run = start_run(&mut meta, archetype, seed)?;
    if let Some(injected) = forced_perks {
        for (perk, level) in injected {
            run.perks.insert(perk, level);
        }
    }
    if let Some(tactics) = forced_tactics {
        run.update_lineup_tactics(Some(tactics), None)?;
    }

    let target_recipe = target.unwrap_or(EVOLUTION_RECIPES[run_index % EVOLUTION_RECIPES.len()]);
    let mut stats = RunStats {
        profile: Some(profile),
        ..RunStats::default()
    };
    let mut hat_trick = false;
    let mut dirty_dozen = false;
    let mut goalfest = false;
    let mut comeback_kid = false;

    while run.phase != RunPhase::RunOver && run.matches_played < max_matches {
        if run.phase == RunPhase::PreMatch {
            if profile == BotProfile::Smart && forced_tactics.is_none() {
                let boss_kind = run.current_opponent().boss_kind;
                let tactics = smart_tactics(&run, run.match_number, boss_kind);
                run.update_lineup_tactics(Some(tactics), None)?;
            }
            let owned_perks_at_kickoff: Vec<PerkId> = run.perks.keys().copied().collect();
            let match_number = run.match_number;
            let (report, live, states) = simulate_bot_match(&mut run, profile)?;
            let outcome = run.finish_match(&mut meta, &report, live.as_ref(), Some(&states));
            let summary = outcome.match_summary.clone();
            stats.matches_played += 1;
            if summary.won {
                stats.wins += 1;
            }
            stats.overall_match_apps += 1;
            if summary.won {
                stats.overall_match_wins += 1;
            }
            for perk in &owned_perks_at_kickoff {
                *stats.perk_apps.entry(*perk).or_insert(0) += 1;
                if summary.won {
                    *stats.perk_wins.entry(*perk).or_insert(0) += 1;
                }
            }
            let total_goals = u32::from(summary.user_goals) + u32::from(summary.opponent_goals);
            stats.goals_total += total_goals;
            if (1..=5).contains(&match_number) {
                stats.matches_early += 1;
                stats.goals_early += total_goals;
            }
            if (11..=15).contains(&match_number) {
                stats.matches_late += 1;
                stats.goals_late += total_goals;
            }
            stats.peak_combo = stats.peak_combo.max(summary.peak_combo);
            stats.peak_combo_sum += u64::from(summary.peak_combo);
            stats.fever_triggers += summary.fever_triggers;
            if summary.match_number == 5 && summary.is_boss {
                stats.boss5_played = true;
                stats.boss5_won |= summary.won;
            }
            if summary.match_number == 10 && summary.is_boss {
                stats.boss10_played = true;
                stats.boss10_won |= summary.won;
            }
            if summary.match_number == 15 && summary.is_boss {
                stats.boss15_played = true;
                stats.boss15_won |= summary.won;
                if summary.won {
                    stats.hearts_after_15 = Some(run.hearts);
                    stats.cleared_15 = true;
                }
            }
            hat_trick |= summary.top_scorer_goals >= 3;
            dirty_dozen |= summary.won && summary.user_yellow_cards >= 4;
            goalfest |= summary.user_goals >= 7;
            comeback_kid |= summary.won && summary.max_user_deficit >= 2;

            if run.phase == RunPhase::RunOver {
                break;
            }
            if run.matches_played >= max_matches {
                break;
            }
            if run.phase == RunPhase::AwaitingEndlessChoice {
                run.enter_endless(&mut meta)?;
            }
            bot_post_match(&mut run, &mut meta, profile, run_index, &target_recipe)?;
            if run.phase == RunPhase::PostMatch {
                run.advance_next_match(&mut meta)?;
            }
        } else {
            break;
        }
    }

    stats.evolutions_forged = run.evolutions_forged;
    stats.endless_reached = run.endless_reached.saturating_sub(15);
    stats.clean_sheets = run.clean_sheets_run;
    stats.max_chips_held = run.max_chips_held;
    stats.chips_earned = u64::from(run.chips_earned);
    stats.chips_spent = u64::from(run.chips_spent);
    stats.peak_combo = stats.peak_combo.max(run.peak_combo_run);
    stats.proc_totals = run.proc_totals.clone();

    let mut achieved = BTreeSet::new();
    if run.wins >= 1 {
        achieved.insert(ChallengeId::FirstBlood);
    }
    if hat_trick {
        achieved.insert(ChallengeId::HatTrickHero);
    }
    if stats.peak_combo >= 16 {
        achieved.insert(ChallengeId::ComboGod);
    }
    if dirty_dozen {
        achieved.insert(ChallengeId::DirtyDozen);
    }
    if goalfest {
        achieved.insert(ChallengeId::Goalfest);
    }
    if comeback_kid {
        achieved.insert(ChallengeId::ComebackKid);
    }
    if run.clean_sheets_run >= 3 {
        achieved.insert(ChallengeId::BrickWall);
    }
    if run.evolutions_forged >= 1 {
        achieved.insert(ChallengeId::Evolutionist);
    }
    if stats.boss5_won {
        achieved.insert(ChallengeId::BossSlayer);
    }
    if stats.boss10_won {
        achieved.insert(ChallengeId::GiantKiller);
    }
    if run.max_chips_held >= 3_000 {
        achieved.insert(ChallengeId::HighRoller);
    }
    if stats.boss15_won {
        achieved.insert(ChallengeId::CasinoChampion);
    }
    stats.achieved = achieved;
    Ok(stats)
}

fn simulate_bot_match(
    run: &mut CasinoRun,
    profile: BotProfile,
) -> Result<
    (
        crate::match_engine::MatchReport,
        Option<super::engine::CasinoLiveState>,
        Vec<crate::match_engine::MatchPlayerState>,
    ),
    String,
> {
    let setup = run.match_setup()?;
    let mut session = MatchSession::new(setup.config).map_err(|error| error.to_string())?;
    let mut subs_made = 0u8;
    let mut switched = false;
    while !session.is_finished() {
        let next = (session.minute() + 5).min(session.max_minute());
        session
            .advance_to(next)
            .map_err(|error| error.to_string())?;
        if profile == BotProfile::Smart {
            let minute = session.minute();
            if minute >= 55 && subs_made < 1 && session.substitutions_left(TeamSide::Home) > 0 {
                if try_smart_sub(&mut session) {
                    subs_made += 1;
                }
            }
            if minute >= 65 && subs_made < 2 && session.substitutions_left(TeamSide::Home) > 0 {
                if try_smart_sub(&mut session) {
                    subs_made += 1;
                }
            }
            if minute >= 75 && subs_made < 3 && session.substitutions_left(TeamSide::Home) > 0 {
                if try_smart_sub(&mut session) {
                    subs_made += 1;
                }
            }
            if minute >= 60 && !switched {
                let (user, opp) = session.score();
                if opp > user {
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

fn try_smart_sub(session: &mut MatchSession) -> bool {
    let states = session.player_states(TeamSide::Home);
    let mut tired: Vec<_> = states
        .iter()
        .filter(|state| state.on_pitch && !state.sent_off && !state.injured && state.stamina < 62.0)
        .collect();
    tired.sort_by(|first, second| {
        first
            .stamina
            .partial_cmp(&second.stamina)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let bench: Vec<_> = states
        .iter()
        .filter(|state| state.on_bench && !state.sent_off && !state.injured)
        .collect();
    let Some(off) = tired.first() else {
        return false;
    };
    let Some(on) = bench
        .iter()
        .max_by(|first, second| {
            first
                .stamina
                .partial_cmp(&second.stamina)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .copied()
    else {
        return false;
    };
    session
        .substitute(TeamSide::Home, off.player_id, on.player_id)
        .is_ok()
}

fn smart_tactics(
    run: &CasinoRun,
    match_number: u32,
    boss_kind: Option<super::opponent::BossKind>,
) -> Tactics {
    use super::opponent::BossKind;
    let has = |id: PerkId| run.perks.contains_key(&id);
    let formation = if has(PerkId::TikiTakaEngine) || has(PerkId::TikiTakaJackpot) {
        Formation::FourThreeThree
    } else if has(PerkId::ToweringPresence)
        || has(PerkId::PinpointDelivery)
        || has(PerkId::SiegeEngine)
    {
        Formation::FourFourTwo
    } else if has(PerkId::BrickWallGk) || has(PerkId::TheOctopus) {
        Formation::FourTwoThreeOne
    } else {
        Formation::FourThreeThree
    };
    // Smart boss game-plan: exploit the telegraphed gimmick.
    if let Some(kind) = boss_kind {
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
                    PassingStyle::Direct,
                    Pressing::High,
                    Marking::ManMarking,
                ),
            },
        };
    }
    let _ = match_number;
    let mentality = if has(PerkId::GlassCannon)
        || has(PerkId::GoldenTouch)
        || has(PerkId::LastMinuteDrama)
        || match_number >= 11
    {
        Mentality::Overload
    } else {
        Mentality::Attacking
    };
    let passing = if has(PerkId::TikiTakaEngine) || has(PerkId::TikiTakaJackpot) {
        PassingStyle::Short
    } else if has(PerkId::SiegeEngine)
        || has(PerkId::ToweringPresence)
        || has(PerkId::PinpointDelivery)
        || has(PerkId::RocketBoots)
        || has(PerkId::LightspeedBlitz)
    {
        PassingStyle::Direct
    } else {
        PassingStyle::Mixed
    };
    let pressing = if has(PerkId::OverclockedLungs)
        || has(PerkId::LightspeedBlitz)
        || has(PerkId::GlassCannon)
    {
        Pressing::High
    } else {
        Pressing::Normal
    };
    Tactics::with_marking(formation, mentality, passing, pressing, Marking::Mixed)
}

fn bot_post_match(
    run: &mut CasinoRun,
    meta: &mut CasinoMeta,
    profile: BotProfile,
    run_index: usize,
    target: &EvolutionRecipe,
) -> Result<(), String> {
    if run.phase != RunPhase::PostMatch {
        return Ok(());
    }
    let mut rng = SplitMix64::new(
        run.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (u64::from(run.match_number) + (run_index as u64) * 17)
                .wrapping_mul(0xBF58_476D_1CE4_E5B9),
    );
    match profile {
        BotProfile::Smart => {
            let mut rerolls = 0;
            while !run.draft_picked && rerolls < 2 && !smart_has_priority_offer(run, target) {
                let (free, cost) = run.shop_reroll_quote();
                if free || run.chips >= cost.saturating_add(150) {
                    run.reroll_draft(meta)?;
                    rerolls += 1;
                } else {
                    break;
                }
            }
            if !run.draft_picked {
                if let Some(offer) = best_offer_smart(run, target) {
                    run.pick_draft_perk(meta, offer)?;
                }
            }
            // Heart buy-back when on the ropes.
            if run.hearts == 1 && run.chips >= TonicKind::Heart.cost() && run.hearts < 3 {
                let _ = run.buy_tonic(meta, TonicKind::Heart);
            }
            // Stamina tonic when the XI is exhausted.
            let starter_avg = starter_stamina_average(run);
            if starter_avg < 58.0 && run.chips >= TonicKind::Stamina.cost().saturating_add(50) {
                let _ = run.buy_tonic(meta, TonicKind::Stamina);
            }
            // Mystery Packs: upgrade weak squad slots early and often.
            let mut packs_bought = 0;
            while packs_bought < 3 {
                let tier = if run.chips >= PackTier::Mythic.cost().saturating_add(180)
                    && run.match_number >= 5
                {
                    Some(PackTier::Mythic)
                } else if run.chips >= PackTier::Gold.cost().saturating_add(130) {
                    Some(PackTier::Gold)
                } else if run.chips >= PackTier::Bronze.cost().saturating_add(100) {
                    Some(PackTier::Bronze)
                } else {
                    None
                };
                let Some(tier) = tier else {
                    break;
                };
                if run.buy_pack(meta, tier).is_err() {
                    break;
                }
                let (index, _) = best_pack_pick(run);
                run.pick_pack_player(index)?;
                packs_bought += 1;
            }
            // Mutation Wheel: spend surplus Chips turning role players into monsters.
            let mut spins = 0;
            while spins < 2 && run.chips >= 360 {
                if let Some(weakest) = weakest_starter_id(run) {
                    if run.spin_mutation(meta, weakest).is_err() {
                        break;
                    }
                    spins += 1;
                } else {
                    break;
                }
            }
            let _ = rng.chance(1);
        }
        BotProfile::Naive => {
            if !run.draft_picked && !run.draft_offers.is_empty() {
                let pick = run.draft_offers[rng.range_usize(0, run.draft_offers.len() - 1)];
                let _ = run.pick_draft_perk(meta, pick);
            }
            // Random spending: packs, wheel, and tonics without strategy.
            let spend_roll = rng.range_u32(0, 99);
            if spend_roll < 45 {
                let tier = match rng.range_u32(0, 99) {
                    0..=54 => PackTier::Bronze,
                    55..=84 => PackTier::Gold,
                    _ => PackTier::Mythic,
                };
                if run.chips >= tier.cost() {
                    if run.buy_pack(meta, tier).is_ok() {
                        if let Some(pack) = &run.pending_pack {
                            let index = rng.range_usize(0, pack.players.len().saturating_sub(1));
                            let _ = run.pick_pack_player(index);
                        }
                    }
                }
            } else if spend_roll < 62 && run.chips >= 120 {
                if let Some(player) = run
                    .squad
                    .get(rng.range_usize(0, run.squad.len().saturating_sub(1)))
                {
                    let id = player.id;
                    let _ = run.spin_mutation(meta, id);
                }
            } else if spend_roll < 75 && run.chips >= TonicKind::Stamina.cost() {
                let _ = run.buy_tonic(meta, TonicKind::Stamina);
            } else if spend_roll < 82 && run.chips >= TonicKind::Heart.cost() && run.hearts < 3 {
                let _ = run.buy_tonic(meta, TonicKind::Heart);
            }
        }
    }
    Ok(())
}

fn smart_has_priority_offer(run: &CasinoRun, target: &EvolutionRecipe) -> bool {
    run.draft_offers
        .iter()
        .any(|id| smart_offer_score(run, *id, target) >= 400.0)
}

fn best_offer_smart(run: &CasinoRun, target: &EvolutionRecipe) -> Option<PerkId> {
    run.draft_offers.iter().copied().max_by(|first, second| {
        smart_offer_score(run, *first, target)
            .partial_cmp(&smart_offer_score(run, *second, target))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| second.cmp(first))
    })
}

fn smart_offer_score(run: &CasinoRun, id: PerkId, target: &EvolutionRecipe) -> f32 {
    if id.is_evolved() {
        return 1000.0;
    }
    let level = run.perks.get(&id).copied().unwrap_or(0);
    if id == target.core && level < 5 {
        return 600.0 + (5 - level) as f32 * 10.0;
    }
    if id == target.catalyst && level == 0 {
        let core_level = run.perks.get(&target.core).copied().unwrap_or(0);
        return if core_level >= 3 { 550.0 } else { 180.0 };
    }
    if level > 0 {
        80.0 + level as f32 * 8.0
    } else {
        // Prefer any missing evolution partner if the other half is owned.
        let partner_owned = super::perks::evolution_partner(id)
            .is_some_and(|partner| run.perks.contains_key(&partner));
        if partner_owned {
            120.0
        } else {
            20.0
        }
    }
}

fn best_pack_pick(run: &CasinoRun) -> (usize, bool) {
    let Some(pack) = &run.pending_pack else {
        return (0, false);
    };
    let mut best_index = 0usize;
    let mut best_gain = f32::MIN;
    for (index, player) in pack.players.iter().enumerate() {
        let weakest_group = run
            .squad
            .iter()
            .filter(|existing| existing.position.group() == player.position.group())
            .map(|existing| f32::from(existing.overall()))
            .fold(f32::INFINITY, f32::min);
        let weakest_overall = run
            .squad
            .iter()
            .map(|existing| f32::from(existing.overall()))
            .fold(f32::INFINITY, f32::min);
        let baseline = if weakest_group.is_finite() {
            weakest_group
        } else {
            weakest_overall
        };
        let gain = f32::from(player.overall()) - baseline;
        if gain > best_gain {
            best_gain = gain;
            best_index = index;
        }
    }
    (best_index, best_gain > 0.0)
}

fn starter_stamina_average(run: &CasinoRun) -> f32 {
    let mut total = 0.0;
    let mut count = 0.0;
    for id in &run.starters {
        if let Some(player) = run.player(*id) {
            total += player.stamina;
            count += 1.0;
        }
    }
    if count == 0.0 {
        0.0
    } else {
        total / count
    }
}

fn weakest_starter_id(run: &CasinoRun) -> Option<u32> {
    run.starters
        .iter()
        .filter_map(|id| run.player(*id).map(|player| (player.id, player.overall())))
        .min_by_key(|(_, overall)| *overall)
        .map(|(id, _)| id)
}
