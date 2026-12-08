# Change: Add Tauri 2 desktop shell with F-SDK auth, offline cache, and local version history

## Why

VietSoft applications ship as desktop apps through F-Launcher and must work offline with local version history, store user data in `FECO_APP_DATA_DIR`, keep refresh tokens in the OS keychain, and rely exclusively on F-Launcher's TUF update mechanism rather than a self-updater.

## What Changes

- Add a Tauri 2 desktop shell (`apps/desktop`) that bundles `apps/web` and communicates with the hosted VietCalendar server over HTTPS.
- Integrate the Rust F-SDK (`fsdk`) in the Tauri backend to consume `FECO_LAUNCH_CODE` (or fall back to browser PKCE loopback) and store refresh tokens in the OS secure credential store.
- Store per-user offline cache (calendars, events, contacts, holidays), a pending offline write queue with optimistic concurrency conflict handling, and local event version history inside `FECO_APP_DATA_DIR`.
- Explicitly disable the Tauri built-in updater (`plugins.updater.endpoints = []`) so all updates, rollbacks, and revocations happen through F-Launcher TUF.

## Capabilities

- **Added:** `desktop-shell`
- **Modified:** `pwa-offline`

## Impact

- `apps/desktop`: new Tauri 2 Rust crate, `tauri.conf.json`, `tauri.feco.conf.json`, F-SDK auth bridge, OS keychain adapter, local SQLite cache & version history store.
- `apps/web`: desktop bridge adapter detecting Tauri runtime, offline mutation queue indicator, and local version history viewer.
