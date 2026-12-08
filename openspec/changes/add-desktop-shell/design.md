# Design: Tauri 2 Desktop Shell

## Runtime Architecture

- `apps/desktop` embeds the production build of `apps/web` inside WebView2 (Windows) / WKWebView (macOS) / WebKitGTK (Linux).
- Tauri commands expose:
  - `feco_bootstrap_session`: reads `FECO_LAUNCH_CODE`, `FECO_CLIENT_ID`, `FECO_ISSUER_URL`, `FECO_SERVER_URL`, `FECO_APP_DATA_DIR`; exchanges launch code via `fsdk` or resumes refresh token from OS keychain; exchanges F-Eco token with VietCalendar `POST /auth/feco/exchange`.
  - `offline_sync_pull` / `offline_queue_mutation`: reads/writes SQLite database at `<FECO_APP_DATA_DIR>/<subject_hash>/cache.db`.
  - `event_history_list` / `event_history_restore`: queries local JSON snapshots recorded on each local edit (bounded to last 20 revisions per event).

## Offline Write Queue & Conflict Resolution

1. While offline, create/edit/delete/RSVP operations persist in SQLite `pending_mutations` with base `sequence` and update the local read cache immediately.
2. On reconnect, the desktop shell replays mutations in FIFO order against the hosted API.
3. If the server rejects a mutation with `409` (stale `sequence`), the UI surfaces a conflict prompt allowing the user to keep local changes, accept server state, or inspect the local version history.

## TUF-Only Updates

- `tauri.feco.conf.json` sets `{"plugins":{"updater":{"endpoints":[]}}}` and omits updater keys so the binary never phones home to a separate update server.
