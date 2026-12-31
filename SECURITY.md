# Security Policy

## Supported versions

OpenFootie is pre-1.0 and ships from `main`; security fixes are applied to the
latest release and `main`.

## Reporting a vulnerability

Please report security issues privately through GitHub's **Report a
vulnerability** flow in the repository's **Security** tab (GitHub Security
Advisories). Do not open a public issue, discussion, or pull request for a
suspected vulnerability.

Include:

- A short description of the issue and its impact.
- Steps to reproduce, or a proof of concept if available.
- Affected version, platform, and any relevant configuration.

This is a volunteer-maintained project, so responses are best-effort. We will
acknowledge valid reports, coordinate a fix and disclosure timeline, and credit
reporters unless they prefer to remain anonymous.

## Scope

OpenFootie is a local desktop application. Save files, world packs, and imported
JSON are treated as untrusted input: parsing and validation errors should fail
safely rather than panic or write outside the selected paths. The Tauri command
surface is intentionally limited to the compiled capabilities in
`src-tauri/capabilities/` and the application's own IPC commands.
