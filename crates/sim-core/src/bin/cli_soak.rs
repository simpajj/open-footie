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

use sim_core::{generate_world, season_soak, WorldGenConfig};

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
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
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

fn print_help() {
    println!("Usage: cli-soak [--seed N] [--league ID]");
    println!();
    println!("  --seed N      Deterministic season seed (default: 42)");
    println!("  --league ID   League to soak (default: 1)");
    println!("  -h, --help    Print this help");
}
