# OpenFootie

A CM 01/02-inspired football management game. Phase 2 adds the playable world:
nations, leagues, clubs, squads, contracts, fixtures, a procedural generator, and
a self-contained SQLite save format.

## Architecture

```
.
├── crates/sim-core     Pure Rust simulation. No Tauri, no SQLite. Headless by design.
│   ├── src/world.rs          Nations, leagues, clubs, players, fixtures, JSON packs
│   ├── src/generator.rs      Three-nation / 120-club procedural world generator
│   ├── src/schedule.rs       Berger double round robin + integrity verifier
│   └── src/bin/cli_soak.rs   `cli-soak` headless soak runner
├── crates/db           Bundled SQLite (rusqlite), migrations, world save/load
│   └── src/bin/cli_worldgen.rs   Generate and save a complete world
├── src-tauri           Thin Tauri v2 command layer + tauri-specta binding export
└── ui                  Vite + React + TypeScript + Tailwind + TanStack Table/Virtual
```

Data flow:

```
React component
  → ui/src/bindings.ts (generated, typed)
  → #[tauri::command] get_app_status
  → sim-core Engine + db Database
  → serde JSON
  → generated AppStatus type in React
```

### Strict separation

- `sim-core` has no Tauri or SQLite dependencies. It can be soaked in CI,
  parallelised with `rayon`, or embedded in a server. `serde` is used only for
  the versioned world-pack format, so community data can be imported without
  changing engine code.
- `db` owns the bundled SQLite build and all schema state. Migration versions are
  forward-only, applied inside a transaction, and recorded in `schema_history`.
  `PRAGMA user_version` is the fast version lookup.
- `src-tauri` is glue only: app paths, state setup, IPC commands, and TS export.
- `ui` never hand-writes IPC types. `tauri-specta` generates
  `ui/src/bindings.ts` from the Rust structs and command signatures.

## Prerequisites

- Rust 1.95+
- Node.js 22+ and npm
- The platform prerequisites for Tauri v2
- The Tauri CLI (needed for `cargo tauri`):

```bash
cargo install tauri-cli --version "^2" --locked
```

Alternatively use the npm CLI already installed in `ui/`:

```bash
./ui/node_modules/.bin/tauri dev
```

Run Tauri commands from the repository root so the CLI can resolve `ui/` as the
frontend directory.

## Run

```bash
npm --prefix ui install
cargo tauri dev
```

On first run, SQLite is created at the platform app-data path:

- macOS: `~/Library/Application Support/work.openfootie.desktop/openfootie.sqlite3`
- Windows: `%APPDATA%\work.openfootie.desktop\openfootie.sqlite3`
- Linux: `~/.local/share/work.openfootie.desktop/openfootie.sqlite3`

The window displays the live `get_app_status` payload: engine date/season/phase,
club and player counts, match totals, and the applied database schema version.

## Generate a world

The generator produces three fictional nations (Albion, Esperia, Norrland), two
20-team divisions per nation, and a 38-matchday double round robin. It seeds
teenage wonderkids with high potential, aging cult-hero strikers, clinical
poachers, and bargain free agents.

```bash
# 120 clubs, 2,680 players, 2,280 fixtures in a self-contained SQLite save
cargo run -p db --bin cli-worldgen -- --seed 42 --out openfootie-world.db

# Also export the same world as a community world pack
cargo run -p db --bin cli-worldgen -- --seed 42 --out openfootie-world.db \
  --json openfootie-world.json
```

The end-to-end generation and save is budgeted at under one second. A test in
`crates/db` asserts this on every run.

### World-pack JSON

`World::to_json_pretty()` and `World::from_json()` use a versioned envelope:
`format_version: 1` plus one flat `world` graph. Dates are ISO-8601, colors are
`#RRGGBB`, positions and archetypes are readable snake-case names
(`striker`, `centre_back`, `free_agent_bargain`), and all cross-references are
integer ids. SQLite stores the compact position codes (`ST`, `DC`, ...) instead.
`World::validate()` checks ids, references, scales, squad-number collisions, and
`potential >= current_ability` before an import reaches the engine.

This is deliberately mechanical: real-world community databases can be mapped
into `Nation`, `League`, `Club`, `Player`, and `Fixture` without touching
`sim-core` logic.

### World schema

Migration `0003_world_domain.sql` adds `nations`, `leagues`, `clubs`, `players`,
and `fixtures`, all keyed by `(world_id, id)`. One database can therefore hold a
library of worlds, while a save file holds exactly one. The `players` table keeps
every visible attribute plus current ability, potential, consistency, and injury
proneness, so scouting queries stay pure SQL.

## Verify

```bash
# Rust unit tests across all three crates (includes migration + status tests)
cargo test --workspace

# TypeScript check + production frontend build
npm --prefix ui run build

# Headless simulation soak (no UI, no database)
cargo run -p sim-core --bin cli-soak -- --days 365 --seed 42

# Generate a fresh world and save it (prints the elapsed milliseconds)
cargo run -p db --bin cli-worldgen -- --seed 42 --out /tmp/world.db
```

## Typed IPC bindings

`ui/src/bindings.ts` is generated by `tauri-specta` and must not be edited by hand.
It is regenerated:

- automatically when the app starts in a debug build, and
- by the `export_bindings_is_current` Rust test, which runs as part of
  `cargo test --workspace`.

To regenerate on demand:

```bash
npm --prefix ui run bindings
```

If you add a command, register it in `specta_builder()` in `src-tauri/src/lib.rs`
and add it to the Tauri `invoke_handler` via that same builder. The generated
`commands` object and payload types update on the next test run or debug launch.

## Database migrations

Add a new SQL file under `crates/db/migrations/` and append a `Migration` entry to
`MIGRATIONS` in `crates/db/src/lib.rs` with the next contiguous version. Opening a
database runs all pending migrations automatically. A database whose
`user_version` is newer than the compiled migration list is rejected rather than
silently downgraded.

## Phase 2 scope

Implemented: the full world domain, CM 01/02-style attributes, contracts, morale,
form, fitness, promotion/relegation data, Berger fixture schedules, schema
migrations, SQLite save/load, JSON world packs, and the procedural generator.

Deliberately deferred: tactics, squad-driven match simulation, transfers, save/load
UI, AI managers, and playing the generated fixtures. The sidebar entries for those
areas are marked `LOCKED` rather than pretending to work.
