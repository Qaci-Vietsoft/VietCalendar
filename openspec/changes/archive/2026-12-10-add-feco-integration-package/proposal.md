# Change: Add F-Eco manifest, f-dev packaging pipeline, signing hooks, and staging/production API hosting

## Archive scope

The delta specs describe the delivered PoC. Unchecked items under deferred work or verification in `tasks.md` remain outside the current specification.

## Why

To distribute VietCalendar through F-Store and F-Launcher, the repository needs a validated `f-app.toml` manifest, reproducible `f-dev pack` / `f-dev publish` packaging with OS code-signing hooks, and separate staging and production hosting configurations for the API server.

## What Changes

- Add `integrations/f-eco/f-app.toml` manifest with VietCalendar metadata (`id`, `name`, SemVer `version`, `license`, `category = "productivity"`, `summary`, `description`, `features`, `release_notes`, `source`, `website`, `privacy_policy`, `webhook`), platform entries (`windows/x64`, `macos/arm64`), minimal scopes (`profile`, `email`, optional `locale`) with Vietnamese/English purposes, and permissions (`network = true`).
- Add reproducible packaging scripts and CI workflow hooks to run `f-dev validate`, bundle `LICENSE` and `SOURCE.txt`, sign Windows (Authenticode) and macOS (Developer ID + notarization) binaries, pack platform archives via `f-dev pack`, and publish via `f-dev publish`.
- Add staging and production deployment manifests and environment templates for the hosted Rust API (`apps/api-rs`) + PostgreSQL, with separate F-Eco OIDC client credentials, databases, and health checks.

## Capabilities

- **Added:** `feco-packaging`

## Impact

- `integrations/f-eco/`: `f-app.toml`, packaging scripts, `SOURCE.txt` generator, signing verification script.
- `.github/workflows/`: release packaging workflow for desktop artifacts and `f-dev validate` check.
- `deploy/`: staging and production environment configs and hosting documentation.
