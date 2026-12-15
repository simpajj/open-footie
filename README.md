# OpenFootie

A CM 01/02-inspired football management game. Phase 7 adds the multi-season hook:
a snappy transfer market with one-screen contract terms, AI squad building,
transfer lists and free agents, lightweight scouting ranges, promotion and
relegation, end-of-season awards, player development, annual youth intakes, and
a dedicated transfer/economy soak report. Phase 6's live matchday remains in
place: pause/play and speed controls, full or key-highlight commentary, a
club-coloured goal banner, a 5x3 pitch-zone indicator, live possession/shots/fouls
and player ratings with stamina, plus paused or half-time tactical changes and
five substitutions. Every finished live match is archived to SQLite alongside
the career save.

## Architecture

```
.
├── crates/sim-core     Pure Rust simulation. No Tauri, no SQLite. Headless by design.
│   ├── src/world.rs          Nations, leagues, clubs, players, fixtures, JSON packs
│   ├── src/generator.rs      Three-nation / 120-club procedural world generator
│   ├── src/schedule.rs       Seeded Berger round robin, H/A alternation, verifier
│   ├── src/match_engine/     Zone-and-tick match simulation, tactics, events
│   ├── src/career.rs         Day-by-day calendar, Continue stops, transfers, rollover
│   ├── src/market.rs         Values, contract demands, economy report snapshots
│   ├── src/stats.rs          League tables, player season stats, 1.0–10.0 ratings
│   ├── src/inbox.rs          Short news items with clickable entity ids
│   └── src/bin/cli-soak.rs   `cli-soak` parallel season and career soak
├── crates/db           Bundled SQLite (rusqlite), migrations, world save/load
│   ├── src/game_store.rs     Instant career save slots + monthly auto-save
│   └── src/bin/cli_worldgen.rs   Generate and save a complete world
├── src-tauri           Thin Tauri v2 command layer + tauri-specta binding export
│   ├── src/commands.rs       Career, live matchday, squad, tactics, editor commands
│   ├── src/career_dto.rs     UI DTOs, value estimates, forms, match reports
│   └── src/live_dto.rs       Live event/player/stat snapshots for the ticker
└── ui                  Vite + React + TypeScript + Tailwind + TanStack Virtual
    └── src/screens/          Inbox, squad, profile, tactics, table, fixtures,
                              search, finances, club, match report, live match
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
  parallelised with `rayon`, or embedded in a server. `serde` covers the versioned
  world-pack format and the serialisable match-event stream, so community data
  can be imported and match highlights can cross a network boundary without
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

The first launch generates a desktop career with 120 clubs, 10,040 real players,
and a complete fixture list. The default headless world stays at 2,680 players so
soaks and CLI world generation remain compact.

## Desktop UI

The shell is deliberately dense and keyboard-first:

- **Header:** current date, club, balance, browser-style Back/Forward, and a
  prominent **Continue** button bound to `Spacebar`. Multi-day Continue runs on a
  background worker that streams a live date and stage into an understated
  Processing overlay with a cooperative **Stop** button.
- **Sidebar:** Inbox, Squad, Tactics, League Table, Fixtures, Transfers/Search,
  Club Finances, and Game Menu. The Editor badge appears only on saves that allow
  in-game edits.
- **History:** every player, club, and match name is a link. `Alt+Left` and
  `Alt+Right` walk the navigation stack instantly.
- **Squad:** sortable/filterable register with position badges, condition bars,
  morale, form, appearances, goals, average rating, value, contract, and one-click
  `START`/`BENCH` quick picks.
- **Player profile:** Technical / Mental / Physical attribute columns with crisp
  1–9 muted, 10–14 bright, 15–17 gold, and 18–20 green thresholds, season stats,
  contract data, and a persistent shortlist toggle.
- **Tactics:** vertical pitch with click-to-swap or drag-and-drop slots, a bench
  list, formation and instruction selectors, and Auto Pick XI.
- **League and fixtures:** form pills, promotion/relegation markers, division
  switching, and clickable match reports.
- **Search:** a `@tanstack/react-virtual` table over 10,040 players, filtered by
  name, position, age, value, current ability, and attribute minimums.
- **Editor:** a pencil icon on Player, Club, and League screens opens a focused
  God Mode drawer. Player edits cover bio, contract, all visible attributes,
  hidden CA/PA, consistency, injury proneness, morale, form, and condition, with
  Heal Injury, 100% Fitness, Max Morale, and Force Transfer presets. Club edits
  cover identity, finances, stadium, and colours; league edits cover name and
  reputation. Writes are validated and persisted transactionally.
- **Ironman:** the New Game screen has an **Allow In-Game Editor** toggle. A save
  created with it off permanently hides editor controls and rejects every editor
  command in Rust.
- **World packs:** New Game can start from a validated five-file pack folder with
  optional squad autofill and grouped validation errors. Game Menu exports the
  active world to a pack directory and confirms the output path.
- **Pre-match:** Continue or **Matchday · Kick Off** opens a team-sheet screen,
  not the clock. It carries crests, competition, matchday, stadium, table
  positions, last-five form, both projected XIs, a Squad & Tactics shortcut, a
  primary **Kick Off**, and a confirmed **Instant Result**.
- **Live matchday:** the live screen has Slow/Normal/Fast/Very Fast speed,
  Full/Key Highlights commentary, and Spacebar pause/play. A full-width
  commentary banner uses the possessing club's kit colours with contrast-safe
  text and pulses in the scorer's colours after a goal. Scorers and minutes sit
  under the scoreboard, the pitch zone is a compact three-zone momentum strip,
  and the Match Events feed keeps only key moments. The tabbed Touchline panel
  covers My Team, Opposition, and live tactics; substitutions can be made at any
  minute (the clock pauses automatically) with up to five changes per side.

The desktop scouting pool is generated with the same seeded club and fixture RNG.
Only the extra unattached players differ, so the match soak remains identical.

## Generate a world

The generator produces three fictional nations (Albion, Esperia, Norrland), two
20-team divisions per nation, and a 38-matchday double round robin with
seeded fixture-order shuffling and at most two consecutive home or away games
per club. It seeds
teenage wonderkids with high potential, aging cult-hero strikers, clinical
poachers, and bargain free agents.

```bash
# 120 clubs, 2,680 players, 2,280 fixtures in a self-contained SQLite save
# (the desktop shell uses a deeper 10,040-player scouting pool)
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

# Regenerate the typed frontend bindings after changing a command or DTO
cargo test -p openfootie export_bindings_is_current

# Headless match-engine season soak (no UI, no database)
cargo run -p sim-core --bin cli-soak -- --seed 42 --league 1

# Five full seasons through the real Continue calendar
cargo run --release -p sim-core --bin cli-soak -- --seasons 5

# Generate a fresh world and save it (prints the elapsed milliseconds)
cargo run -p db --bin cli-worldgen -- --seed 42 --out /tmp/world.db
```

## Match engine

Every match is simulated as 90 one-minute ticks on a 5 × 3 pitch grid. Each
minute has two possession beats; the team in possession either passes, dribbles,
or shoots. Player attributes, tactics, stamina, home advantage, and a small
"form of the day" swing decide the outcome. The engine produces goals at roughly
2.6–2.9 per game, keeps home advantage meaningful, and lets a lower-table side
upset a favourite around 15–20% of the time when it is at home.

### Tactics

- **Formations:** `4-4-2`, `4-3-3`, `3-5-2`, `4-2-3-1`.
- **Mentality:** Defensive, Balanced, Attacking, Overload. Overload deliberately
  creates end-to-end, high-event football.
- **Passing:** Short keeps the ball and lowers midfield turnover risk. Direct
  takes more risks but creates high-variance chances for fast strikers and
  high-strength target men.
- **Pressing:** Low, Normal, High. High pressing wins the ball more often, draws
  more fouls, and drains stamina along a non-linear curve.
- **Counterplay:** Attacking/Overload + High Press squeezes the ball in zones 3–5.
  Defensive/Balanced + Direct gets a counter window after winning it back, with a
  Pace/Vision check and an extra zone-skipping chance.

### Fatigue and substitutions

Stamina barely matters down to 65%. The legs start to go between 65% and 55%, and
Pace, Decisions, Marking, and Composure fall off a cliff below 55%. A fresh
substitute around minute 60–70 therefore gets a visible burst of quality against
a tired starter rather than a cosmetic stat bump.

### Shot selection by role

Shot-takers are selected by zone and role. In a typical season the split lands
near `ST 43% / WG-AM 29% / CM 19% / DEF 9%`; defender shots are tagged as set
pieces. This keeps striker scoring believable instead of letting one forward
hoover up every chance.

### Structured events, not strings

The simulation returns a `Vec<MatchEvent>` with `KickOff`, `HighlightStart`,
`Pass`, `Dribble`, `ShotOnTarget`, `ShotOffTarget`, `Save`, `Goal`, `Woodwork`,
`YellowCard`, `RedCard`, `Injury`, `Substitution`, and `FullTime` variants. Every
event carries a minute, pitch zone, team side, actor IDs, and machine-readable
stat tags such as `KeyPass`, `CounterAttack`, `SetPiece`, `BigChance`, and
`Foul`. No English commentary is generated inside the simulation maths.

`Commentary` is a separate presentation layer: give it the two team sheets and it
turns the event stream into readable lines. The same event stream can therefore
drive a text ticker, a 2D view, a stats database, or a translated UI.

### Live matches

`MatchSession` advances one minute at a time. A paused session accepts
`apply_tactics` and `substitute` calls and then resumes from the same seeded RNG,
so pausing never changes the eventual event stream. `simulate_match` is the
fire-and-forget wrapper used by the soak.

`MatchSession::player_states` exposes live stamina, cards, and pitch status
without consuming RNG. It is a read-only snapshot, which is what lets the UI poll
the ticker and ratings while the match maths stays deterministic.

`Game::advance_to_matchday` commits the matchday's background fixtures but leaves
the user's fixture open for `live_match_setup`. A live report with no
interventions commits to exactly the same result, table, and player stats as the
instant `advance_day` path. The final snapshot is written to
`live_match_reports`, and the career is auto-saved.

### Season soak

`season_soak` pulls the fixtures for one league, builds a team sheet per club,
runs all 380 matches through `rayon`, and aggregates goals, results, cards, the
top scorers, the table spread, positional goal and shot shares, and a controlled
tactical duel. On a modern machine the 380-match simulation is well under the
200 ms budget; the CLI prints the measured time.

```
OpenFootie match-engine season soak
  seed          42
  league        Albion Premier Division (id 1)
  season        38 matchdays, 380 matches
  avg goals     2.68 per game (1017 total)
  result        home 44.7% / draw 24.7% / away 30.5%
  top scorer    Charlie Clarke (Kingsbury City) — 25 goals
  league table  1st 76 pts / 20th 28 pts (spread 48)
  goal share    FW 65.0% / MID 29.1% / DEF 5.9%
  shot share    ST 43.6% / WG-AM 28.8% / CM 18.8% / DEF 8.8%
  tactics       Def+Direct 40.0% / draw 22.7% / Overload+HP 37.3% (competitive)
  red cards     0.058 per game (22 total)
  elapsed       13.3 ms
```

## Career loop

`Game` owns one manager's career. `advance_day()` steps whole days and stops at
the next actionable event:

- the user's matchday (the match is simulated and a roundup lands in the inbox),
- an injury to a user starter (match or training),
- a transfer bid for a user player,
- the end of a month (with a board update), or
- the start of a new season (promotion/relegation, awards, development, youth
  intake, new fixtures, and reset tables/stats).

Transfers are deliberately fast. A bid carries the fee, wage, contract length,
and squad role in one request. The selling club and player answer in one or two
days with an accept, a reject, or a single counter-offer. AI clubs transfer-list
surplus players, replace aging starters and squad gaps, bid within their cash and
reputation tier, and sign free agents. Players outside the user's division show
deterministic attribute ranges until a three-to-seven-day scouting brief lands.

On every matchday the non-user fixtures from all six leagues are simulated with
`rayon`, then results are folded back in fixture order. That updates every league
table, player appearances/goals/assists/minutes, a 1.0–10.0 average match rating,
fitness, form, and injuries. Results are deterministic for a given seed.

The inbox is deliberately small: match report, league roundup, at most one
wonderkid debut, user injuries, transfer bids, monthly board updates, and season
reviews. Every item is two or three lines and carries player, club, and match ids
so the UI can link straight to the entity.

Career saves live in `game_saves`: one validated JSON payload per slot. Reusing a
save name updates that slot, and the monthly auto-save uses its own `Autosave`
row so it never overwrites a manual save. Finished live matches also archive
their event stream, player ratings, and stats in `live_match_reports`, keyed by
fixture id.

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

## Phase 7 scope

Implemented: everything from phases 1–6, plus the multi-season hook:
- User bids and free-agent approaches resolve in one contract screen: fee,
  wage, contract length, and squad role. AI clubs answer in one or two days.
- AI clubs audit squad gaps, list surplus players, replace aging starters, bid
  within cash and reputation limits, and sign free agents.
- Transfer lists and an always-available free-agent pool.
- Lightweight scouting ranges outside the user's league, revealed by a
  three-to-seven-day brief.
- Off-season rollover with promotion/relegation, Golden Boot, Player of the
  Season, Manager of the Season, development toward potential, physical decline
  for 31+, annual youth intakes, and rare generational wonderkids.
- Age-pipeline tuning: regens arrive at 18–19 with low starting ability and high
  potential, outfield players retire from 31–36, keepers linger to 34–38, and
  unsigned veterans retire sooner. Prime-age squads stay near half the world.
- Economy tuning: tier-based broadcast floors, progressive operating costs,
  board dividends above large cash reserves, and AI transfer budgets that keep a
  payroll reserve. Tier 1 cash is capped in practice, Tier 2 debt is rare, and
  elite fees stay healthy.
- Positional value premiums and upward-move premiums keep headline deals varied
  while Tier 1 clubs poach prime Tier 2 talent. AI clubs actively release or
  transfer-list surplus bodies at the 28-player soft cap.
- Regen names use middle initials and double-barrelled surnames instead of
  numeric suffixes.
- `cli-soak --seasons N` prints a per-season transfer/economy row, an aggregate
  report, headline deals, awards, per-season match-engine calibration, and a
  Phase 7 sanity check.

Deliberately deferred: AI manager personalities, staff/scouting networks,
loans, and a full 2D match engine. The pitch indicator is a zone view over the
existing tick engine, not a ball-physics simulation.
