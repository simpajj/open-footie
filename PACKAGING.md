# Packaging OpenFootie

## Automated Releases (GitHub Actions)

Releases are built and published by `.github/workflows/release.yml`.

### Cutting a release

Make sure the version is the same in all of:

- `ui/package.json`
- `src-tauri/tauri.conf.json`
- `Cargo.toml` (`[workspace.package] version`, inherited by `src-tauri/Cargo.toml`)

Commit the version bump, then tag and push:

```bash
git tag vX.Y.Z
git push origin vX.Y.Z
```

Pushing a `v*` tag runs the workflow on `macos-latest` targeting Apple Silicon
(`aarch64-apple-darwin`). It installs Node 22 and Rust 1.95, verifies the tag
version matches the three files above, runs `cargo test -p openfootie
export_bindings_is_current` before bundling, builds the `.dmg` and `.app.tar.gz`,
generates `SHA256SUMS.txt`, and publishes a GitHub Release with generated release
notes and the artifacts attached.

The workflow can also be run manually from the Actions tab (`workflow_dispatch`):

- Provide `tag_name` (e.g. `v0.1.0`) to run the same checks and publish a release
  for that tag; set `prerelease` to mark it as a prerelease.
- Leave `tag_name` empty for a build-only dry run. The checks and build still
  run, and the artifacts are uploaded to the workflow run without creating a
  release.

### Current platforms and signing

Releases are currently **macOS Apple Silicon only** (`.dmg` plus a `.app.tar.gz`
archive). Builds are **unsigned / ad-hoc** and require no Apple Developer
secrets. macOS Gatekeeper will quarantine the downloaded app; after copying it to
`/Applications`, clear the quarantine attribute:

```bash
xattr -dr com.apple.quarantine /Applications/OpenFootie.app
```

### Adding Windows, Linux, or Developer ID signing later

- **Windows / Linux:** `src-tauri/tauri.conf.json` currently pins bundle targets
  to `["app", "dmg"]` for macOS. Add the platform targets (for example `nsis`,
  `msi`, `deb`, `rpm`, `appimage`) or pass `--bundles`, then add a job matrix
  entry for `windows-latest` and `ubuntu-22.04` (installing the Tauri Linux
  system packages), build each platform's bundles with
  `./ui/node_modules/.bin/tauri build`, and extend the checksum and release file
  lists to include those artifacts. Keep artifact globs platform-specific so
  each job only uploads its own output.
- **Apple Developer ID signing and notarization:** add repository secrets for
  `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
  `APPLE_ID`, `APPLE_PASSWORD`, and `APPLE_TEAM_ID`, pass them to the build step,
  and remove `--no-sign` so Tauri signs and notarizes the `.app` / `.dmg`.
