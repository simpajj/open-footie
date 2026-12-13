//! Headless soak runner: advance the simulation without a UI or database.
//!
//! Usage:
//!   cargo run -p sim-core --bin cli-soak -- --days 365 --seed 42

use std::process::ExitCode;

use sim_core::{run_soak, SoakOptions};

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
    let mut options = SoakOptions::default();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--days" => {
                let value = args.next().ok_or("--days needs a value")?;
                options.days = value
                    .parse()
                    .map_err(|_| format!("invalid day count: {value}"))?;
            }
            "--seed" => {
                let value = args.next().ok_or("--seed needs a value")?;
                let seed = value
                    .parse()
                    .map_err(|_| format!("invalid seed: {value}"))?;
                options.seed = Some(seed);
            }
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    let report = run_soak(options);
    let status = &report.final_status;

    println!("OpenFootie headless soak");
    println!("  seed          {}", status.seed);
    println!("  days          {}", status.days_simulated);
    println!(
        "  date          {} ({}, {})",
        status.date,
        status.season.label(),
        status.phase.label()
    );
    println!("  clubs         {}", status.clubs);
    println!("  players       {}", status.players);
    println!("  matches       {}", status.matches_played);
    println!(
        "  goals         {} ({:.2} per match)",
        status.goals_scored,
        status.goals_per_match()
    );
    println!("  elapsed       {} ms", report.elapsed.as_millis());
    println!("soak: OK");

    Ok(())
}

fn print_help() {
    println!("Usage: cli-soak [--days N] [--seed N]");
    println!();
    println!("  --days N    Simulated days to advance (default: 365)");
    println!("  --seed N    Deterministic RNG seed (default: engine default)");
    println!("  -h, --help  Print this help");
}
