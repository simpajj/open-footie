# Project Constitution: CM 01/02-Inspired Football Manager

## Core Philosophy (Fun > Realism)
- **Game first, spreadsheet second:** Every mechanic must create an interesting decision or emotional payoff. If a real-world rule adds friction without fun (e.g., complex work permits, 10-round agent haggling, tedious press conferences, granular training schedules), omit it.
- **Snappy pace:** Advancing a week should feel instantaneous. A full season should be playable in an evening.
- **Legible feedback:** Tactics, star players, and substitutions must produce *noticeable* effects on the pitch. Avoid black-box realism where nothing seems to matter.
- **Zero UI bloat:** Inspired by Championship Manager 01/02's clarity—dense, scannable data tables, high contrast, fast keyboard navigation (Spacebar to Continue, Alt+Left/Right for history), and zero sluggish animations.

## Architectural Rules
- **Inspiration:** Combine `openfootmanager` (Rust + Tauri + React/TS + SQLite + event-driven text commentary) and `open-football` (pure Rust headless simulation core, multi-core `rayon` parallelism, decoupled world data).
- **Strict Separation:**
  - `crates/sim-core`: Pure Rust simulation logic (match engine, AI, progression, scheduling). ZERO Tauri or SQLite dependencies. Must be runnable headlessly in CLI tests.
  - `crates/db`: SQLite persistence (`rusqlite` or `sqlx`), schema migrations, save/load, and the versioned five-file JSON world-pack import/export.
  - `src-tauri`: Thin Tauri v2 command layer bridging `sim-core` + `db` to the frontend. Uses `tauri-specta` so Rust types auto-generate TypeScript bindings.
  - `ui`: React + TypeScript + Tailwind CSS + TanStack Table & TanStack Virtual for high-speed data grids.
- **Testing Rule:** Keep `cargo test` green and the Tauri dev build compiling cleanly on every change.
