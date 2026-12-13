//! Headless season soak for the match engine.
//!
//! Usage:
//!   cargo run -p sim-core --bin cli-soak -- --seed 42 --league 1
//!
//! The default run simulates one complete 20-team division: 38 matchdays and
//! 380 matches, fanned out with `rayon`.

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
