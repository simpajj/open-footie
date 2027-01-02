//! Headless season soak for the match engine.
//!
//! Usage:
//!   cargo run -p sim-core --bin cli-soak -- --seed 42 --league 1
//!
//! The default run simulates one complete 20-team division: 38 matchdays and
//! 380 matches, fanned out with `rayon`. It prints goals, the home/draw/away
//! split, the table spread, top scorer, positional goal and shot shares, cards,
//! and a controlled Defensive+Direct vs Overload+High Press tactics check.

use std::collections::BTreeMap;
use std::process::ExitCode;
use std::time::Instant;

use sim_core::royale::{run_royale_soak, RoyaleSoakReport};
use sim_core::{
    generate_world, measure_intent_axes, measure_outcome_axes, season_soak, simulate_match, Game,
    IdentityPreset, MatchConfig, MatchTeam, Mentality, NewGameConfig, PassingStyle, Player,
    Pressing, SeasonEconomyReport, SeasonSummary, Tactics, World, WorldGenConfig,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("cli-soak: {message}");
            eprintln!("Try `cargo run -p sim-core --bin cli-soak -- --help`.");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut seed = 42u64;
    let mut league_id = 1u32;
    let mut seasons: Option<u8> = None;
    let mut calibrate_identity = false;
    let mut royale = false;
    let mut royale_runs: Option<usize> = None;
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                let value = args.next().ok_or("--seed needs a value")?;
                seed = value
                    .parse()
                    .map_err(|_| format!("invalid seed: {value}"))?;
            }
            "--league" => {
                let value = args.next().ok_or("--league needs a value")?;
                league_id = value
                    .parse()
                    .map_err(|_| format!("invalid league id: {value}"))?;
            }
            "--seasons" => {
                let value = args.next().ok_or("--seasons needs a value")?;
                let parsed: u8 = value
                    .parse()
                    .map_err(|_| format!("invalid season count: {value}"))?;
                if parsed == 0 {
                    return Err("--seasons must be at least 1".to_string());
                }
                seasons = Some(parsed);
            }
            "--calibrate-identity" => {
                calibrate_identity = true;
            }
            "--royale" => {
                royale = true;
            }
            "--runs" => {
                let value = args.next().ok_or("--runs needs a value")?;
                let parsed: usize = value
                    .parse()
                    .map_err(|_| format!("invalid run count: {value}"))?;
                if parsed == 0 {
                    return Err("--runs must be at least 1".to_string());
                }
                royale_runs = Some(parsed);
            }
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    if royale {
        return run_royale_mode(seed, royale_runs.unwrap_or(100));
    }
    if royale_runs.is_some() {
        return Err("--runs requires --royale".to_string());
    }

    if calibrate_identity {
        return run_identity_calibration(seed);
    }

    if let Some(seasons) = seasons {
        return run_multi_season(seed, seasons);
    }

    let world = generate_world(&WorldGenConfig {
        seed,
        ..WorldGenConfig::default()
    });
    let report = season_soak(&world, league_id, seed).map_err(|error| error.to_string())?;

    let elapsed_ms = report.elapsed.as_secs_f64() * 1_000.0;
    println!("OpenFootie match-engine season soak");
    println!("  seed          {seed}");
    println!(
        "  league        {} (id {})",
        report.league_name, report.league_id
    );
    println!(
        "  season        {} matchdays, {} matches",
        report.matchdays, report.matches
    );
    println!(
        "  avg goals     {:.2} per game ({} total)",
        report.average_goals_per_match(),
        report.goals
    );
    println!(
        "  result        home {:.1}% / draw {:.1}% / away {:.1}%",
        report.home_win_percent(),
        report.draw_percent(),
        report.away_win_percent()
    );
    match report.top_scorer() {
        Some(scorer) => println!(
            "  top scorer    {} ({}) — {} goals",
            scorer.player_name, scorer.club_name, scorer.goals
        ),
        None => println!("  top scorer    none"),
    }
    println!(
        "  league table  1st {} pts / 20th {} pts (spread {})",
        report.top_points,
        report.bottom_points,
        report.table_spread()
    );
    println!(
        "  goal share    FW {:.1}% / MID {:.1}% / DEF {:.1}%",
        report.positional_goals.forward_percent(),
        report.positional_goals.midfield_percent(),
        report.positional_goals.defender_percent()
    );
    println!(
        "  shot share    ST {:.1}% / WG-AM {:.1}% / CM {:.1}% / DEF {:.1}%",
        report.shot_roles.striker_percent(),
        report.shot_roles.wide_creator_percent(),
        report.shot_roles.central_mid_percent(),
        report.shot_roles.defender_percent()
    );
    let matrix = &report.tactical_matrix;
    println!(
        "  tactics       Def+Direct {:.1}% / draw {:.1}% / Overload+HP {:.1}% ({})",
        matrix.defensive_direct_percent(),
        matrix.draw_percent(),
        matrix.overload_high_press_percent(),
        if matrix.is_competitive() {
            "competitive"
        } else {
            "one-sided"
        }
    );
    println!(
        "  marking PPG   Zonal {:.3} / Mixed {:.3} / Man-Marking {:.3} (spread {:.3}, max combo {:.3})",
        matrix.marking_ppg[0],
        matrix.marking_ppg[1],
        matrix.marking_ppg[2],
        matrix.marking_spread(),
        matrix.max_marking_combo_ppg
    );
    println!(
        "  HP stamina    Zonal {:.1} / Mixed {:.1} / Man-Marking {:.1}",
        matrix.high_press_stamina_end[0],
        matrix.high_press_stamina_end[1],
        matrix.high_press_stamina_end[2]
    );
    println!(
        "  red cards     {:.3} per game ({} total)",
        report.red_cards_per_match(),
        report.red_cards
    );
    println!("  yellow cards  {}", report.yellow_cards);
    println!("  elapsed       {elapsed_ms:.1} ms");
    println!("soak: OK");

    Ok(())
}

fn run_royale_mode(seed: u64, runs: usize) -> Result<(), String> {
    let report: RoyaleSoakReport = run_royale_soak(runs, seed)?;
    print!("{}", report.render());
    if report.all_passed() {
        println!("soak: OK");
        Ok(())
    } else {
        println!("soak: FAILED ({} sanity gate(s))", report.failed_gates());
        Err(format!(
            "{} Draft Royale sanity gate(s) failed",
            report.failed_gates()
        ))
    }
}

fn run_multi_season(seed: u64, seasons: u8) -> Result<(), String> {
    let started = Instant::now();
    let mut game = Game::new(NewGameConfig {
        seed,
        manager_name: "Soak Manager".to_string(),
        user_club_id: 1,
        season_start_year: 2025,
        editor_enabled: true,
    })
    .map_err(|error| error.to_string())?;
    let initial_tier1_distribution: Vec<(String, BTreeMap<IdentityPreset, u32>)> = game
        .world
        .leagues
        .iter()
        .filter(|league| league.tier == 1)
        .map(|league| (league.name.clone(), game.current_preset_counts(league.id)))
        .collect();

    let mut rating_min = 10.0f64;
    let mut rating_max = 1.0f64;
    let mut ratings_seen = 0u64;
    let mut days = 0u32;
    let mut printed_reports = 0usize;

    println!("OpenFootie {seasons}-season career soak");
    println!("  seed          {seed}");
    println!("  seasons       {seasons}");
    println!();
    println!("TRANSFER & ECONOMY REPORT — PER SEASON");
    println!(
        "  Season   Trns  /club  Paid  Free  List%   MedFee   P90Fee   Record   F/V med  F/V p90  Spend/Cash  Neg  Wage%  Squads     Flags  Age    <=21  22-29  30+   Up/Same/Down  PingPong"
    );

    while game.season_summaries.len() < usize::from(seasons) {
        let report = game.advance_day().map_err(|error| error.to_string())?;
        days = days.saturating_add(report.days_advanced);
        if report.stop.is_none() {
            return Err("calendar stalled without an actionable stop".to_string());
        }
        if days > u32::from(seasons).saturating_mul(400) {
            return Err("multi-season soak exceeded its day budget".to_string());
        }
        game.validate().map_err(|error| error.to_string())?;
        for stats in game.player_stats.values() {
            if stats.rating_count == 0 {
                continue;
            }
            let average = stats.average_rating();
            if !average.is_finite() {
                return Err(format!(
                    "player {} produced a non-finite average rating",
                    stats.player_id
                ));
            }
            rating_min = rating_min.min(average);
            rating_max = rating_max.max(average);
            ratings_seen += u64::from(stats.rating_count);
        }
        while printed_reports < game.economy_reports.len() {
            let economy = &game.economy_reports[printed_reports];
            println!("  {}", compact_economy_row(economy));
            printed_reports += 1;
        }
    }

    let summaries: &[SeasonSummary] = &game.season_summaries;
    let matches: u32 = summaries.iter().map(|season| season.matches).sum();
    let goals: u32 = summaries.iter().map(|season| season.goals).sum();
    let home_wins: u32 = summaries.iter().map(|season| season.home_wins).sum();
    let draws: u32 = summaries.iter().map(|season| season.draws).sum();
    let away_wins: u32 = summaries.iter().map(|season| season.away_wins).sum();
    let top_points: u32 = summaries
        .iter()
        .map(|season| u32::from(season.top_points))
        .sum();
    let bottom_points: u32 = summaries
        .iter()
        .map(|season| u32::from(season.bottom_points))
        .sum();
    let season_count = summaries.len().max(1) as f64;
    let average_goals = f64::from(goals) / f64::from(matches.max(1));
    let percent = |count: u32| 100.0 * f64::from(count) / f64::from(matches.max(1));

    let best_scorer = summaries
        .iter()
        .filter_map(|season| season.awards.golden_boot.as_ref())
        .max_by_key(|winner| winner.goals);

    if !(2.0..=3.5).contains(&average_goals) {
        return Err(format!(
            "goals per game drifted to {average_goals:.2} across {seasons} seasons"
        ));
    }
    if matches < u32::from(seasons) * 2_000 {
        return Err(format!(
            "only {matches} matches completed across {seasons} seasons"
        ));
    }
    if ratings_seen == 0 {
        return Err("no player ratings were recorded".to_string());
    }
    if !(1.0..=10.0).contains(&rating_min) || !(1.0..=10.0).contains(&rating_max) {
        return Err(format!(
            "average ratings escaped 1.0..=10.0 ({rating_min:.2}..={rating_max:.2})"
        ));
    }

    println!();
    println!("MATCH-ENGINE CALIBRATION — PER SEASON");
    println!("  Season   Matches  Goals/game  Home%  Draw%  Away%  TopPts  BottomPts  TopScorer");
    for summary in summaries {
        let season_matches = f64::from(summary.matches.max(1));
        println!(
            "  {:<8} {:>7}  {:>10.2}  {:>5.1}  {:>5.1}  {:>5.1}  {:>6}  {:>9}  {}",
            summary.season_label,
            summary.matches,
            f64::from(summary.goals) / season_matches,
            100.0 * f64::from(summary.home_wins) / season_matches,
            100.0 * f64::from(summary.draws) / season_matches,
            100.0 * f64::from(summary.away_wins) / season_matches,
            summary.top_points,
            summary.bottom_points,
            summary.awards.golden_boot.as_ref().map_or_else(
                || "—".to_string(),
                |winner| format!("{} ({}, {})", winner.name, winner.club_name, winner.goals)
            )
        );
    }

    println!();
    println!("TACTICAL LANDSCAPE — TIER 1 PRESET DISTRIBUTION");
    print_preset_distribution("Season 1", &initial_tier1_distribution);
    let final_distribution: Vec<(String, BTreeMap<IdentityPreset, u32>)> = game
        .world
        .leagues
        .iter()
        .filter(|league| league.tier == 1)
        .map(|league| (league.name.clone(), game.current_preset_counts(league.id)))
        .collect();
    print_preset_distribution(&format!("Season {seasons}"), &final_distribution);
    if !game.directive_history.is_empty() {
        println!("  Federation directives");
        for directive in &game.directive_history {
            println!(
                "    {}  {}  ({})  — {}",
                directive.kind.label(),
                directive.season_label_range(),
                if directive.start_season <= game.season_start_year
                    && game.season_start_year <= directive.end_season
                {
                    "active"
                } else {
                    "expired"
                },
                directive.effect_summary
            );
        }
    }
    let mut meta_history_by_season: BTreeMap<u16, BTreeMap<IdentityPreset, u32>> = BTreeMap::new();
    for snapshot in &game.league_meta_history {
        let aggregate = meta_history_by_season.entry(snapshot.season).or_default();
        for (preset, count) in &snapshot.preset_counts {
            *aggregate.entry(*preset).or_insert(0) += *count;
        }
    }
    if !meta_history_by_season.is_empty() {
        println!("  Tier 1 meta aggregate by season");
        for (season, counts) in meta_history_by_season
            .iter()
            .take(1)
            .chain(meta_history_by_season.iter().rev().take(1))
        {
            let line = counts
                .iter()
                .filter(|(_, count)| **count > 0)
                .map(|(preset, count)| format!("{} {count}", preset.label()))
                .collect::<Vec<_>>()
                .join(" · ");
            println!("    {season}/{:02}  {line}", (season + 1) % 100);
        }
    }

    print_economy_summary(&game.economy_reports);
    print_pnl_breakdown(&game.economy_reports);
    let pnl_issues: Vec<String> = game
        .economy_reports
        .iter()
        .flat_map(|report| {
            sim_core::pnl_sanity_issues(report)
                .into_iter()
                .map(move |issue| format!("{}: {issue}", report.season_label))
        })
        .collect();
    println!();
    println!("P&L SANITY CHECK");
    if let Some(report) = game.economy_reports.last() {
        for tier in &report.pnl_breakdown {
            let margin_ok = tier.median_operating_margin_ex_transfers >= 0;
            let net_ok = tier.median_net_cash_change > -50_000_000;
            let deficit_ok = tier.avg_operating_margin_ex_transfers > -25_000_000;
            println!(
                "  Tier {} median op margin {:>8}  {:<4}  target >= 0M",
                tier.tier,
                money_compact(tier.median_operating_margin_ex_transfers),
                if margin_ok { "PASS" } else { "FAIL" }
            );
            println!(
                "  Tier {} median net cash  {:>8}  {:<4}  target > -50M",
                tier.tier,
                money_compact(tier.median_net_cash_change),
                if net_ok { "PASS" } else { "FAIL" }
            );
            println!(
                "  Tier {} avg op margin    {:>8}  {:<4}  target > -25M",
                tier.tier,
                money_compact(tier.avg_operating_margin_ex_transfers),
                if deficit_ok { "PASS" } else { "FAIL" }
            );
            let costs_ok = tier.avg_player_wages > 0
                && tier.avg_staff_wages > 0
                && tier.avg_facility_upkeep > 0
                && tier.avg_operations > 0
                && tier.avg_matchday_costs <= tier.avg_matchday.max(1).saturating_mul(3);
            println!(
                "  Tier {} cost scale       {:>8}  {:<4}  target wages/upkeep/ops positive, matchday costs <= 3x gate",
                tier.tier,
                money_compact(tier.avg_total_expenditure),
                if costs_ok { "PASS" } else { "FAIL" }
            );
        }
    }
    if pnl_issues.is_empty() {
        println!("  All-season P&L checks  PASS");
    } else {
        for issue in &pnl_issues {
            println!("  FAIL  {issue}");
        }
        return Err(format!("P&L sanity check failed: {}", pnl_issues[0]));
    }

    println!();
    println!("OFF-SEASON AWARDS — PER SEASON");
    println!("  Season   Golden Boot                         Player of the Season                  Manager of the Season");
    for summary in summaries {
        let awards = &summary.awards;
        let player_line = |winner: Option<&sim_core::AwardWinner>| {
            winner.map_or_else(
                || "—".to_string(),
                |winner| format!("{} ({}) · {}", winner.name, winner.club_name, winner.detail),
            )
        };
        let manager_line = |winner: Option<&sim_core::AwardWinner>| {
            winner.map_or_else(
                || "—".to_string(),
                |winner| format!("{} · {}", winner.name, winner.detail),
            )
        };
        println!(
            "  {:<8} {:<44} {:<46} {}",
            summary.season_label,
            player_line(awards.golden_boot.as_ref()),
            player_line(awards.player_of_season.as_ref()),
            manager_line(awards.manager_of_season.as_ref())
        );
    }

    print_phase7_checks(summaries, &game.economy_reports);
    print_nation_dynamics(&game, summaries);

    println!();
    println!("LIVING WORLD — WORLD EVENTS & AI MANAGER MOVEMENT");
    let mut events_by_season: BTreeMap<u16, usize> = BTreeMap::new();
    for record in &game.world_event_history {
        *events_by_season.entry(record.season).or_insert(0) += 1;
    }
    for season in events_by_season.values() {
        if *season > sim_core::WORLD_EVENT_MAX_PER_SEASON {
            return Err(format!(
                "world-event cap exceeded in a season: {season} > {}",
                sim_core::WORLD_EVENT_MAX_PER_SEASON
            ));
        }
    }
    let total_events = game.world_event_history.len();
    let season_labels: Vec<String> = summaries
        .iter()
        .map(|summary| {
            format!(
                "{}:{}",
                summary.season_label,
                events_by_season
                    .get(&summary.season_start_year)
                    .copied()
                    .unwrap_or(0)
            )
        })
        .collect();
    println!("  World events by season    {}", season_labels.join(" · "));
    println!(
        "  World events total        {} (avg {:.2}/season globally, hard cap {})",
        total_events,
        total_events as f64 / season_count,
        sim_core::WORLD_EVENT_MAX_PER_SEASON
    );
    let sackings_total = game.manager_sacking_log.len();
    let league_count = game.world.leagues.len().max(1) as f64;
    let mut sackings_by_league_season: BTreeMap<(u16, u32), usize> = BTreeMap::new();
    for record in &game.manager_sacking_log {
        *sackings_by_league_season
            .entry((record.season, record.league_id))
            .or_insert(0) += 1;
    }
    let max_sackings = sackings_by_league_season
        .values()
        .copied()
        .max()
        .unwrap_or(0);
    println!(
        "  AI manager sackings       {} total · avg {:.2} per league per season · max {} in one league/season",
        sackings_total,
        sackings_total as f64 / (league_count * season_count),
        max_sackings
    );
    let free_managers = game.free_agent_managers().len();
    println!(
        "  AI manager pool           {} total · {} free agents",
        game.ai_managers.len(),
        free_managers
    );

    let elapsed = started.elapsed();
    println!();
    println!(
        "  matches       {matches} ({} per season)",
        matches / u32::from(seasons)
    );
    println!("  goals         {goals} ({average_goals:.2} per game)");
    println!(
        "  result        home {:.1}% / draw {:.1}% / away {:.1}%",
        percent(home_wins),
        percent(draws),
        percent(away_wins)
    );
    println!(
        "  points        avg top {:.0} / bottom {:.0} per season",
        f64::from(top_points) / season_count,
        f64::from(bottom_points) / season_count
    );
    match best_scorer {
        Some(winner) => println!(
            "  top scorer    {} ({}) — {} goals in one season",
            winner.name, winner.club_name, winner.goals
        ),
        None => println!("  top scorer    none"),
    }
    println!("  ratings       {rating_min:.2}–{rating_max:.2} average (no NaN)");
    println!("  tables        all league tables valid");
    println!("  elapsed       {:.1} ms", elapsed.as_secs_f64() * 1_000.0);
    println!("soak: OK");
    Ok(())
}

fn print_nation_dynamics(game: &Game, summaries: &[SeasonSummary]) {
    let Some(first_summary) = summaries.first() else {
        return;
    };
    let Some(last_summary) = summaries.last() else {
        return;
    };
    let first_season = first_summary.season_start_year;
    let last_season = last_summary.season_start_year;
    println!();
    println!("DYNAMIC WORLD — NATION COEFFICIENTS & ECONOMIC WEATHER");
    for (label, season) in [("Season 1", first_season), ("Season 10", last_season)] {
        let mut snapshots: Vec<&sim_core::NationDynamicsSnapshot> = game
            .nation_dynamics_history
            .iter()
            .filter(|snapshot| snapshot.season == season)
            .collect();
        if snapshots.is_empty() {
            continue;
        }
        snapshots.sort_by_key(|snapshot| snapshot.rank);
        println!("  {label} ({})", sim_core::Season::new(season).label());
        for snapshot in snapshots {
            let nation = game.world.nation(snapshot.nation_id);
            let name = nation.map_or_else(
                || format!("Nation {}", snapshot.nation_id),
                |nation| nation.name.clone(),
            );
            let baseline_rep = game
                .nation_dynamics
                .get(&snapshot.nation_id)
                .map_or(snapshot.reputation, |state| state.baseline_reputation);
            let baseline_regen = game
                .nation_dynamics
                .get(&snapshot.nation_id)
                .map_or(snapshot.regen_quality, |state| state.baseline_regen_quality);
            let trend = if snapshot.rank < snapshot.previous_rank {
                "↑"
            } else if snapshot.rank > snapshot.previous_rank {
                "↓"
            } else {
                "→"
            };
            println!(
                "    #{} {:<8} {trend} 5-yr pts {:>5.1} · rep {}/20 ({:+}) · regen {}/20 ({:+}) · broadcast {:.3}x",
                snapshot.rank,
                name,
                snapshot.five_year_points,
                snapshot.reputation,
                snapshot.reputation as i8 - baseline_rep as i8,
                snapshot.regen_quality,
                snapshot.regen_quality as i8 - baseline_regen as i8,
                snapshot.broadcast_multiplier_bp as f64 / 10_000.0,
            );
        }
    }
    let weather: Vec<String> = game
        .economic_weather_history()
        .iter()
        .map(|record| {
            let scope = record
                .nation_id
                .and_then(|id| game.world.nation(id))
                .map_or_else(|| "global".to_string(), |nation| nation.name.clone());
            format!("{} {} ({})", record.season, record.kind.label(), scope)
        })
        .collect();
    if weather.is_empty() {
        println!("  Economic weather cycles  none");
    } else {
        println!("  Economic weather cycles  {}", weather.join(" · "));
    }
}

fn print_phase7_checks(summaries: &[SeasonSummary], reports: &[SeasonEconomyReport]) {
    let Some(latest) = reports.last() else {
        return;
    };
    let Some(first) = reports.first() else {
        return;
    };
    let Some(latest_summary) = summaries.last() else {
        return;
    };
    let tier_one = latest.tier_balances.iter().find(|tier| tier.tier == 1);
    let tier_two = latest.tier_balances.iter().find(|tier| tier.tier == 2);
    let negative_percent =
        100.0 * f64::from(latest.negative_clubs) / f64::from(latest.clubs.max(1));
    let squad_flags: u32 = reports.iter().map(red_flag_count).sum();
    let market_ok = reports
        .iter()
        .all(|report| report.transfers_per_club >= 2.0);
    let goals_ok = (2.65..=2.80)
        .contains(&(f64::from(latest_summary.goals) / f64::from(latest_summary.matches.max(1))));
    let home_percent =
        100.0 * f64::from(latest_summary.home_wins) / f64::from(latest_summary.matches.max(1));
    let draw_percent =
        100.0 * f64::from(latest_summary.draws) / f64::from(latest_summary.matches.max(1));
    let away_percent =
        100.0 * f64::from(latest_summary.away_wins) / f64::from(latest_summary.matches.max(1));
    let distribution_ok = (39.0..=47.0).contains(&home_percent)
        && (22.0..=28.0).contains(&draw_percent)
        && (28.0..=35.0).contains(&away_percent);
    let p90_floor = (first.p90_fee as f64 * 0.75) as i64;
    let record_floor = (first.record_fee as f64 * 0.75) as i64;
    let fees_ok = latest.p90_fee >= p90_floor && latest.record_fee >= record_floor;
    let tier_one_max_ok = tier_one.is_none_or(|tier| tier.max < 350_000_000);
    let age_ok = (18.0..=25.0).contains(&latest.age_21_and_under_percent)
        && (48.0..=58.0).contains(&latest.age_22_to_29_percent)
        && (18.0..=26.0).contains(&latest.age_30_plus_percent);
    let checks = [
        (
            "Goals/game",
            f64::from(latest_summary.goals) / f64::from(latest_summary.matches.max(1)),
            goals_ok,
            "2.65-2.80",
        ),
        (
            "Home share",
            home_percent,
            (39.0..=47.0).contains(&home_percent),
            "39-47%",
        ),
        (
            "Draw share",
            draw_percent,
            (22.0..=28.0).contains(&draw_percent),
            "22-28%",
        ),
        (
            "Away share",
            away_percent,
            (28.0..=35.0).contains(&away_percent),
            "28-35%",
        ),
        (
            "Age <=21",
            latest.age_21_and_under_percent,
            (18.0..=25.0).contains(&latest.age_21_and_under_percent),
            "18-25%",
        ),
        (
            "Age 22-29",
            latest.age_22_to_29_percent,
            (48.0..=58.0).contains(&latest.age_22_to_29_percent),
            "48-58%",
        ),
        (
            "Age 30+",
            latest.age_30_plus_percent,
            (18.0..=26.0).contains(&latest.age_30_plus_percent),
            "18-26%",
        ),
        (
            "Neg. clubs",
            negative_percent,
            negative_percent < 10.0,
            "<10%",
        ),
        (
            "Market /club",
            latest.transfers_per_club,
            market_ok,
            ">=2.0 all seasons",
        ),
        (
            "Squad flags",
            f64::from(squad_flags),
            squad_flags == 0 && latest.squad_min >= 16,
            "0 flags",
        ),
        (
            "Tier 1 max cash",
            tier_one.map_or(0.0, |tier| tier.max as f64),
            tier_one_max_ok,
            "<350M",
        ),
        (
            "P90+record fees",
            latest.p90_fee as f64,
            fees_ok,
            ">=75% of S1",
        ),
        (
            "Age distribution",
            latest.age_22_to_29_percent,
            age_ok,
            "all three buckets",
        ),
        (
            "Distribution H/D/A",
            home_percent,
            distribution_ok,
            "all three shares",
        ),
    ];
    println!();
    println!("PHASE 7 SANITY CHECK");
    for (label, value, ok, target) in checks {
        let value = if label.contains("cash") || label.contains("fees") {
            money_compact(value as i64)
        } else if label == "Squad flags" {
            format!("{value:.0}")
        } else if label.contains("Age")
            || label.contains("share")
            || label.contains("club")
            || label == "Neg. clubs"
        {
            format!("{value:.1}")
        } else {
            format!("{value:.2}")
        };
        println!(
            "  {:<18} {:>12}  {:<4}  target {}",
            label,
            value,
            if ok { "PASS" } else { "FAIL" },
            target
        );
    }
    println!(
        "  Tier 1 median      {:>12}",
        money_compact(tier_one.map_or(0, |tier| tier.median))
    );
    println!(
        "  Tier 2 median      {:>12}",
        money_compact(tier_two.map_or(0, |tier| tier.median))
    );
    println!(
        "  Season 10 age      <=21 {:.1}% · 22-29 {:.1}% · 30+ {:.1}%",
        latest.age_21_and_under_percent, latest.age_22_to_29_percent, latest.age_30_plus_percent
    );
    println!(
        "  Senior CA          S1 {:.1} -> S10 {:.1} · max {}",
        first.average_senior_ability, latest.average_senior_ability, latest.max_senior_ability
    );
    println!(
        "  Season 10 market   {:.2} transfers/club · P90 fee {} · record {}",
        latest.transfers_per_club,
        money_compact(latest.p90_fee),
        money_compact(latest.record_fee)
    );
}

fn print_pnl_breakdown(reports: &[SeasonEconomyReport]) {
    let Some(report) = reports.last() else {
        return;
    };
    println!();
    println!(
        "PER-TIER FULL-SEASON P&L BREAKDOWN — {}",
        report.season_label
    );
    println!("  Average per club by tier (income and expenditure in £M)");
    for tier in &report.pnl_breakdown {
        println!("  Tier {} · {} clubs", tier.tier, tier.clubs);
        println!(
            "    Income       Matchday {:>6.1}  Commercial {:>6.1}  Broadcast {:>6.1}  Prize {:>6.1}  Cup gates {:>6.1}  Transfers in {:>6.1}  TOTAL {:>6.1}",
            tier.avg_matchday as f64 / 1_000_000.0,
            tier.avg_commercial as f64 / 1_000_000.0,
            tier.avg_broadcast as f64 / 1_000_000.0,
            tier.avg_prize_money as f64 / 1_000_000.0,
            tier.avg_cup_gates as f64 / 1_000_000.0,
            tier.avg_transfers_in as f64 / 1_000_000.0,
            tier.avg_total_income as f64 / 1_000_000.0,
        );
        println!(
            "    Expenditure  Player wages {:>6.1}  Staff wages {:>6.1}  Upkeep {:>6.1}  Matchday costs {:>6.1}  Operations {:>6.1}  Dividends {:>6.1}  Transfers out {:>6.1}  Facility invest {:>6.1}  TOTAL {:>6.1}",
            tier.avg_player_wages as f64 / 1_000_000.0,
            tier.avg_staff_wages as f64 / 1_000_000.0,
            tier.avg_facility_upkeep as f64 / 1_000_000.0,
            tier.avg_matchday_costs as f64 / 1_000_000.0,
            tier.avg_operations as f64 / 1_000_000.0,
            tier.avg_board_dividends as f64 / 1_000_000.0,
            tier.avg_transfers_out as f64 / 1_000_000.0,
            tier.avg_facility_investment as f64 / 1_000_000.0,
            tier.avg_total_expenditure as f64 / 1_000_000.0,
        );
        println!(
            "    Operating margin ex-transfers  avg {:>6.1}M  median {:>6.1}M  ·  Net cash change  avg {:>6.1}M  median {:>6.1}M",
            tier.avg_operating_margin_ex_transfers as f64 / 1_000_000.0,
            tier.median_operating_margin_ex_transfers as f64 / 1_000_000.0,
            tier.avg_net_cash_change as f64 / 1_000_000.0,
            tier.median_net_cash_change as f64 / 1_000_000.0,
        );
    }
}

fn print_preset_distribution(
    label: &str,
    distribution: &[(String, BTreeMap<IdentityPreset, u32>)],
) {
    println!("  {label}");
    for (league_name, counts) in distribution {
        let line = counts
            .iter()
            .filter(|(_, count)| **count > 0)
            .map(|(preset, count)| format!("{} {count}", preset.label()))
            .collect::<Vec<_>>()
            .join(" · ");
        let largest = counts.values().copied().max().unwrap_or(0);
        println!("    {league_name}: {line} (max {largest}/20)");
    }
}

fn compact_economy_row(report: &SeasonEconomyReport) -> String {
    let flags = red_flag_count(report);
    format!(
        "{:<8} {:>4}  {:>5.2}  {:>4}  {:>4}  {:>5.1}  {:>7}  {:>7}  {:>7}  {:>6.2}  {:>7.2}  {:>10.1}%  {:>3}  {:>5.1}  {:>2}/{:<4.1}/{:<2}  {:>5}  {:>4.1}  {:>4.1}%  {:>4.1}%  {:>4.1}%  {:>2}/{:<2}/{:<2}  {:>3.0}%",
        report.season_label,
        report.transfers,
        report.transfers_per_club,
        report.paid_transfers,
        report.free_signings,
        report.listed_move_percent,
        money_compact(report.median_fee),
        money_compact(report.p90_fee),
        money_compact(report.record_fee),
        report.median_fee_value_ratio,
        report.p90_fee_value_ratio,
        report.spend_to_cash_percent,
        report.negative_clubs,
        report.wage_utilisation_percent,
        report.squad_min,
        report.squad_average,
        report.squad_max,
        flags,
        report.average_age,
        report.age_21_and_under_percent,
        report.age_22_to_29_percent,
        report.age_30_plus_percent,
        report.tier_moves_up,
        report.tier_moves_same,
        report.tier_moves_down,
        ping_pong_percent(report),
    )
}

fn red_flag_count(report: &SeasonEconomyReport) -> u32 {
    report.clubs_under_two_gks
        + report.clubs_over_four_gks
        + report.clubs_without_defenders
        + report.clubs_without_midfielders
        + report.clubs_without_forwards
        + u32::from(report.squad_min < 16)
}

fn ping_pong_percent(report: &SeasonEconomyReport) -> f64 {
    if report.transfers == 0 {
        0.0
    } else {
        100.0 * f64::from(report.ping_pong_transfers) / f64::from(report.transfers)
    }
}

fn money_compact(value: i64) -> String {
    if value >= 1_000_000 {
        format!("{:.1}M", value as f64 / 1_000_000.0)
    } else if value >= 1_000 {
        format!("{}K", value / 1_000)
    } else {
        value.to_string()
    }
}

fn print_economy_summary(reports: &[SeasonEconomyReport]) {
    if reports.is_empty() {
        return;
    }
    let clubs_per_season = reports.iter().map(|report| report.clubs).max().unwrap_or(0);
    let seasons = reports.len() as f64;
    let total_transfers: u32 = reports.iter().map(|report| report.transfers).sum();
    let total_paid: u32 = reports.iter().map(|report| report.paid_transfers).sum();
    let total_free: u32 = reports.iter().map(|report| report.free_signings).sum();
    let total_spend: i64 = reports.iter().map(|report| report.total_spend).sum();
    let total_listed: u32 = reports.iter().map(|report| report.listed_players).sum();
    let total_listed_moved: u32 = reports.iter().map(|report| report.listed_moved).sum();
    let total_ping_pong: u32 = reports
        .iter()
        .map(|report| report.ping_pong_transfers)
        .sum();
    let total_up: u32 = reports.iter().map(|report| report.tier_moves_up).sum();
    let total_same: u32 = reports.iter().map(|report| report.tier_moves_same).sum();
    let total_down: u32 = reports.iter().map(|report| report.tier_moves_down).sum();
    let first = reports.first().expect("checked non-empty");
    let last = reports.last().expect("checked non-empty");
    let avg_per_club_per_season = if clubs_per_season == 0 {
        0.0
    } else {
        total_transfers as f64 / (f64::from(clubs_per_season) * seasons)
    };
    let listed_percent = if total_listed == 0 {
        0.0
    } else {
        100.0 * f64::from(total_listed_moved) / f64::from(total_listed)
    };
    let ping_pong_share = if total_transfers == 0 {
        0.0
    } else {
        100.0 * f64::from(total_ping_pong) / f64::from(total_transfers)
    };
    let median_fv: Vec<f64> = reports
        .iter()
        .map(|report| report.median_fee_value_ratio)
        .collect();
    let p90_fv: Vec<f64> = reports
        .iter()
        .map(|report| report.p90_fee_value_ratio)
        .collect();
    let wage_values: Vec<f64> = reports
        .iter()
        .map(|report| report.wage_utilisation_percent)
        .collect();
    let negative_series: Vec<String> = reports
        .iter()
        .map(|report| report.negative_clubs.to_string())
        .collect();
    let record_by_season: Vec<String> = reports
        .iter()
        .map(|report| money_compact(report.record_fee))
        .collect();
    let all_time_record = reports
        .iter()
        .map(|report| report.record_fee)
        .max()
        .unwrap_or(0);

    println!();
    println!(
        "TRANSFER & ECONOMY REPORT — ACROSS {} SEASONS",
        reports.len()
    );
    println!("  Market volume");
    println!(
        "    Total transfers             {total_transfers} ({:.1} per season · {:.2} per club per season)",
        total_transfers as f64 / seasons,
        avg_per_club_per_season
    );
    println!(
        "    Paid / free-agent           {total_paid} / {total_free} ({:.1}% free)",
        if total_transfers == 0 {
            0.0
        } else {
            100.0 * f64::from(total_free) / f64::from(total_transfers)
        }
    );
    println!(
        "    Transfer-listed moved       {total_listed_moved}/{total_listed} ({listed_percent:.1}%)"
    );
    println!("  Fees, values & inflation");
    println!(
        "    Median fee by season        {}",
        reports
            .iter()
            .map(|report| money_compact(report.median_fee))
            .collect::<Vec<_>>()
            .join(" / ")
    );
    println!(
        "    P90 fee by season           {}",
        reports
            .iter()
            .map(|report| money_compact(report.p90_fee))
            .collect::<Vec<_>>()
            .join(" / ")
    );
    println!(
        "    Record fee by season        {}",
        record_by_season.join(" / ")
    );
    println!(
        "    All-time record fee         {}",
        money_compact(all_time_record)
    );
    println!(
        "    Fee/value median range      {:.2}–{:.2} (avg {:.2})",
        median_fv.iter().copied().fold(f64::MAX, f64::min),
        median_fv.iter().copied().fold(f64::MIN, f64::max),
        median_fv.iter().sum::<f64>() / seasons
    );
    println!(
        "    Fee/value p90 range         {:.2}–{:.2} (avg {:.2})",
        p90_fv.iter().copied().fold(f64::MAX, f64::min),
        p90_fv.iter().copied().fold(f64::MIN, f64::max),
        p90_fv.iter().sum::<f64>() / seasons
    );
    println!(
        "    Total spend / cash          {} / {} ({:.1}% of season-10 cash)",
        money_compact(total_spend),
        money_compact(last.total_cash),
        if last.total_cash <= 0 {
            0.0
        } else {
            100.0 * total_spend as f64 / last.total_cash as f64
        }
    );
    println!("  Financial health");
    println!(
        "    Negative clubs by season    {}",
        negative_series.join(" / ")
    );
    println!(
        "    Wage utilisation range      {:.1}%–{:.1}% (avg {:.1}%)",
        wage_values.iter().copied().fold(f64::MAX, f64::min),
        wage_values.iter().copied().fold(f64::MIN, f64::max),
        wage_values.iter().sum::<f64>() / seasons
    );
    for tier in &last.tier_balances {
        println!(
            "    Tier {} balances             min {} · median {} · max {}",
            tier.tier,
            money_compact(tier.min),
            money_compact(tier.median),
            money_compact(tier.max)
        );
    }
    println!("  Club building");
    for report in reports {
        println!(
            "    {}  facility spend {:>7} · upkeep {:>6} · staff {:>3} ({:>5}/wk) · academy {:>3} · avg senior CA {:.1}",
            report.season_label,
            money_compact(report.facility_investment),
            money_compact(report.facility_upkeep),
            report.staff_count,
            money_compact(report.staff_wage_bill),
            report.academy_players,
            report.average_senior_ability
        );
    }
    println!("  AI squad-building sanity");
    for report in reports {
        println!(
            "    {}                  squads {:>2}/{:<4.1}/{:<2} · GK<2 {} · GK>4 {} · DEF0 {} · MID0 {} · FWD0 {}",
            report.season_label,
            report.squad_min,
            report.squad_average,
            report.squad_max,
            report.clubs_under_two_gks,
            report.clubs_over_four_gks,
            report.clubs_without_defenders,
            report.clubs_without_midfielders,
            report.clubs_without_forwards
        );
    }
    println!(
        "    Age S1 -> S{}              avg {:.1} -> {:.1} · <=21 {:.1}% -> {:.1}% · 22-29 {:.1}% -> {:.1}% · 30+ {:.1}% -> {:.1}%",
        reports.len(),
        first.average_age,
        last.average_age,
        first.age_21_and_under_percent,
        last.age_21_and_under_percent,
        first.age_22_to_29_percent,
        last.age_22_to_29_percent,
        first.age_30_plus_percent,
        last.age_30_plus_percent
    );
    println!("  Movement & churn");
    println!(
        "    Tier movement               up {total_up} / same {total_same} / down {total_down}"
    );
    println!(
        "    Ping-pong churn             {total_ping_pong}/{total_transfers} ({ping_pong_share:.1}%)"
    );
    println!(
        "  Sample headline deals — final season ({})",
        last.season_label
    );
    if last.top_deals.is_empty() {
        println!("    no paid transfers were recorded");
    } else {
        for deal in last.top_deals.iter().take(5) {
            println!(
                "    {} ({}, {}, CA {}) | {} -> {} | {} fee vs {} value ({:.2}x)",
                deal.player_name,
                deal.age,
                deal.position.code(),
                deal.current_ability,
                deal.from_club_name,
                deal.to_club_name,
                money_compact(deal.fee),
                money_compact(deal.value),
                if deal.value <= 0 {
                    0.0
                } else {
                    deal.fee as f64 / deal.value as f64
                }
            );
        }
        let mut strikers = 0;
        let mut attacking_mids = 0;
        let mut midfielders = 0;
        let mut defenders = 0;
        let mut goalkeepers = 0;
        for deal in last.top_deals.iter().take(10) {
            match deal.position.group() {
                sim_core::PositionGroup::Goalkeeper => goalkeepers += 1,
                sim_core::PositionGroup::Defence => defenders += 1,
                sim_core::PositionGroup::Midfield => {
                    if deal.position == sim_core::Position::AttackingMidfielder {
                        attacking_mids += 1;
                    } else {
                        midfielders += 1;
                    }
                }
                sim_core::PositionGroup::Attack => {
                    if deal.position == sim_core::Position::Striker {
                        strikers += 1;
                    } else {
                        attacking_mids += 1;
                    }
                }
            }
        }
        println!(
            "    Top-10 mix: ST {strikers} · AM/W {attacking_mids} · CM/DM {midfielders} · DEF {defenders} · GK {goalkeepers}"
        );
        let best_defender = last
            .top_deals
            .iter()
            .find(|deal| deal.position.group() == sim_core::PositionGroup::Defence);
        let best_midfielder = last.top_deals.iter().find(|deal| {
            matches!(
                deal.position,
                sim_core::Position::CentreMidfielder
                    | sim_core::Position::DefensiveMidfielder
                    | sim_core::Position::AttackingMidfielder
            )
        });
        if let Some(deal) = best_defender {
            println!(
                "    Best defensive deal: {} ({}, {}) | {} -> {} | {} vs {} value",
                deal.player_name,
                deal.age,
                deal.position.code(),
                deal.from_club_name,
                deal.to_club_name,
                money_compact(deal.fee),
                money_compact(deal.value)
            );
        }
        if let Some(deal) = best_midfielder {
            println!(
                "    Best midfield deal: {} ({}, {}) | {} -> {} | {} vs {} value",
                deal.player_name,
                deal.age,
                deal.position.code(),
                deal.from_club_name,
                deal.to_club_name,
                money_compact(deal.fee),
                money_compact(deal.value)
            );
        }
    }

    let mut flags = Vec::new();
    if !(2.0..=6.0).contains(&avg_per_club_per_season) {
        flags.push(format!(
            "market activity {avg_per_club_per_season:.2} signings per club per season is outside 2–6"
        ));
    }
    for report in reports {
        if report.median_fee_value_ratio > 0.0
            && !(0.85..=1.35).contains(&report.median_fee_value_ratio)
            && report.paid_transfers >= 5
        {
            flags.push(format!(
                "{} median fee/value {:.2} is outside 0.85–1.35",
                report.season_label, report.median_fee_value_ratio
            ));
        }
        if ping_pong_percent(report) > 5.0 {
            flags.push(format!(
                "{} ping-pong churn {:.1}% exceeds 5%",
                report.season_label,
                ping_pong_percent(report)
            ));
        }
        if report.squad_min < 16
            || report.clubs_under_two_gks > 0
            || report.clubs_without_defenders > 0
            || report.clubs_without_midfielders > 0
            || report.clubs_without_forwards > 0
        {
            flags.push(format!(
                "{} has broken squads (min {}, GK<2 {}, DEF0 {}, MID0 {}, FWD0 {})",
                report.season_label,
                report.squad_min,
                report.clubs_under_two_gks,
                report.clubs_without_defenders,
                report.clubs_without_midfielders,
                report.clubs_without_forwards
            ));
        }
        if report.negative_clubs * 10 > report.clubs {
            flags.push(format!(
                "{} has {} clubs in negative balance ({:.0}% of the league)",
                report.season_label,
                report.negative_clubs,
                100.0 * f64::from(report.negative_clubs) / f64::from(report.clubs.max(1))
            ));
        }
        if report.clubs_over_four_gks * 10 > report.clubs {
            flags.push(format!(
                "{} has {} clubs carrying more than four goalkeepers",
                report.season_label, report.clubs_over_four_gks
            ));
        }
    }
    if flags.is_empty() {
        println!("  Sanity flags                none");
    } else {
        println!("  Sanity flags");
        for flag in flags {
            println!("    FLAG {flag}");
        }
    }
}

fn league_average_clubs(world: &World) -> (u32, u32) {
    let mut ranked: Vec<(u32, f64)> = world
        .clubs_in_league(1)
        .map(|club| {
            let players: Vec<&Player> = world.senior_players_of_club(club.id).collect();
            let average = players
                .iter()
                .map(|player| f64::from(player.hidden.current_ability))
                .sum::<f64>()
                / players.len().max(1) as f64;
            (club.id, average)
        })
        .collect();
    ranked.sort_by(|first, second| {
        first
            .1
            .partial_cmp(&second.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| first.0.cmp(&second.0))
    });
    let league_average =
        ranked.iter().map(|(_, ability)| ability).sum::<f64>() / ranked.len() as f64;
    ranked.sort_by(|first, second| {
        (first.1 - league_average)
            .abs()
            .partial_cmp(&(second.1 - league_average).abs())
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| first.0.cmp(&second.0))
    });
    let first = ranked[0].0;
    let second = ranked
        .iter()
        .find(|(club_id, _)| *club_id != first)
        .map_or(first, |(club_id, _)| *club_id);
    (first, second)
}

fn percentile(values: &mut [f64], fraction: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|first, second| {
        first
            .partial_cmp(second)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let index = ((values.len() - 1) as f64 * fraction).round() as usize;
    values[index]
}

fn run_identity_calibration(seed: u64) -> Result<(), String> {
    let world = generate_world(&WorldGenConfig {
        seed,
        ..WorldGenConfig::default()
    });
    let (club_id, opponent_id) = league_average_clubs(&world);
    let formation = sim_core::Formation::FourThreeThree;
    let opponent_tactics = Tactics::with_formation(sim_core::Formation::FourFourTwo);
    let opponent = MatchTeam::from_world(&world, opponent_id, opponent_tactics)
        .map_err(|error| error.to_string())?;
    let samples = 24usize;
    println!("OpenFootie identity axis calibration diagnostic");
    println!("  seed              {seed}");
    println!(
        "  average club      {club_id} vs opponent {opponent_id} ({samples} matches per tactic)"
    );
    println!();
    println!("  Mentality Passing  Press   | Poss%  Shots  Drib   xG    Fouls  Recov |  Poss  Press  Tempo  Risk");
    let mut all_possession = Vec::new();
    let mut all_shots = Vec::new();
    let mut all_dribbles = Vec::new();
    let mut all_fouls = Vec::new();
    let mut all_recoveries = Vec::new();
    let mut all_xg = Vec::new();
    for mentality in Mentality::ALL {
        for passing in PassingStyle::ALL {
            for pressing in Pressing::ALL {
                let tactics = Tactics::new(formation, mentality, passing, pressing);
                let team = MatchTeam::from_world(&world, club_id, tactics)
                    .map_err(|error| error.to_string())?;
                let (
                    mut possession,
                    mut shots,
                    mut dribbles,
                    mut fouls,
                    mut recoveries,
                    mut xg,
                    mut axes,
                ) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, [0.0f64; 4]);
                for index in 0..samples {
                    let match_seed = seed
                        .wrapping_add(0x9E37_79B9)
                        .wrapping_add(index as u64 * 97)
                        .wrapping_add(mentality as u64 * 1000)
                        .wrapping_add(passing as u64 * 100)
                        .wrapping_add(pressing as u64);
                    let report = simulate_match(MatchConfig::new(
                        match_seed,
                        team.clone(),
                        opponent.clone(),
                    ))
                    .map_err(|error| error.to_string())?;
                    let stats = &report.stats.home;
                    let team_possession = report.stats.home_possession_percent();
                    let raw_recoveries =
                        f64::from(stats.tackles_won) + f64::from(stats.interceptions);
                    all_possession.push(f64::from(team_possession));
                    all_shots.push(f64::from(stats.shots));
                    all_dribbles.push(f64::from(stats.dribbles));
                    all_fouls.push(f64::from(stats.fouls));
                    all_recoveries.push(raw_recoveries);
                    all_xg.push(f64::from(stats.xg));
                    possession += f64::from(team_possession);
                    shots += f64::from(stats.shots);
                    dribbles += f64::from(stats.dribbles);
                    fouls += f64::from(stats.fouls);
                    recoveries += raw_recoveries;
                    xg += f64::from(stats.xg);
                    let mapped = measure_outcome_axes(stats, team_possession);
                    for (slot, value) in axes.iter_mut().zip(mapped.values()) {
                        *slot += f64::from(value);
                    }
                }
                let divisor = samples as f64;
                println!(
                    "  {:<9} {:<7} {:<7} | {:5.1} {:6.1} {:5.1} {:5.2} {:6.1} {:6.1} | {:5.1} {:6.1} {:6.1} {:5.1}",
                    mentality.label(),
                    passing.label(),
                    pressing.label(),
                    possession / divisor,
                    shots / divisor,
                    dribbles / divisor,
                    xg / divisor,
                    fouls / divisor,
                    recoveries / divisor,
                    axes[0] / divisor,
                    axes[1] / divisor,
                    axes[2] / divisor,
                    axes[3] / divisor,
                );
            }
        }
    }
    println!();
    println!("  Observed per-match distributions (all 36 tactical combinations)");
    let mut labels = [
        ("possession %", &mut all_possession),
        ("shots", &mut all_shots),
        ("dribbles", &mut all_dribbles),
        ("fouls", &mut all_fouls),
        ("recoveries", &mut all_recoveries),
        ("xG", &mut all_xg),
    ];
    for (label, values) in &mut labels {
        let p05 = percentile(values, 0.05);
        let median = percentile(values, 0.50);
        let p95 = percentile(values, 0.95);
        println!(
            "    {:<13} p05 {:6.2} · median {:6.2} · p95 {:6.2}",
            label, p05, median, p95
        );
    }
    println!();
    println!("  Preset intent vs calibrated targets");
    for preset in sim_core::IdentityPreset::ALL {
        let tactics = preset.representative_tactics(formation);
        let intent = measure_intent_axes(tactics);
        let target = preset.axes();
        println!(
            "    {:<22} intent {:>3?}  target {:>3?}",
            preset.label(),
            intent.values(),
            target.values()
        );
    }
    println!();
    println!("calibration: OK");
    Ok(())
}

fn print_help() {
    println!("Usage: cli-soak [--seed N] [--league ID] [--seasons N] [--calibrate-identity] [--royale [--runs N]]");
    println!();
    println!("  --seed N      Deterministic season/lobby seed (default: 42)");
    println!("  --league ID   League to soak in single-season mode (default: 1)");
    println!("  --seasons N   Run an N-season headless career soak instead");
    println!("  --calibrate-identity  Print the tactical axis calibration diagnostic");
    println!("  --royale      Run the Draft Royale balance soak harness");
    println!("  --runs N      Number of Draft Royale lobbies to simulate (default: 100)");
    println!("  -h, --help    Print this help");
}
