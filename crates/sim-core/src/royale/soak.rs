//! Headless Draft Royale balance soak harness.
//!
//! Runs mixed 8-manager lobbies with deterministic `Naive`, `Tempo` and
//! `Greedy` bot profiles, then prints lobby pacing, bot/tribe/hero balance,
//! shop/economy audit tables and PASS/FAIL sanity gates. Career Mode and the
//! default `cli-soak` season soak are unaffected.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Instant;

use crate::rng::SplitMix64;

use super::cards::{card_def, CardDef, CardInstance};
use super::config::{HeroId, Tribe, BUY_COST, MAX_LOBBY_ROUNDS};
use super::hero::{hero_def, HeroPowerKind};
use super::lobby::{
    card_quality, slot_fit, BuyPlacement, Lobby, LobbyStatus, Manager, RoundResult,
};

/// One of the three deterministic bot draft personalities used by the soak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BotProfile {
    Naive,
    Tempo,
    Greedy,
}

impl BotProfile {
    pub const ALL: [Self; 3] = [Self::Naive, Self::Tempo, Self::Greedy];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Naive => "Naive",
            Self::Tempo => "Tempo/Stay-Low",
            Self::Greedy => "Greedy/Rush-High",
        }
    }

    const fn index(self) -> usize {
        match self {
            Self::Naive => 0,
            Self::Tempo => 1,
            Self::Greedy => 2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct BotRow {
    pub profile: BotProfile,
    pub agents: u64,
    pub win_rate: f64,
    pub top4_rate: f64,
    pub avg_place: f64,
    pub avg_tier: f64,
    pub avg_triples: f64,
}

#[derive(Debug, Clone)]
pub struct TribeRow {
    pub tribe: Tribe,
    pub appearances: u64,
    pub cohort: u64,
    pub avg_place: Option<f64>,
    pub top4_rate: f64,
    pub wins: u64,
    pub win_share: f64,
}

#[derive(Debug, Clone)]
pub struct HeroRow {
    pub hero: HeroId,
    pub managers: u64,
    pub win_rate: f64,
    pub avg_place: f64,
}

#[derive(Debug, Clone)]
pub struct GateResult {
    pub name: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct RoyaleSoakReport {
    pub runs: usize,
    pub seed: u64,
    pub elapsed_ms: f64,
    pub avg_rounds: f64,
    pub min_rounds: u32,
    pub p50_rounds: f64,
    pub p90_rounds: f64,
    pub max_rounds: u32,
    pub damage_buckets: [f64; 3],
    pub bots: Vec<BotRow>,
    pub tribes: Vec<TribeRow>,
    pub heroes: Vec<HeroRow>,
    pub avg_winner_triples: f64,
    pub avg_coins_spent: f64,
    pub avg_coins_unspent: f64,
    pub manager_rounds: u64,
    pub winner_tier_avg: [f64; 6],
    pub gates: Vec<GateResult>,
}

impl RoyaleSoakReport {
    pub fn all_passed(&self) -> bool {
        self.gates.iter().all(|gate| gate.passed)
    }

    pub fn failed_gates(&self) -> usize {
        self.gates.iter().filter(|gate| !gate.passed).count()
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "Draft Royale balance soak — {} lobbies · seed {} · {:.0} ms",
            self.runs, self.seed, self.elapsed_ms
        );
        out.push('\n');
        let _ = writeln!(out, "LOBBY PACING");
        let _ = writeln!(
            out,
            "  avg rounds    {:.2}  (min {}, p50 {:.1}, p90 {:.1}, max {})",
            self.avg_rounds, self.min_rounds, self.p50_rounds, self.p90_rounds, self.max_rounds
        );
        let _ = writeln!(
            out,
            "  avg final damage dealt/round (per lobby)   R1-5 {:.1}   R6-10 {:.1}   R11+ {:.1}",
            self.damage_buckets[0], self.damage_buckets[1], self.damage_buckets[2]
        );
        out.push('\n');
        let _ = writeln!(
            out,
            "BOT PERFORMANCE (2 Naive / 3 Tempo / 3 Greedy per lobby)"
        );
        let _ = writeln!(
            out,
            "  {:<18} {:>7} {:>8} {:>8} {:>10} {:>9} {:>12}",
            "Profile", "Agents", "1st %", "Top4 %", "Avg place", "Avg tier", "Avg triples"
        );
        for row in &self.bots {
            let _ = writeln!(
                out,
                "  {:<18} {:>7} {:>7.1}% {:>7.1}% {:>10.2} {:>9.2} {:>12.2}",
                row.profile.label(),
                row.agents,
                row.win_rate * 100.0,
                row.top4_rate * 100.0,
                row.avg_place,
                row.avg_tier,
                row.avg_triples
            );
        }
        out.push('\n');
        let _ = writeln!(
            out,
            "TRIBE BALANCE (4+ tribe Starting-XI squads in active lobbies)"
        );
        let _ = writeln!(
            out,
            "  {:<18} {:>9} {:>10} {:>10} {:>8} {:>6} {:>10}",
            "Tribe", "Active", "4+ squads", "Avg place", "Top4 %", "1sts", "1st share"
        );
        let _ = writeln!(
            out,
            "  (1st share = winning squad's dominant-tribe 1sts / active lobbies; 4+ columns are separate)"
        );
        for row in &self.tribes {
            let _ = writeln!(
                out,
                "  {:<18} {:>9} {:>10} {:>10} {:>7.1}% {:>6} {:>9.1}%",
                row.tribe.name(),
                row.appearances,
                row.cohort,
                row.avg_place
                    .map(|value| format!("{value:.2}"))
                    .unwrap_or_else(|| "—".to_string()),
                row.top4_rate * 100.0,
                row.wins,
                row.win_share * 100.0
            );
        }
        out.push('\n');
        let _ = writeln!(out, "HERO POWER BALANCE");
        let _ = writeln!(
            out,
            "  {:<18} {:>9} {:>8} {:>10}",
            "Hero Power", "Managers", "1st %", "Avg place"
        );
        for row in &self.heroes {
            let _ = writeln!(
                out,
                "  {:<18} {:>9} {:>7.1}% {:>10.2}",
                hero_def(row.hero).name,
                row.managers,
                row.win_rate * 100.0,
                row.avg_place
            );
        }
        out.push('\n');
        let _ = writeln!(out, "SHOP & ECONOMY AUDIT");
        let _ = writeln!(
            out,
            "  Avg triples forged — winning runs     {:.2} In-Form cards/run",
            self.avg_winner_triples
        );
        let _ = writeln!(
            out,
            "  Coins per manager-round               spent {:.2} / unspent {:.2}",
            self.avg_coins_spent, self.avg_coins_unspent
        );
        let _ = writeln!(
            out,
            "  Winning XI tier mix (avg players)     T1 {:.2}  T2 {:.2}  T3 {:.2}  T4 {:.2}  T5 {:.2}  T6 {:.2}",
            self.winner_tier_avg[0],
            self.winner_tier_avg[1],
            self.winner_tier_avg[2],
            self.winner_tier_avg[3],
            self.winner_tier_avg[4],
            self.winner_tier_avg[5]
        );
        let _ = writeln!(
            out,
            "  Sample size                           {} manager-rounds across {} lobbies",
            self.manager_rounds, self.runs
        );
        out.push('\n');
        let _ = writeln!(out, "SANITY GATES");
        for gate in &self.gates {
            let _ = writeln!(
                out,
                "  [{}] {:<44} {}",
                if gate.passed { "PASS" } else { "FAIL" },
                gate.name,
                gate.detail
            );
        }
        out
    }
}

/// Run `runs` mixed 8-manager lobbies and return the aggregated audit report.
pub fn run_royale_soak(runs: usize, seed: u64) -> Result<RoyaleSoakReport, String> {
    if runs == 0 {
        return Err("--runs must be at least 1".to_string());
    }
    let started = Instant::now();
    let mut lobby_rng = SplitMix64::new(seed ^ 0x524F_5941_4C45_534F);
    let mut acc = Accumulator::new();
    for lobby_index in 0..runs {
        let lobby_seed = lobby_rng.next_u64();
        run_lobby(lobby_seed, lobby_index as u64, &mut acc)?;
    }
    let elapsed_ms = started.elapsed().as_secs_f64() * 1_000.0;
    Ok(acc.into_report(runs, seed, elapsed_ms))
}

// ---------------------------------------------------------------------------
// Aggregation
// ---------------------------------------------------------------------------

struct BotAccum {
    managers: u64,
    wins: u64,
    top4: u64,
    placement_sum: u64,
    tier_sum: u64,
    triples_sum: u64,
}

struct TribeAccum {
    appearances: u64,
    cohort: u64,
    placement_sum: u64,
    top4: u64,
    wins: u64,
}

struct HeroAccum {
    managers: u64,
    wins: u64,
    placement_sum: u64,
}

#[derive(Clone, Copy, Default)]
struct DamageAccum {
    sum: u64,
    rounds: u64,
}

struct Accumulator {
    rounds: Vec<u32>,
    damage: [DamageAccum; 3],
    bots: [BotAccum; 3],
    tribes: [TribeAccum; 8],
    heroes: [HeroAccum; 8],
    manager_rounds: u64,
    coins_spent: u64,
    coins_unspent: u64,
    winner_triples: u64,
    winner_tier_counts: [u64; 6],
}

impl Accumulator {
    fn new() -> Self {
        Self {
            rounds: Vec::new(),
            damage: [DamageAccum::default(); 3],
            bots: std::array::from_fn(|_| BotAccum {
                managers: 0,
                wins: 0,
                top4: 0,
                placement_sum: 0,
                tier_sum: 0,
                triples_sum: 0,
            }),
            tribes: std::array::from_fn(|_| TribeAccum {
                appearances: 0,
                cohort: 0,
                placement_sum: 0,
                top4: 0,
                wins: 0,
            }),
            heroes: std::array::from_fn(|_| HeroAccum {
                managers: 0,
                wins: 0,
                placement_sum: 0,
            }),
            manager_rounds: 0,
            coins_spent: 0,
            coins_unspent: 0,
            winner_triples: 0,
            winner_tier_counts: [0; 6],
        }
    }

    fn into_report(self, runs: usize, seed: u64, elapsed_ms: f64) -> RoyaleSoakReport {
        let mut sorted_rounds = self.rounds.clone();
        sorted_rounds.sort_unstable();
        let avg_rounds = if sorted_rounds.is_empty() {
            0.0
        } else {
            sorted_rounds
                .iter()
                .map(|value| f64::from(*value))
                .sum::<f64>()
                / sorted_rounds.len() as f64
        };
        let min_rounds = sorted_rounds.first().copied().unwrap_or(0);
        let max_rounds = sorted_rounds.last().copied().unwrap_or(0);
        let p50_rounds = percentile(&sorted_rounds, 0.50);
        let p90_rounds = percentile(&sorted_rounds, 0.90);
        let damage_buckets = std::array::from_fn(|index| {
            if self.damage[index].rounds == 0 {
                0.0
            } else {
                self.damage[index].sum as f64 / self.damage[index].rounds as f64
            }
        });

        let bots: Vec<BotRow> = BotProfile::ALL
            .iter()
            .map(|profile| {
                let row = &self.bots[profile.index()];
                let agents = row.managers.max(1) as f64;
                BotRow {
                    profile: *profile,
                    agents: row.managers,
                    win_rate: row.wins as f64 / agents,
                    top4_rate: row.top4 as f64 / agents,
                    avg_place: row.placement_sum as f64 / agents,
                    avg_tier: row.tier_sum as f64 / agents,
                    avg_triples: row.triples_sum as f64 / agents,
                }
            })
            .collect();

        let tribes: Vec<TribeRow> = Tribe::ALL
            .iter()
            .map(|tribe| {
                let row = &self.tribes[tribe_index(*tribe)];
                TribeRow {
                    tribe: *tribe,
                    appearances: row.appearances,
                    cohort: row.cohort,
                    avg_place: (row.cohort > 0)
                        .then(|| row.placement_sum as f64 / row.cohort as f64),
                    top4_rate: if row.cohort > 0 {
                        row.top4 as f64 / row.cohort as f64
                    } else {
                        0.0
                    },
                    wins: row.wins,
                    win_share: if row.appearances > 0 {
                        row.wins as f64 / row.appearances as f64
                    } else {
                        0.0
                    },
                }
            })
            .collect();

        let heroes: Vec<HeroRow> = HeroId::ALL
            .iter()
            .map(|hero| {
                let row = &self.heroes[hero_index(*hero)];
                let managers = row.managers.max(1) as f64;
                HeroRow {
                    hero: *hero,
                    managers: row.managers,
                    win_rate: row.wins as f64 / managers,
                    avg_place: row.placement_sum as f64 / managers,
                }
            })
            .collect();

        let avg_winner_triples = if runs == 0 {
            0.0
        } else {
            self.winner_triples as f64 / runs as f64
        };
        let avg_coins_spent = if self.manager_rounds == 0 {
            0.0
        } else {
            self.coins_spent as f64 / self.manager_rounds as f64
        };
        let avg_coins_unspent = if self.manager_rounds == 0 {
            0.0
        } else {
            self.coins_unspent as f64 / self.manager_rounds as f64
        };
        let winner_tier_avg = if runs == 0 {
            [0.0; 6]
        } else {
            std::array::from_fn(|index| self.winner_tier_counts[index] as f64 / runs as f64)
        };

        let bot_by_profile = |profile: BotProfile| -> &BotRow { &bots[profile.index()] };
        let naive = bot_by_profile(BotProfile::Naive);
        let tempo = bot_by_profile(BotProfile::Tempo);
        let greedy = bot_by_profile(BotProfile::Greedy);
        let smart_agents = tempo.agents + greedy.agents;
        let smart_top4_rate = if smart_agents == 0 {
            0.0
        } else {
            ((tempo.top4_rate * tempo.agents as f64) + (greedy.top4_rate * greedy.agents as f64))
                / smart_agents as f64
        };
        let tempo_greedy_gap_pp = (tempo.win_rate - greedy.win_rate).abs() * 100.0;

        let mut gates = Vec::new();
        gates.push(GateResult {
            name: "Avg lobby length 10.0–18.0 rounds".to_string(),
            passed: (10.0..=18.0).contains(&avg_rounds),
            detail: format!("{avg_rounds:.2} rounds"),
        });
        gates.push(GateResult {
            name: "Max lobby length <= 30 rounds".to_string(),
            passed: max_rounds <= 30,
            detail: format!("{max_rounds} rounds"),
        });
        gates.push(GateResult {
            name: "Combined Smart Top-4 rate >= 60%".to_string(),
            passed: smart_top4_rate >= 0.60,
            detail: format!("{:.1}%", smart_top4_rate * 100.0),
        });
        gates.push(GateResult {
            name: "Naive Top-4 rate < 25%".to_string(),
            passed: naive.top4_rate < 0.25,
            detail: format!("{:.1}%", naive.top4_rate * 100.0),
        });
        gates.push(GateResult {
            name: "Tempo vs Greedy win gap <= 18 pp".to_string(),
            passed: tempo_greedy_gap_pp <= 18.0,
            detail: format!(
                "{tempo_greedy_gap_pp:.1} pp (Tempo {:.1}% vs Greedy {:.1}%)",
                tempo.win_rate * 100.0,
                greedy.win_rate * 100.0
            ),
        });
        let tribe_failures: Vec<String> = tribes
            .iter()
            .filter(|row| row.wins == 0 || !(0.05..=0.26).contains(&row.win_share))
            .map(|row| {
                format!(
                    "{} {}/{} ({:.1}%)",
                    row.tribe.name(),
                    row.wins,
                    row.appearances,
                    row.win_share * 100.0
                )
            })
            .collect();
        let (min_share, max_share) = tribes
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), row| {
                (lo.min(row.win_share), hi.max(row.win_share))
            });
        gates.push(GateResult {
            name: "Every tribe >0 wins & 5–26% win share".to_string(),
            passed: tribe_failures.is_empty(),
            detail: if tribe_failures.is_empty() {
                format!(
                    "all 8 tribes in range ({:.1}%–{:.1}%)",
                    min_share * 100.0,
                    max_share * 100.0
                )
            } else {
                format!("out of range: {}", tribe_failures.join(", "))
            },
        });
        gates.push(GateResult {
            name: "Winning runs avg >= 0.7 In-Form triples".to_string(),
            passed: avg_winner_triples >= 0.7,
            detail: format!("{avg_winner_triples:.2} triples/run"),
        });

        RoyaleSoakReport {
            runs,
            seed,
            elapsed_ms,
            avg_rounds,
            min_rounds,
            p50_rounds,
            p90_rounds,
            max_rounds,
            damage_buckets,
            bots,
            tribes,
            heroes,
            avg_winner_triples,
            avg_coins_spent,
            avg_coins_unspent,
            manager_rounds: self.manager_rounds,
            winner_tier_avg,
            gates,
        }
    }
}

#[derive(Clone, Default)]
struct ManagerSnapshot {
    tribe_counts: BTreeMap<Tribe, usize>,
    tier_counts: [u32; 7],
}

fn snapshot_manager(manager: &Manager) -> ManagerSnapshot {
    let mut tier_counts = [0u32; 7];
    for id in &manager.starters {
        if let Some(card) = manager.cards.get(id) {
            if !card.is_dreg() {
                let tier = card.tier();
                if (1..=6).contains(&tier) {
                    tier_counts[tier as usize] += 1;
                }
            }
        }
    }
    ManagerSnapshot {
        tribe_counts: manager.starter_tribe_counts(),
        tier_counts,
    }
}

fn percentile(sorted: &[u32], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return f64::from(sorted[0]);
    }
    let position = (sorted.len() - 1) as f64 * fraction;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    let weight = position - lower as f64;
    f64::from(sorted[lower]) * (1.0 - weight) + f64::from(sorted[upper]) * weight
}

/// Winning squad attribution: highest-count tribe on the Starting XI, with
/// deterministic Tribe::ALL-order tie-break.
fn dominant_tribe_for_counts(counts: &BTreeMap<Tribe, usize>) -> Option<Tribe> {
    let mut best: Option<(Tribe, usize)> = None;
    for tribe in Tribe::ALL {
        let count = counts.get(&tribe).copied().unwrap_or(0);
        if count == 0 {
            continue;
        }
        match best {
            Some((_, best_count)) if best_count >= count => {}
            _ => best = Some((tribe, count)),
        }
    }
    best.map(|(tribe, _)| tribe)
}

fn tribe_index(tribe: Tribe) -> usize {
    Tribe::ALL
        .iter()
        .position(|candidate| *candidate == tribe)
        .unwrap_or(0)
}

fn hero_index(hero: HeroId) -> usize {
    HeroId::ALL
        .iter()
        .position(|candidate| *candidate == hero)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Lobby runner
// ---------------------------------------------------------------------------

fn run_lobby(lobby_seed: u64, lobby_index: u64, acc: &mut Accumulator) -> Result<(), String> {
    let mut lobby = Lobby::new(lobby_seed);
    lobby.auto_ai = false;
    lobby.observe_all = true;
    lobby.select_manager(0)?;

    let mut profile_rng = SplitMix64::new(lobby_seed ^ 0x5052_4F46_494C_4553);
    let mut profiles: Vec<BotProfile> = vec![
        BotProfile::Naive,
        BotProfile::Naive,
        BotProfile::Tempo,
        BotProfile::Tempo,
        BotProfile::Tempo,
        BotProfile::Greedy,
        BotProfile::Greedy,
        BotProfile::Greedy,
    ];
    shuffle(&mut profiles, &mut profile_rng);

    let active_tribes = lobby.active_tribes.clone();
    for idx in 0..lobby.managers.len() {
        let mut pref_rng = SplitMix64::new(
            lobby_seed ^ 0x5452_4942_4550_5245 ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
        );
        lobby.managers[idx].preferred_tribes = pick_preferred_tribes(&active_tribes, &mut pref_rng);
    }

    let manager_count = lobby.managers.len();
    let mut triples_forged = vec![0u32; manager_count];
    let mut latest_snapshots: Vec<Option<ManagerSnapshot>> = vec![None; manager_count];
    let mut final_snapshots: Vec<Option<ManagerSnapshot>> = vec![None; manager_count];

    let mut round_guard = 0u32;
    loop {
        round_guard += 1;
        if round_guard > MAX_LOBBY_ROUNDS + 4 {
            return Err(format!(
                "lobby {lobby_index} exceeded safety cap without finishing"
            ));
        }
        let round = lobby.round;
        let alive_indices: Vec<usize> = lobby
            .managers
            .iter()
            .enumerate()
            .filter(|(_, manager)| manager.alive)
            .map(|(idx, _)| idx)
            .collect();
        for idx in alive_indices {
            let start_coins = lobby.managers[idx].coins;
            let before_inform = count_in_form(&lobby.managers[idx]);
            let mut turn_rng = SplitMix64::new(
                lobby_seed
                    ^ lobby_index.wrapping_mul(0xA24B_AED4_963E_E407)
                    ^ ((round as u64) << 24)
                    ^ (idx as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
            );
            let sale_income = bot_take_turn(&mut lobby, idx, profiles[idx], &mut turn_rng)?;
            let after_inform = count_in_form(&lobby.managers[idx]);
            if after_inform > before_inform {
                triples_forged[idx] += after_inform - before_inform;
            }
            let end_coins = lobby.managers[idx].coins;
            let spent = (start_coins + sale_income).saturating_sub(end_coins);
            acc.coins_spent += u64::from(spent);
            acc.coins_unspent += u64::from(end_coins);
            acc.manager_rounds += 1;
        }

        for (idx, snapshot) in latest_snapshots.iter_mut().enumerate() {
            if lobby.managers[idx].alive {
                *snapshot = Some(snapshot_manager(&lobby.managers[idx]));
            }
        }

        let round_result: RoundResult = lobby.run_matchday_internal()?;
        let total_damage: u64 = round_result
            .matches
            .iter()
            .map(|mat| u64::from((mat.home_damage.max(0) + mat.away_damage.max(0)) as u32))
            .sum();
        let bucket = if round <= 5 {
            0
        } else if round <= 10 {
            1
        } else {
            2
        };
        acc.damage[bucket].sum += total_damage;
        acc.damage[bucket].rounds += 1;

        for idx in 0..manager_count {
            if !lobby.managers[idx].alive && final_snapshots[idx].is_none() {
                final_snapshots[idx] = latest_snapshots[idx].clone();
            }
        }
        if lobby.status == LobbyStatus::Finished {
            break;
        }
    }

    for idx in 0..manager_count {
        if final_snapshots[idx].is_none() {
            final_snapshots[idx] = latest_snapshots[idx].clone();
        }
    }
    acc.rounds.push(lobby.rounds_played);
    for tribe in &lobby.active_tribes {
        acc.tribes[tribe_index(*tribe)].appearances += 1;
    }

    let mut winner_idx = None;
    for idx in 0..manager_count {
        let manager = &lobby.managers[idx];
        let placement = manager.placement.unwrap_or(8);
        let profile = profiles[idx];
        let bot = &mut acc.bots[profile.index()];
        bot.managers += 1;
        if placement == 1 {
            bot.wins += 1;
        }
        if placement <= 4 {
            bot.top4 += 1;
        }
        bot.placement_sum += u64::from(placement);
        bot.tier_sum += u64::from(manager.scout_tier);
        bot.triples_sum += u64::from(triples_forged[idx]);

        let hero = &mut acc.heroes[hero_index(manager.hero)];
        hero.managers += 1;
        if placement == 1 {
            hero.wins += 1;
        }
        hero.placement_sum += u64::from(placement);

        let snapshot = final_snapshots[idx].clone().unwrap_or_default();
        for tribe in &lobby.active_tribes {
            let count = snapshot.tribe_counts.get(tribe).copied().unwrap_or(0);
            if count >= 4 {
                let tribe_stats = &mut acc.tribes[tribe_index(*tribe)];
                tribe_stats.cohort += 1;
                tribe_stats.placement_sum += u64::from(placement);
                if placement <= 4 {
                    tribe_stats.top4 += 1;
                }
            }
        }
        if placement == 1 {
            winner_idx = Some(idx);
            acc.winner_triples += u64::from(triples_forged[idx]);
            for tier in 1..=6 {
                acc.winner_tier_counts[tier - 1] += u64::from(snapshot.tier_counts[tier]);
            }
            if let Some(tribe) = dominant_tribe_for_counts(&snapshot.tribe_counts) {
                acc.tribes[tribe_index(tribe)].wins += 1;
            }
        }
    }
    if winner_idx.is_none() {
        return Err(format!("lobby {lobby_index} finished without a winner"));
    }
    Ok(())
}

fn count_in_form(manager: &Manager) -> u32 {
    manager.cards.values().filter(|card| card.in_form).count() as u32
}

/// Bot draft-meta weighting: soak profiles spread their tribe commitments so
/// strong and weak draft pools are exercised evenly over a large run.
fn tribe_preference_weight(tribe: Tribe) -> usize {
    match tribe {
        Tribe::TikiTaka => 55,
        Tribe::Wonderkids => 65,
        Tribe::Gegenpress => 50,
        Tribe::CounterPunchers => 80,
        Tribe::Shithousers => 120,
        Tribe::SetPieceGiants => 140,
        Tribe::WingPlay => 140,
        Tribe::Catenaccio => 200,
    }
}

fn pick_preferred_tribes(active: &[Tribe], rng: &mut SplitMix64) -> Vec<Tribe> {
    let mut pool = active.to_vec();
    let mut picked = Vec::with_capacity(2);
    while picked.len() < 2 && !pool.is_empty() {
        let total: usize = pool
            .iter()
            .map(|tribe| tribe_preference_weight(*tribe))
            .sum();
        let mut roll = rng.range_usize(0, total.saturating_sub(1));
        let mut chosen = pool.len() - 1;
        for (index, tribe) in pool.iter().enumerate() {
            let weight = tribe_preference_weight(*tribe);
            if roll < weight {
                chosen = index;
                break;
            }
            roll -= weight;
        }
        picked.push(pool.remove(chosen));
    }
    picked
}

fn shuffle<T>(items: &mut [T], rng: &mut SplitMix64) {
    for index in (1..items.len()).rev() {
        let swap = rng.range_usize(0, index);
        items.swap(index, swap);
    }
}

// ---------------------------------------------------------------------------
// Bot drafting personalities
// ---------------------------------------------------------------------------

fn bot_take_turn(
    lobby: &mut Lobby,
    idx: usize,
    profile: BotProfile,
    rng: &mut SplitMix64,
) -> Result<u32, String> {
    if idx >= lobby.managers.len() || !lobby.managers[idx].alive {
        return Ok(0);
    }
    drain_discovers(lobby, idx, profile, rng)?;
    let mut sale_income = 0u32;
    match profile {
        BotProfile::Naive => bot_naive(lobby, idx, rng)?,
        BotProfile::Tempo => {
            bot_tempo_upgrade(lobby, idx);
            bot_buy_loop(lobby, idx, profile, rng)?;
            sale_income += bot_hero_power(lobby, idx, profile, rng)?;
            maybe_freeze(lobby, idx, profile);
        }
        BotProfile::Greedy => {
            bot_greedy_upgrade(lobby, idx);
            bot_buy_loop(lobby, idx, profile, rng)?;
            sale_income += bot_hero_power(lobby, idx, profile, rng)?;
            maybe_freeze(lobby, idx, profile);
        }
    }
    drain_discovers(lobby, idx, profile, rng)?;
    Ok(sale_income)
}

fn bot_naive(lobby: &mut Lobby, idx: usize, rng: &mut SplitMix64) -> Result<(), String> {
    let (tier, coins, cost) = {
        let manager = &lobby.managers[idx];
        (
            manager.scout_tier,
            manager.coins,
            manager.effective_upgrade_cost(),
        )
    };
    if tier < 6 && coins >= cost && rng.chance(5) {
        let _ = lobby.upgrade_scout_tier_for(idx);
    }
    if lobby.managers[idx].coins >= BUY_COST
        && !lobby.managers[idx].shop.is_empty()
        && rng.chance(85)
    {
        let offer = rng.range_usize(0, lobby.managers[idx].shop.len() - 1);
        let bench_slot = rng.range_usize(0, 2);
        let _ = lobby.buy_card_for(idx, offer, BuyPlacement::Bench(bench_slot));
        drain_discovers(lobby, idx, BotProfile::Naive, rng)?;
    }
    if lobby.managers[idx].coins >= 4 && rng.chance(8) {
        let _ = lobby.refresh_shop_for(idx);
    }
    let _ = bot_hero_power(lobby, idx, BotProfile::Naive, rng)?;
    drain_discovers(lobby, idx, BotProfile::Naive, rng)?;
    Ok(())
}

fn bot_tempo_upgrade(lobby: &mut Lobby, idx: usize) {
    let (tier, coins, cost) = {
        let manager = &lobby.managers[idx];
        (
            manager.scout_tier,
            manager.coins,
            manager.effective_upgrade_cost(),
        )
    };
    if tier >= 5 {
        return;
    }
    let should_upgrade =
        (lobby.round >= 4 && coins >= cost + 2) || (lobby.round >= 8 && coins >= cost);
    if should_upgrade {
        let _ = lobby.upgrade_scout_tier_for(idx);
    }
}

fn bot_greedy_upgrade(lobby: &mut Lobby, idx: usize) {
    if lobby.round < 2 {
        return;
    }
    for _ in 0..2 {
        let (tier, coins, cost) = {
            let manager = &lobby.managers[idx];
            (
                manager.scout_tier,
                manager.coins,
                manager.effective_upgrade_cost(),
            )
        };
        if tier >= 6 || coins < cost {
            break;
        }
        if lobby.upgrade_scout_tier_for(idx).is_err() {
            break;
        }
    }
}

fn bot_buy_loop(
    lobby: &mut Lobby,
    idx: usize,
    profile: BotProfile,
    rng: &mut SplitMix64,
) -> Result<(), String> {
    let mut refresh_attempts = 0usize;
    let mut buys = 0usize;
    while buys < 8 {
        let (coins, refresh_cost, shop_len) = {
            let manager = &lobby.managers[idx];
            (manager.coins, manager.refresh_cost(), manager.shop.len())
        };
        if coins >= BUY_COST && shop_len > 0 {
            let Some((offer_index, placement, worthwhile)) =
                evaluate_best_offer(lobby, idx, profile)
            else {
                if profile != BotProfile::Naive
                    && coins >= refresh_cost + BUY_COST
                    && refresh_attempts < 2
                {
                    refresh_attempts += 1;
                    if lobby.refresh_shop_for(idx).is_ok() {
                        continue;
                    }
                }
                break;
            };
            if !worthwhile {
                let can_refresh = coins >= refresh_cost + BUY_COST && refresh_attempts < 2;
                if can_refresh {
                    refresh_attempts += 1;
                    if lobby.refresh_shop_for(idx).is_ok() {
                        continue;
                    }
                } else if coins < 6 {
                    break;
                }
            }
            if lobby.buy_card_for(idx, offer_index, placement).is_err() {
                break;
            }
            buys += 1;
            drain_discovers(lobby, idx, profile, rng)?;
            continue;
        }
        if coins >= BUY_COST + refresh_cost && refresh_attempts < 2 && profile != BotProfile::Naive
        {
            refresh_attempts += 1;
            if lobby.refresh_shop_for(idx).is_ok() {
                continue;
            }
        }
        break;
    }
    if profile == BotProfile::Naive && lobby.managers[idx].coins >= 4 && rng.chance(15) {
        let _ = lobby.refresh_shop_for(idx);
    }
    Ok(())
}

fn evaluate_best_offer(
    lobby: &Lobby,
    idx: usize,
    profile: BotProfile,
) -> Option<(usize, BuyPlacement, bool)> {
    let manager = &lobby.managers[idx];
    let counts = manager.starter_tribe_counts();
    let has_dreg = manager.has_dreg_starter();
    let weakest = weakest_quality(manager);
    let late = lobby.round >= 5;
    let target = match profile {
        BotProfile::Tempo => target_tribe(manager),
        BotProfile::Greedy => {
            if late {
                target_tribe(manager)
            } else {
                None
            }
        }
        BotProfile::Naive => None,
    };

    let mut best: Option<(usize, f32, BuyPlacement, bool)> = None;
    for (offer_index, def_id) in manager.shop.iter().enumerate() {
        let Some(definition) = card_def(def_id) else {
            continue;
        };
        if profile == BotProfile::Greedy && definition.tier < 5 {
            continue;
        }
        let instance = CardInstance::new(0, definition);
        let quality = card_quality(&instance);
        let copies = owned_normal_copies(manager, def_id);
        let dreg_slot = best_dreg_slot(manager, &instance);
        let dreg_fit = dreg_slot
            .map(|slot| slot_fit(manager.formation.slots()[slot].position, &instance))
            .unwrap_or(0.0);
        let placement = choose_placement(manager, definition, &instance, copies, target);
        let preferred_tribe = definition
            .tribe
            .is_some_and(|tribe| manager.preferred_tribes.contains(&tribe));
        let is_target = definition
            .tribe
            .zip(target)
            .is_some_and(|(tribe, wanted)| tribe == wanted);
        let tribe_count = definition
            .tribe
            .map(|tribe| counts.get(&tribe).copied().unwrap_or(0))
            .unwrap_or(0);

        let (score, worthwhile) = match profile {
            BotProfile::Tempo => {
                let mut score = quality * 8.0 + f32::from(definition.tier) * 3.0;
                if copies >= 2 {
                    score += 240.0;
                } else if copies == 1 {
                    score += 50.0;
                }
                if has_dreg {
                    score += 40.0 + dreg_fit * 20.0;
                } else {
                    score += (quality - weakest).max(-4.0) * 6.0;
                }
                if let Some(_tribe) = definition.tribe {
                    if is_target {
                        score += 24.0;
                        score += match tribe_count {
                            1 | 3 | 5 => 18.0,
                            2 | 4 => 6.0,
                            _ => 0.0,
                        } + f32::from(tribe_count as u16) * 2.0;
                    } else if preferred_tribe {
                        score += 8.0 + f32::from(tribe_count as u16);
                    }
                }
                if definition.tribe == Some(Tribe::Wonderkids) && !is_target && !preferred_tribe {
                    score -= 90.0;
                }
                let worthwhile = copies >= 2
                    || copies == 1
                    || has_dreg
                    || preferred_tribe
                    || is_target
                    || quality > weakest + 0.5;
                (score, worthwhile)
            }
            BotProfile::Greedy => {
                let mut score = quality * 4.2 + f32::from(definition.tier) * 8.0;
                if copies >= 2 {
                    score += 35.0;
                } else if copies == 1 {
                    score += 4.0;
                }
                if has_dreg {
                    score += 42.0 + dreg_fit * 16.0;
                } else {
                    score += (quality - weakest).max(-4.0) * 4.0;
                }
                if definition.tier >= 4 {
                    score += 14.0 + f32::from(definition.tier - 3) * 6.0;
                }
                if late {
                    if let Some(_tribe) = definition.tribe {
                        if is_target {
                            score += 34.0;
                            score += match tribe_count {
                                1 | 3 | 5 => 24.0,
                                2 | 4 => 10.0,
                                _ => 0.0,
                            } + f32::from(tribe_count as u16) * 2.0;
                        } else if preferred_tribe {
                            score += 8.0;
                        }
                    }
                }
                if definition.tribe == Some(Tribe::Wonderkids) && !is_target && !preferred_tribe {
                    score -= 90.0;
                }
                let worthwhile = has_dreg
                    || definition.tier >= 4
                    || quality > weakest + 0.5
                    || (late && (is_target || preferred_tribe));
                (score, worthwhile)
            }
            BotProfile::Naive => (0.0, true),
        };
        match best {
            Some((_, best_score, _, _)) if best_score >= score => {}
            _ => best = Some((offer_index, score, placement, worthwhile)),
        }
    }
    best.map(|(index, _, placement, worthwhile)| (index, placement, worthwhile))
}

fn target_tribe(manager: &Manager) -> Option<Tribe> {
    let mut best: Option<(Tribe, u32)> = None;
    for tribe in &manager.preferred_tribes {
        let count = manager
            .cards
            .values()
            .filter(|card| card.tribe() == Some(*tribe))
            .count() as u32;
        match best {
            Some((_, best_count)) if best_count >= count => {}
            _ => best = Some((*tribe, count)),
        }
    }
    best.map(|(tribe, _)| tribe)
}

fn choose_placement(
    manager: &Manager,
    definition: &CardDef,
    instance: &CardInstance,
    copies: u32,
    target: Option<Tribe>,
) -> BuyPlacement {
    if let Some(slot) = best_dreg_slot(manager, instance) {
        return BuyPlacement::Starter(slot);
    }
    if copies >= 2 {
        return BuyPlacement::Auto;
    }
    let Some(target_tribe) = target else {
        return BuyPlacement::Auto;
    };
    if definition.tribe != Some(target_tribe) {
        return BuyPlacement::Auto;
    }
    // Prefer replacing the weakest off-tribe starter, then off-tribe bench card,
    // but never downgrade a clearly stronger player just to force a tribe count.
    let incoming_quality = card_quality(instance);
    let weakest_any = manager
        .starters
        .iter()
        .chain(manager.bench.iter().flatten())
        .filter_map(|card_id| manager.cards.get(card_id))
        .filter(|card| !card.is_dreg() && !card.in_form && card.def_id != definition.id)
        .map(card_quality)
        .fold(f32::INFINITY, f32::min);
    let mut worst_starter: Option<(usize, f32)> = None;
    for (slot, card_id) in manager.starters.iter().enumerate() {
        let Some(card) = manager.cards.get(card_id) else {
            continue;
        };
        if card.is_dreg()
            || card.in_form
            || card.def_id == definition.id
            || card.tribe() == Some(target_tribe)
        {
            continue;
        }
        let quality = card_quality(card);
        if quality > incoming_quality + 1.0 || quality > weakest_any + 2.0 {
            continue;
        }
        if worst_starter.is_none_or(|(_, best)| quality < best) {
            worst_starter = Some((slot, quality));
        }
    }
    if let Some((slot, _)) = worst_starter {
        return BuyPlacement::Starter(slot);
    }
    let mut worst_bench: Option<(usize, f32)> = None;
    for (slot, card_id) in manager.bench.iter().enumerate() {
        let Some(card) = card_id.and_then(|id| manager.cards.get(&id)) else {
            continue;
        };
        if card.is_dreg()
            || card.in_form
            || card.def_id == definition.id
            || card.tribe() == Some(target_tribe)
        {
            continue;
        }
        let quality = card_quality(card);
        if quality > incoming_quality + 1.0 || quality > weakest_any + 2.0 {
            continue;
        }
        if worst_bench.is_none_or(|(_, best)| quality < best) {
            worst_bench = Some((slot, quality));
        }
    }
    if let Some((slot, _)) = worst_bench {
        return BuyPlacement::Bench(slot);
    }
    BuyPlacement::Auto
}

fn choose_discover(
    lobby: &Lobby,
    idx: usize,
    profile: BotProfile,
    choices: &[String],
    rng: &mut SplitMix64,
) -> usize {
    if choices.is_empty() {
        return 0;
    }
    if profile == BotProfile::Naive {
        return rng.range_usize(0, choices.len() - 1);
    }
    let manager = &lobby.managers[idx];
    let counts = manager.starter_tribe_counts();
    let has_dreg = manager.has_dreg_starter();
    let late = lobby.round >= 5;
    let target = target_tribe(manager);
    let mut best_index = 0usize;
    let mut best_score = f32::MIN;
    for (index, def_id) in choices.iter().enumerate() {
        let Some(definition) = card_def(def_id) else {
            continue;
        };
        let instance = CardInstance::new(0, definition);
        let quality = card_quality(&instance);
        let copies = owned_normal_copies(manager, def_id);
        let dreg_fit = best_dreg_slot(manager, &instance)
            .map(|slot| slot_fit(manager.formation.slots()[slot].position, &instance))
            .unwrap_or(0.0);
        let preferred_tribe = definition
            .tribe
            .is_some_and(|tribe| manager.preferred_tribes.contains(&tribe));
        let is_target = definition
            .tribe
            .zip(target)
            .is_some_and(|(tribe, wanted)| tribe == wanted);
        let tribe_count = definition
            .tribe
            .map(|tribe| counts.get(&tribe).copied().unwrap_or(0))
            .unwrap_or(0);
        let mut score = match profile {
            BotProfile::Tempo => quality * 8.0 + f32::from(definition.tier) * 3.0,
            BotProfile::Greedy => quality * 4.2 + f32::from(definition.tier) * 8.0,
            BotProfile::Naive => 0.0,
        };
        if copies >= 2 {
            score += if profile == BotProfile::Tempo {
                240.0
            } else {
                35.0
            };
        } else if copies == 1 {
            score += if profile == BotProfile::Tempo {
                46.0
            } else {
                4.0
            };
        }
        if has_dreg {
            score += if profile == BotProfile::Tempo {
                55.0
            } else {
                42.0
            } + dreg_fit * 20.0;
        }
        if let Some(_tribe) = definition.tribe {
            match profile {
                BotProfile::Tempo => {
                    if is_target {
                        score += 24.0;
                        score += match tribe_count {
                            1 | 3 | 5 => 18.0,
                            2 | 4 => 6.0,
                            _ => 0.0,
                        };
                    } else if preferred_tribe {
                        score += 8.0;
                    }
                }
                BotProfile::Greedy => {
                    if late {
                        if is_target {
                            score += 34.0;
                            score += match tribe_count {
                                1 | 3 | 5 => 24.0,
                                2 | 4 => 10.0,
                                _ => 0.0,
                            };
                        } else if preferred_tribe {
                            score += 8.0;
                        }
                    }
                }
                BotProfile::Naive => {}
            }
        }
        if definition.tribe == Some(Tribe::Wonderkids) && !is_target && !preferred_tribe {
            score -= 90.0;
        }
        if score > best_score {
            best_score = score;
            best_index = index;
        }
    }
    best_index
}

fn drain_discovers(
    lobby: &mut Lobby,
    idx: usize,
    profile: BotProfile,
    rng: &mut SplitMix64,
) -> Result<(), String> {
    let mut guard = 0usize;
    while !lobby.managers[idx].pending_discovers.is_empty() && guard < 16 {
        guard += 1;
        let choices = lobby.managers[idx]
            .pending_discovers
            .front()
            .map(|offer| offer.choices.clone())
            .unwrap_or_default();
        if choices.is_empty() {
            lobby.managers[idx].pending_discovers.pop_front();
            continue;
        }
        let choice = choose_discover(lobby, idx, profile, &choices, rng);
        if lobby.claim_discover_for(idx, choice).is_err() {
            break;
        }
    }
    Ok(())
}

fn bot_hero_power(
    lobby: &mut Lobby,
    idx: usize,
    profile: BotProfile,
    rng: &mut SplitMix64,
) -> Result<u32, String> {
    let (hero, used, coins) = {
        let manager = &lobby.managers[idx];
        (
            manager.hero,
            manager.hero_power_used_this_round,
            manager.coins,
        )
    };
    let definition = hero_def(hero);
    if definition.kind != HeroPowerKind::Active || used || coins < definition.cost {
        return Ok(0);
    }
    if profile == BotProfile::Naive && !rng.chance(15) {
        return Ok(0);
    }

    match hero {
        HeroId::Hoarder => {
            if profile == BotProfile::Naive {
                let _ = lobby.trigger_hero_power_for(idx, None);
                return Ok(0);
            }
            let target = lobby.managers[idx]
                .bench
                .iter()
                .flatten()
                .filter_map(|id| lobby.managers[idx].cards.get(id))
                .filter(|card| !card.is_dreg() && !card.in_form)
                .min_by_key(|card| (card_quality(card) as i32, card.id))
                .map(|card| card.id);
            let Some(target_id) = target else {
                return Ok(0);
            };
            if lobby.trigger_hero_power_for(idx, None).is_ok() {
                let before = lobby.managers[idx].coins;
                if lobby.sell_card_for(idx, target_id).is_ok() {
                    let after = lobby.managers[idx].coins;
                    return Ok(after.saturating_sub(before));
                }
            }
            Ok(0)
        }
        HeroId::Tactician => {
            let manager = &lobby.managers[idx];
            let mut candidates: Vec<(bool, f32, u32)> = Vec::new();
            for card in manager
                .starters
                .iter()
                .chain(manager.bench.iter().flatten())
                .filter_map(|id| manager.cards.get(id))
            {
                if card.is_dreg() || card.in_form {
                    continue;
                }
                // Never break an owned pair/triple just to trigger Tactician.
                if owned_normal_copies(manager, &card.def_id) > 1 {
                    continue;
                }
                let is_target_tribe = card
                    .tribe()
                    .is_some_and(|tribe| manager.preferred_tribes.contains(&tribe));
                candidates.push((is_target_tribe, card.overall() as f32, card.id));
            }
            if let Some((_, _, target_id)) = candidates.into_iter().min_by(|a, b| {
                a.0.cmp(&b.0)
                    .then_with(|| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .then_with(|| a.2.cmp(&b.2))
            }) {
                let _ = lobby.trigger_hero_power_for(idx, Some(target_id));
                drain_discovers(lobby, idx, profile, rng)?;
            }
            Ok(0)
        }
        HeroId::YouthGuru => {
            let has_target = lobby.managers[idx].cards.values().any(|card| {
                !card.is_dreg() && (card.tribe() == Some(Tribe::Wonderkids) || card.age() <= 21)
            });
            if !has_target {
                return Ok(0);
            }
            let _ = lobby.trigger_hero_power_for(idx, None);
            drain_discovers(lobby, idx, profile, rng)?;
            Ok(0)
        }
        HeroId::ScoutMaster => {
            let _ = lobby.trigger_hero_power_for(idx, None);
            drain_discovers(lobby, idx, profile, rng)?;
            Ok(0)
        }
        HeroId::WheelDealer | HeroId::Gaffer | HeroId::TalentSpotter | HeroId::BoardroomFixer => {
            Ok(0)
        }
    }
}

fn maybe_freeze(lobby: &mut Lobby, idx: usize, profile: BotProfile) {
    let manager = &lobby.managers[idx];
    if manager.shop_frozen || manager.coins >= BUY_COST || manager.shop.is_empty() {
        return;
    }
    let worth_holding = manager.shop.iter().any(|def_id| {
        let Some(definition) = card_def(def_id) else {
            return false;
        };
        let copies = owned_normal_copies(manager, def_id);
        copies >= 1 || (profile == BotProfile::Greedy && definition.tier >= 4)
    });
    if worth_holding {
        lobby.managers[idx].shop_frozen = true;
    }
}

fn owned_normal_copies(manager: &Manager, def_id: &str) -> u32 {
    manager
        .cards
        .values()
        .filter(|card| card.def_id == def_id && !card.in_form)
        .count() as u32
}

fn weakest_quality(manager: &Manager) -> f32 {
    manager
        .starters
        .iter()
        .chain(manager.bench.iter().flatten())
        .filter_map(|id| manager.cards.get(id))
        .map(card_quality)
        .fold(f32::INFINITY, f32::min)
}

fn best_dreg_slot(manager: &Manager, card: &CardInstance) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (slot, card_id) in manager.starters.iter().enumerate() {
        let Some(owned) = manager.cards.get(card_id) else {
            continue;
        };
        if !owned.is_dreg() {
            continue;
        }
        let fit = slot_fit(manager.formation.slots()[slot].position, card);
        match best {
            Some((_, best_fit)) if best_fit >= fit => {}
            _ => best = Some((slot, fit)),
        }
    }
    best.map(|(slot, _)| slot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soak_report_is_deterministic_and_well_formed() {
        let first = run_royale_soak(3, 42).expect("soak run");
        let second = run_royale_soak(3, 42).expect("repeat soak run");
        assert_eq!(first.runs, 3);
        assert_eq!(first.seed, 42);
        assert_eq!(first.bots.len(), 3);
        assert_eq!(first.tribes.len(), 8);
        assert_eq!(first.heroes.len(), 8);
        assert_eq!(first.gates.len(), 7);
        assert_eq!(first.max_rounds, second.max_rounds);
        assert_eq!(first.avg_rounds.to_bits(), second.avg_rounds.to_bits());
        assert!(first.manager_rounds > 0);
        assert!(first.avg_winner_triples >= 0.0);
        assert!(first.render().contains("Draft Royale balance soak"));
    }

    #[test]
    fn dominant_tribe_attribution_is_single_and_deterministic() {
        let mut counts = BTreeMap::new();
        counts.insert(Tribe::TikiTaka, 4);
        counts.insert(Tribe::Gegenpress, 4);
        counts.insert(Tribe::WingPlay, 2);
        // Tie breaks toward the earliest Tribe::ALL entry (Gegenpress before Tiki-Taka).
        assert_eq!(dominant_tribe_for_counts(&counts), Some(Tribe::Gegenpress));
        counts.insert(Tribe::TikiTaka, 5);
        assert_eq!(dominant_tribe_for_counts(&counts), Some(Tribe::TikiTaka));
        assert_eq!(dominant_tribe_for_counts(&BTreeMap::new()), None);
    }
}
