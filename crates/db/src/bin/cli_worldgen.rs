//! Generate a complete football world and write it to a SQLite save file.
//!
//! Usage:
//!   cargo run -p db --bin cli-worldgen -- --seed 42 --out my-world.db
//!
//! Add `--json my-world.json` to export the legacy single-file JSON world, or
//! `--pack my-world-pack` to export the five-file versioned world pack.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use sim_core::{generate_world, PlayerArchetype, WorldGenConfig};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("cli-worldgen: {message}");
            eprintln!("Try `cargo run -p db --bin cli-worldgen -- --help`.");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut config = WorldGenConfig::default();
    let mut save_path = PathBuf::from("openfootie-world.db");
    let mut json_path: Option<PathBuf> = None;
    let mut pack_path: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                let value = args.next().ok_or("--seed needs a value")?;
                config.seed = value
                    .parse()
                    .map_err(|_| format!("invalid seed: {value}"))?;
            }
            "--name" => {
                config.name = args.next().ok_or("--name needs a value")?;
            }
            "--season" => {
                let value = args.next().ok_or("--season needs a value")?;
                config.season_start_year = value
                    .parse()
                    .map_err(|_| format!("invalid season year: {value}"))?;
            }
            "--out" => {
                save_path = PathBuf::from(args.next().ok_or("--out needs a value")?);
            }
            "--json" => {
                json_path = Some(PathBuf::from(args.next().ok_or("--json needs a value")?));
            }
            "--pack" => {
                pack_path = Some(PathBuf::from(args.next().ok_or("--pack needs a value")?));
            }
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    let started = Instant::now();
    let world = generate_world(&config);
    let world_id = db::write_world_file(&save_path, &world).map_err(|error| error.to_string())?;

    if let Some(path) = &json_path {
        let json = world
            .to_json_pretty()
            .map_err(|error| format!("could not export JSON: {error}"))?;
        fs::write(path, json).map_err(|error| format!("could not write {path:?}: {error}"))?;
    }

    let pack_report = if let Some(path) = &pack_path {
        Some(
            db::export_world_pack(&save_path, path)
                .map_err(|error| format!("could not export world pack: {error}"))?,
        )
    } else {
        None
    };
    let elapsed = started.elapsed();

    let free_agents = world.free_agents().count();
    let count = |archetype| {
        world
            .players
            .iter()
            .filter(|player| player.archetype == archetype)
            .count()
    };

    println!("OpenFootie world generator");
    println!("  world         {} ({})", world.name, world_id);
    println!("  seed          {}", world.seed);
    println!("  nations       {}", world.nations.len());
    println!("  leagues       {}", world.leagues.len());
    println!("  clubs         {}", world.clubs.len());
    println!(
        "  players       {} ({free_agents} free agents)",
        world.players.len()
    );
    println!("  fixtures      {}", world.fixtures.len());
    println!(
        "  stories       {} wonderkids, {} cult heroes, {} poachers",
        count(PlayerArchetype::Wonderkid),
        count(PlayerArchetype::CultHero),
        count(PlayerArchetype::Poacher)
    );
    println!("  save          {}", save_path.display());
    if let Some(path) = json_path {
        println!("  json          {}", path.display());
    }
    if let Some(report) = &pack_report {
        println!(
            "  pack          {} ({} nations, {} leagues, {} clubs, {} players)",
            report.out_dir.display(),
            report.nations,
            report.leagues,
            report.clubs,
            report.players
        );
    }
    println!("  elapsed       {} ms", elapsed.as_millis());
    println!("worldgen: OK");

    Ok(())
}

fn print_help() {
    println!("Usage: cli-worldgen [options]");
    println!();
    println!("  --seed N      Deterministic generator seed");
    println!("  --season N    Season start year (default: 2025)");
    println!("  --name NAME   World name");
    println!("  --out PATH    SQLite save file (default: openfootie-world.db)");
    println!("  --json PATH   Also export the legacy single-file JSON world");
    println!("  --pack DIR    Export the five-file versioned world pack");
    println!("  -h, --help    Print this help");
}
