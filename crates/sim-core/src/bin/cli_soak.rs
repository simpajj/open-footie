//! Headless season soak for the match engine.
//!
//! Usage:
//!   cargo run -p sim-core --bin cli-soak -- --seed 42 --league 1
//!
//! The default run simulates one complete 20-team division: 38 matchdays and
//! 380 matches, fanned out with `rayon`. It prints goals, the home/draw/away
//! split, the table spread, top scorer, positional goal and shot shares, cards,
//! and a controlled Defensive+Direct vs Overload+High Press tactics check.

use std::process::ExitCode;
use std::time::Instant;

use sim_core::{generate_world, season_soak, Game, NewGameConfig, SeasonSummary, WorldGenConfig};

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
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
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
        "  red cards     {:.3} per game ({} total)",
        report.red_cards_per_match(),
        report.red_cards
    );
    println!("  yellow cards  {}", report.yellow_cards);
    println!("  elapsed       {elapsed_ms:.1} ms");
    println!("soak: OK");

    Ok(())
}

fn run_multi_season(seed: u64, seasons: u8) -> Result<(), String> {
    let started = Instant::now();
    let mut game = Game::new(NewGameConfig {
        seed,
        manager_name: "Soak Manager".to_string(),
        user_club_id: 1,
        season_start_year: 2025,
    })
    .map_err(|error| error.to_string())?;

    let mut rating_min = 10.0f64;
    let mut rating_max = 1.0f64;
    let mut ratings_seen = 0u64;
    let mut days = 0u32;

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
        .filter_map(|season| season.top_scorer.as_ref())
        .max_by_key(|scorer| scorer.goals);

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

    let elapsed = started.elapsed();
    println!("OpenFootie {seasons}-season career soak");
    println!("  seed          {seed}");
    println!("  seasons       {seasons}");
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
        Some(scorer) => println!(
            "  top scorer    {} ({}) — {} goals in one season",
            scorer.player_name, scorer.club_name, scorer.goals
        ),
        None => println!("  top scorer    none"),
    }
    println!("  ratings       {rating_min:.2}–{rating_max:.2} average (no NaN)");
    println!("  tables        all league tables valid");
    println!("  elapsed       {:.1} ms", elapsed.as_secs_f64() * 1_000.0);
    println!("soak: OK");
    Ok(())
}

fn print_help() {
    println!("Usage: cli-soak [--seed N] [--league ID] [--seasons N]");
    println!();
    println!("  --seed N      Deterministic season seed (default: 42)");
    println!("  --league ID   League to soak in single-season mode (default: 1)");
    println!("  --seasons N   Run an N-season headless career soak instead");
    println!("  -h, --help    Print this help");
}
