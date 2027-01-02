<div align="center">
  <img src="src-tauri/icons/icon.png" width="128" height="128" alt="OpenFootie icon" />
  <h1>OpenFootie</h1>
  <p>CM 01/02-inspired desktop football manager<br />Pure Rust simulation core · Tauri v2 + React shell · SQLite saves · keyboard-first UI</p>
  <p>
    <img src="https://img.shields.io/badge/platform-macOS%20Apple%20Silicon-000000?style=flat-square&logo=apple&logoColor=white" alt="Platform: macOS Apple Silicon" />
    <img src="https://img.shields.io/badge/rust-1.95%2B-000000?style=flat-square&logo=rust&logoColor=white" alt="Rust 1.95+" />
    <img src="https://img.shields.io/badge/tauri-v2-24C8D8?style=flat-square&logo=tauri&logoColor=white" alt="Tauri v2" />
    <img src="https://img.shields.io/badge/license-MIT-blue?style=flat-square" alt="License: MIT" />
  </p>
  <p>
    <a href="#features">Features</a> ·
    <a href="#download">Download</a> ·
    <a href="#keyboard-shortcuts">Shortcuts</a> ·
    <a href="#getting-started">Getting Started</a> ·
    <a href="#world-packs--world-generation">World Packs</a> ·
    <a href="#architecture">Architecture</a> ·
    <a href="#verify">Verify</a>
  </p>
</div>

---

OpenFootie is an open-source, CM 01/02-inspired football management game for the
desktop. A pure Rust simulation core powers a fast, dense Tauri v2 + React shell
with SQLite saves, a fictional procedural world, and a snappy keyboard-first
interface.

---

## Features

- **Procedural world** — three fictional nations (Albion, Esperia, Frostmark),
  six leagues, 120 clubs, a complete double round robin, and generated squads,
  staff, facilities, and youth academies.
- **Match engine** — 90 one-minute ticks on a 5 × 3 pitch-zone grid with
  formations, mentality, passing, pressing, marking, fatigue, injuries, cards,
  and structured match events separated from commentary.
- **Live matchday & pre-match** — a team-sheet pre-match screen with crests,
  competition, matchday, stadium, table positions, last-five form, projected
  XIs, a Squad & Tactics shortcut, Kick Off, and Instant Result; live matches
  add pause/play, speed controls, live stats and ratings, tactical changes, and
  substitutions.
- **Career loop** — day-by-day Continue, transfers, loans, clauses,
  pre-contracts, scouting, wishlist briefs, board chapters, club finances,
  domestic and continental cups, awards, storylines, club museum, season
  recaps, and dynamic world events.
- **In-game editor & Ironman mode** — an optional God Mode editor validated and
  persisted in Rust, while Ironman saves permanently disable it.
- **Draft Royale auto-battler** — a standalone 11v11 draft-and-battle mode with
  hero powers, eight tactical tribes, In-Form card fusion, a shared card pool,
  and a 3/1/1/0 transfer economy against seven rival managers.
- **World packs** — versioned five-file JSON world packs with validation,
  inspection, import, and export.
- **Dense, keyboard-first UI** — sortable tables, virtualised player search, a
  command palette, `Spacebar` Continue, and `Alt+Left` / `Alt+Right` history
  navigation.

---

## Download

Prebuilt macOS Apple Silicon artifacts (`.dmg` and `.app.tar.gz`) are published
on [GitHub Releases](https://github.com/simpajj/open-footie/releases). Releases
are currently macOS Apple Silicon only.

Builds are **unsigned**. If macOS blocks the app or reports it as damaged, copy
it to `/Applications` and clear the quarantine attribute:

```bash
xattr -dr com.apple.quarantine /Applications/OpenFootie.app
```

See [PACKAGING.md](PACKAGING.md) for the release process, platform notes, and
signing details.

---

## Keyboard Shortcuts

| Action | Shortcut |
| :--- | :--- |
| Continue / Pause–Play in live match | `Space` |
| Back / Forward history | `Alt+Left` / `Alt+Right` |

---

## Getting Started

### Prerequisites

- Rust 1.95+
- Node.js 22+ and npm
- The [Tauri v2 platform prerequisites](https://v2.tauri.app/start/prerequisites/)
- Optional: the Tauri CLI (needed for `cargo tauri` commands):

```bash
cargo install tauri-cli --version "^2" --locked
```

The npm CLI already installed in `ui/` can be used instead:

```bash
./ui/node_modules/.bin/tauri dev
```

Run Tauri commands from the repository root so the CLI can resolve `ui/` as the
frontend directory.

### Run locally

```bash
git clone https://github.com/simpajj/open-footie.git
cd open-footie
npm --prefix ui install
cargo tauri dev
```

If you do not have the global Tauri CLI installed, use
`./ui/node_modules/.bin/tauri dev` instead.

### Saves

On first run, SQLite is created at the platform app-data path:

- macOS: `~/Library/Application Support/work.openfootie.desktop/openfootie.sqlite3`
- Windows: `%APPDATA%\work.openfootie.desktop\openfootie.sqlite3`
- Linux: `~/.local/share/work.openfootie.desktop/openfootie.sqlite3`

The first launch generates a desktop career with 120 fictional clubs, a deep
generated scouting pool, and a complete fixture list. The desktop shell adds
extra unattached players to the base generator world, so the search screen is
large while club squads, fixtures, and match results remain seed-compatible.

---

## Desktop UI Overview

The shell is deliberately dense and keyboard-first.

### Header, Sidebar & History

- **Header:** current date, club, balance, browser-style Back/Forward, and a
  prominent **Continue** button bound to `Spacebar`. Multi-day Continue runs on a
  background worker that streams a live date and stage into an understated
  Processing overlay with a cooperative **Stop** button.
- **Sidebar:** Inbox, Squad, Tactics, League Table, Fixtures, Transfers/Search,
  Club Finances, Club Operations, Scouting, Staff, and Game Menu. The Editor
  badge appears only on saves that allow in-game edits.
- **History:** every player, club, and match name is a link. `Alt+Left` and
  `Alt+Right` walk the navigation stack instantly.

### Squad & Player Profiles

- **Squad:** sortable/filterable register with position badges, condition bars,
  morale, form, appearances, goals, average rating, value, contract, and
  one-click `START`/`BENCH` quick picks.
- **Player profile:** Technical / Mental / Physical attribute columns with crisp
  1–9 muted, 10–14 bright, 15–17 gold, and 18–20 green thresholds, season stats,
  contract data, and a persistent shortlist toggle.

### Tactics

- Vertical pitch with click-to-swap or drag-and-drop slots, a bench list,
  formation and instruction selectors, and Auto Pick XI.

### Search

- A `@tanstack/react-virtual` table over the generated player pool, filtered by
  name, position, age, value, current ability, and attribute minimums.

### Matchday

- **Pre-match:** Continue or **Matchday · Kick Off** opens a team-sheet screen,
  not the clock. It carries crests, competition, matchday, stadium, table
  positions, last-five form, both projected XIs, a Squad & Tactics shortcut, a
  primary **Kick Off**, and a confirmed **Instant Result**.
- **Live matchday:** the live screen has Slow/Normal/Fast/Very Fast speed,
  Full/Key Highlights commentary, and `Spacebar` pause/play. A full-width
  commentary banner uses the possessing club's kit colours with contrast-safe
  text and pulses in the scorer's colours after a goal. Scorers and minutes sit
  under the scoreboard, the pitch zone is a compact three-zone momentum strip,
  and the Match Events feed keeps only key moments. The tabbed Touchline panel
  covers My Team, Opposition, and live tactics; substitutions can be made at any
  minute (the clock pauses automatically) with up to five changes per side.

### Editor & Ironman

- **Editor:** a pencil icon on Player, Club, and League screens opens a focused
  God Mode drawer. Player edits cover bio, contract, all visible attributes,
  hidden CA/PA, consistency, injury proneness, morale, form, and condition, with
  Heal Injury, 100% Fitness, Max Morale, and Force Transfer presets. Club edits
  cover identity, finances, stadium, and colours; league edits cover name and
  reputation. Writes are validated and persisted transactionally.
- **Ironman:** the New Game screen has an **Allow In-Game Editor** toggle. A save
  created with it off permanently hides editor controls and rejects every editor
  command in Rust.

### World Packs

- **New Game:** start from a validated five-file pack folder with optional squad
  autofill and grouped validation errors.
- **Game Menu:** export the active world to a pack directory and confirm the
  output path.

---

## World Packs & World Generation

The generator produces three fictional nations (Albion, Esperia, Frostmark), two
20-team divisions per nation, and a 38-matchday double round robin with seeded
fixture-order shuffling and at most two consecutive home or away games per
club. It seeds teenage wonderkids with high potential, aging cult-hero strikers,
clinical poachers, and bargain free agents.

### Generate a world

```bash
# 120 clubs, 6 leagues, 3,635 players (40 free agents), 2,280 fixtures
# in a self-contained SQLite save.
cargo run -p db --bin cli-worldgen -- --seed 42 --out openfootie-world.db

# Also export the same world as a legacy single-file JSON world:
cargo run -p db --bin cli-worldgen -- --seed 42 --out openfootie-world.db \
  --json openfootie-world.json

# Or export the five-file versioned world pack:
cargo run -p db --bin cli-worldgen -- --seed 42 --out openfootie-world.db \
  --pack openfootie-world-pack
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

This is deliberately mechanical: community databases can be mapped into
`Nation`, `League`, `Club`, `Player`, and `Fixture` without touching `sim-core`
logic. See [docs/WORLD_PACK_SCHEMA.md](docs/WORLD_PACK_SCHEMA.md) for the
five-file pack format.

### World schema

Migration `0003_world_domain.sql` adds `nations`, `leagues`, `clubs`, `players`,
and `fixtures`, all keyed by `(world_id, id)`. One database can therefore hold a
library of worlds, while a save file holds exactly one. The `players` table keeps
every visible attribute plus current ability, potential, consistency, and injury
proneness, so scouting queries stay pure SQL.

---

## Architecture

```text
.
├── crates/sim-core        Pure Rust simulation. No Tauri, no SQLite. Headless by design.
│   ├── src/world.rs         Nations, leagues, clubs, players, fixtures, JSON packs
│   ├── src/generator.rs     Three-nation / 120-club procedural world generator
│   ├── src/schedule.rs      Seeded Berger round robin, H/A alternation, verifier
│   ├── src/match_engine/    Zone-and-tick match simulation, tactics, events, commentary
│   ├── src/career.rs        Day-by-day calendar, Continue stops, transfers, rollover
│   ├── src/market.rs        Values, contract terms, loans, clauses, economy snapshots
│   ├── src/finance.rs       Ledgers, sponsors, ticket pricing, prize money
│   ├── src/cup.rs           Domestic and continental cup scheduling and results
│   ├── src/stats.rs         League tables, player stats, ratings, leaders
│   ├── src/scouting.rs      Scouting assignments, ranges, reports, wishlist briefs
│   ├── src/storyline.rs     Generational storylines, icons, club museum, job offers
│   ├── src/identity.rs      Club identity, style maps, tactical presets
│   ├── src/board_chapter.rs Charters, board chapters, nation dynamics
│   ├── src/world_events.rs  Living-world managers, takeovers, and events
│   ├── src/operations.rs    Staff, facilities, academy, club operations
│   ├── src/personality.rs   Traits, captains, synergy, tactical contagion
│   ├── src/analytics.rs     Club and league analytics
│   ├── src/editor.rs        Validated in-game editor primitives
│   ├── src/inbox.rs         Short clickable news items
│   └── src/bin/cli_soak.rs  `cli-soak` parallel season and career soak
├── crates/db              Bundled SQLite (rusqlite), migrations, save storage, world packs
│   ├── src/game_store.rs    Instant career saves, monthly auto-save, deletion
│   ├── src/world_store.rs   World persistence and SQLite schema helpers
│   ├── src/live_store.rs    Live match report archive
│   ├── src/world_pack/      Five-file JSON world-pack read/write/validate
│   ├── migrations/          Forward-only schema migrations
│   └── src/bin/cli_worldgen.rs  Generate and save a complete world
├── src-tauri              Thin Tauri v2 command layer + tauri-specta binding export
│   ├── src/commands.rs      Career, live matchday, squad, tactics, transfer commands
│   ├── src/world_pack_commands.rs  Inspect, start, and export world packs
│   ├── src/editor.rs        Editor commands and validation
│   ├── src/advance.rs       Background multi-day Continue streaming
│   ├── src/*_dto.rs         Typed UI DTOs and view models
│   └── src/lib.rs           Tauri setup, IPC registration, binding export
└── ui                     Vite + React + TypeScript + Tailwind + TanStack Table/Virtual
    ├── src/screens/         Title, New Game, Inbox, Squad, Player, Tactics, League,
    │                        Fixtures, Pre-Match, Live Match, Search, Finances,
    │                        Club Operations, Analytics, Scouting, Staff, Menu
    ├── src/components/      Badges, kits, charts, command palette, modals
    ├── src/lib/             Formatting, models, commentary, history, preferences
    └── src/audio/sfx.ts     Crowd samples and synthesised match cues
```

### Data flow

```text
React component
  → ui/src/bindings.ts (generated, typed)
  → #[tauri::command] get_app_status
  → sim-core Engine + db Database
  → serde JSON
  → generated AppStatus type in React
```

### Strict separation

- `sim-core` has no Tauri or SQLite dependencies. It can be soaked in CI,
  parallelised with `rayon`, or embedded in a server. `serde` covers the
  versioned world-pack format and the serialisable match-event stream, so
  community data can be imported and match highlights can cross a network
  boundary without changing engine code.
- `db` owns the bundled SQLite build and all schema state. Migration versions
  are forward-only, applied inside a transaction, and recorded in
  `schema_history`. `PRAGMA user_version` is the fast version lookup.
- `src-tauri` is glue only: app paths, state setup, IPC commands, and TS export.
- `ui` never hand-writes IPC types. `tauri-specta` generates
  `ui/src/bindings.ts` from the Rust structs and command signatures.

### Engine notes

**Match engine.** Every match is simulated as 90 one-minute ticks on a 5 × 3
pitch grid. Each minute has two possession beats; the team in possession either
passes, dribbles, or shoots. Player attributes, tactics, stamina, home
advantage, and a small "form of the day" swing decide the outcome. The engine
produces goals at roughly 2.6–2.9 per game, keeps home advantage meaningful,
and lets a lower-table side upset a favourite around 15–20% of the time when it
is at home.

**Tactics.**

- **Formations:** `4-4-2`, `4-3-3`, `3-5-2`, `4-2-3-1`.
- **Mentality:** Defensive, Balanced, Attacking, Overload. Overload deliberately
  creates end-to-end, high-event football.
- **Passing:** Short keeps the ball and lowers midfield turnover risk. Direct
  takes more risks but creates high-variance chances for fast strikers and
  high-strength target men.
- **Pressing:** Low, Normal, High. High pressing wins the ball more often, draws
  more fouls, and drains stamina along a non-linear curve.
- **Marking:** zonal or man-marking assignments with visible trade-offs.
- **Counterplay:** Attacking/Overload + High Press squeezes the ball in zones
  3–5. Defensive/Balanced + Direct gets a counter window after winning it back,
  with a Pace/Vision check and an extra zone-skipping chance.

**Fatigue and substitutions.** Stamina barely matters down to 65%. The legs
start to go between 65% and 55%, and Pace, Decisions, Marking, and Composure
fall off a cliff below 55%. A fresh substitute around minute 60–70 therefore
gets a visible burst of quality against a tired starter rather than a cosmetic
stat bump.

**Structured events, not strings.** The simulation returns a `Vec<MatchEvent>`
with `KickOff`, `HighlightStart`, `Pass`, `Dribble`, `ShotOnTarget`,
`ShotOffTarget`, `Save`, `Goal`, `Woodwork`, `YellowCard`, `RedCard`, `Injury`,
`Substitution`, and `FullTime` variants. Every event carries a minute, pitch
zone, team side, actor IDs, and machine-readable stat tags such as `KeyPass`,
`CounterAttack`, `SetPiece`, `BigChance`, and `Foul`. No English commentary is
generated inside the simulation maths.

`Commentary` is a separate presentation layer: give it the two team sheets and
it turns the event stream into readable lines. The same event stream can
therefore drive a text ticker, a 2D view, a stats database, or a translated UI.

**Live matches & determinism.** `MatchSession` advances one minute at a time. A
paused session accepts `apply_tactics` and `substitute` calls and then resumes
from the same seeded RNG, so pausing never changes the eventual event stream.
`simulate_match` is the fire-and-forget wrapper used by the soak.
`MatchSession::player_states` exposes live stamina, cards, and pitch status
without consuming RNG; it is a read-only snapshot, which lets the UI poll the
ticker and ratings while the match maths stays deterministic.
`Game::advance_to_matchday` commits the matchday's background fixtures but
leaves the user's fixture open for `live_match_setup`. A live report with no
interventions commits to exactly the same result, table, and player stats as
the instant `advance_day` path. The final snapshot is written to
`live_match_reports`, and the career is auto-saved.

**Season soak.** `season_soak` pulls the fixtures for one league, builds a team
sheet per club, runs all 380 matches through `rayon`, and aggregates goals,
results, cards, the top scorers, the table spread, positional goal and shot
shares, and a controlled tactical duel. On a modern machine the 380-match
simulation is well under the 200 ms budget; the CLI prints the measured time.

**Career loop.** `Game` owns one manager's career. `advance_day()` steps whole
days and stops at the next actionable event:

- the user's matchday (the match is simulated and a roundup lands in the inbox),
- an injury to a user starter (match or training),
- a transfer bid for a user player,
- the end of a month (with a board update), or
- the start of a new season (promotion/relegation, awards, development, youth
  intake, new fixtures, and reset tables/stats).

Transfers are deliberately fast. A bid carries the fee, wage, contract length,
and squad role in one request. The selling club and player answer in one or two
days with an accept, a reject, or a single counter-offer. AI clubs transfer-list
surplus players, replace aging starters and squad gaps, bid within their cash
and reputation tier, and sign free agents. Players outside the user's division
show deterministic attribute ranges until a three-to-seven-day scouting brief
lands.

On every matchday the non-user fixtures from all six leagues are simulated with
`rayon`, then results are folded back in fixture order. That updates every
league table, player appearances/goals/assists/minutes, a 1.0–10.0 average match
rating, fitness, form, and injuries. Results are deterministic for a given seed.

The inbox is deliberately small: match report, league roundup, at most one
wonderkid debut, user injuries, transfer bids, monthly board updates, and season
reviews. Every item is two or three lines and carries player, club, and match
ids so the UI can link straight to the entity.

**Persistence.** Career saves live in `game_saves`: one validated JSON payload
per slot. Reusing a save name updates that slot, and the monthly auto-save uses
its own `Autosave` row so it never overwrites a manual save. Finished live
matches also archive their event stream, player ratings, and stats in
`live_match_reports`, keyed by fixture id.

---

## Verify

```bash
# Formatting and lint checks
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings

# Rust unit and integration tests across all three crates
cargo test --workspace

# Slow full-season/soak tests (also run nightly in CI)
cargo test -p sim-core --lib -- --ignored

# Verify the generated TypeScript bindings are current
cargo test -p openfootie export_bindings_is_current

# TypeScript check + production frontend build
npm --prefix ui run build

# Headless match-engine season soak (no UI, no database)
cargo run -p sim-core --bin cli-soak -- --seed 42 --league 1

# Five full seasons through the real Continue calendar
cargo run --release -p sim-core --bin cli-soak -- --seasons 5

# Generate a fresh world and save it (prints elapsed milliseconds)
cargo run -p db --bin cli-worldgen -- --seed 42 --out /tmp/world.db
```

### Typed IPC bindings

`ui/src/bindings.ts` is generated by `tauri-specta` and must not be edited by
hand. It is regenerated:

- automatically when the app starts in a debug build, and
- by the `export_bindings_is_current` Rust test, which runs as part of
  `cargo test --workspace`.

To regenerate on demand:

```bash
npm --prefix ui run bindings
```

If you add a Tauri command, register it in `specta_builder()` in
`src-tauri/src/lib.rs` and add it to the Tauri `invoke_handler` via that same
builder. The generated `commands` object and payload types update on the next
test run or debug launch.

### Database migrations

Add a new SQL file under `crates/db/migrations/` and append a `Migration` entry
to `MIGRATIONS` in `crates/db/src/lib.rs` with the next contiguous version.
Opening a database runs all pending migrations automatically. A database whose
`user_version` is newer than the compiled migration list is rejected rather than
silently downgraded.

---

## Contributing & Security

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup, checks, and pull request
guidance, including the nightly slow-test command. Please report security
issues privately according to [SECURITY.md](SECURITY.md).

## License

OpenFootie is licensed under the [MIT License](LICENSE). Dependency and asset
notices are summarized in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
