## 1. Tauri 2 shell scaffold (`apps/desktop`)

- [ ] 1.1 Initialize Tauri 2 workspace member `apps/desktop` loading the built `apps/web` bundle and disable built-in updater in `tauri.feco.conf.json`.
- [ ] 1.2 Integrate Rust `fsdk` for `FECO_LAUNCH_CODE` exchange, browser PKCE fallback, `FECO_LAUNCHER_URL` re-launch, and OS keychain refresh-token storage.
- [ ] 1.3 Resolve app storage under `FECO_APP_DATA_DIR` (falling back to OS app data dir in standalone dev) and wipe per-subject cache on logout.

## 2. Offline cache, write queue, and local version history

- [ ] 2.1 Implement SQLite cache in `FECO_APP_DATA_DIR` for calendars, occurrences, contacts, and signed holiday data.
- [ ] 2.2 Implement offline mutation queue with FIFO replay on reconnect and `sequence` conflict detection.
- [ ] 2.3 Record local event edit snapshots and expose history list/restore commands to `apps/web`.

## 3. Web integration and verification (`apps/web`)

- [ ] 3.1 Add desktop runtime bridge, offline sync status indicator, conflict resolution dialog, and local version history drawer.
- [ ] 3.2 Add unit and integration tests for launch-code auth, keychain storage, offline queue replay, and history restore.
