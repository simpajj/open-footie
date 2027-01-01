# Contributing to OpenFootie

Thanks for your interest in contributing! OpenFootie is an open-source,
CM 01/02-inspired football management game built with Rust, Tauri v2, React,
TypeScript, and SQLite.

## Prerequisites

- Rust 1.95+
- Node.js 22+ and npm
- The [Tauri v2 platform prerequisites](https://v2.tauri.app/start/prerequisites/)
- Optional: the Tauri CLI (`cargo install tauri-cli --version "^2" --locked`),
  or use the npm CLI installed under `ui/node_modules/.bin/tauri`.

## Getting started

```bash
git clone https://github.com/simpajj/open-footie.git
cd open-footie
npm --prefix ui install
./ui/node_modules/.bin/tauri dev
```

Run Tauri commands from the repository root so the CLI resolves `ui/` as the
frontend directory.

## Project layout

- `crates/sim-core` — pure Rust simulation core. No Tauri or SQLite dependencies.
- `crates/db` — SQLite persistence, migrations, save storage, and world packs.
- `src-tauri` — thin Tauri v2 command layer bridging the crates to the UI.
- `ui` — React + TypeScript + Tailwind CSS desktop interface.
- `docs` — world-pack schema and other documentation.

## Checks before opening a pull request

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p openfootie export_bindings_is_current
npm --prefix ui run build
```

If you change a Tauri command or DTO, regenerate `ui/src/bindings.ts` with:

```bash
cargo test -p openfootie export_bindings_is_current
```

`cargo test --workspace` and CI run this check too. Do not edit
`ui/src/bindings.ts` by hand.

Slow full-season and soak tests are marked `#[ignore]` so they do not slow down
every push. They run nightly in `.github/workflows/nightly.yml`; run them locally
with `cargo test -p sim-core --lib -- --ignored`.

## Pull requests

- Keep changes focused and include tests for simulation or persistence changes.
- Update the README or `docs/` when behavior or commands change.
- Make sure the checks above pass and the working tree has no generated files
  or local save databases.
- By contributing, you agree that your contributions are licensed under the MIT
  License in `LICENSE`.

## Reporting security issues

Please do not open public issues for security vulnerabilities. See
`SECURITY.md` for how to report them privately.
