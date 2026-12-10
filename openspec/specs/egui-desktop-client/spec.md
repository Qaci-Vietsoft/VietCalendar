# egui-desktop-client Specification

## Purpose

Defines the native calendar client, secure sign-in from F-Launcher or the system browser, and local calendar access, edits and revision history while offline.

## Requirements

### Requirement: Native Rust + egui desktop launch, UI v2 parity, and credential storage
**Đợt:** MVP

The desktop application SHALL run as a native Rust + `egui`/`eframe` binary for Windows and macOS (with Linux support), reproduce the UI v2 calendar views and Vietnamese typography, authenticate through F-SDK using `FECO_LAUNCH_CODE` (or browser PKCE fallback), store refresh tokens exclusively in the OS secure credential store, store its SQLite calendar cache in `FECO_APP_DATA_DIR` when set, and contain no built-in self-updater so updates occur solely via F-Launcher TUF.

#### Scenario: Launch from F-Launcher with launch code

- **WHEN** F-Launcher starts VietCalendar with `FECO_LAUNCH_CODE` and `FECO_APP_DATA_DIR` set
- **THEN** the `egui` desktop client exchanges the launch code via F-SDK, stores the refresh token in the OS keychain, opens the user's calendar session with Vietnamese fonts loaded, and stores cache files only under `FECO_APP_DATA_DIR`.

#### Scenario: No built-in updater

- **WHEN** the desktop binary is built for F-Eco distribution
- **THEN** the binary contains no self-update client or update endpoints and performs no out-of-band self-update checks.

### Requirement: Desktop offline mutations and local version history
**Đợt:** MVP

When running in the native desktop client without network connectivity, users SHALL be able to view cached ranges (with local recurrence expansion), queue event create/edit/delete mutations locally in `FECO_APP_DATA_DIR`, replay queued mutations upon reconnect with conflict detection, and inspect or restore prior local revisions of an event.

#### Scenario: Create and edit offline then reconnect

- **WHEN** a desktop user creates or edits an event while offline and later regains connectivity
- **THEN** the local cache reflects the change immediately, records a local version snapshot, and replays the queued mutation to the server on reconnect.

#### Scenario: Restore a prior local version

- **WHEN** a user opens an event's local version history in the desktop app and restores an earlier snapshot
- **THEN** the event fields revert to the selected snapshot and a new revision entry is recorded.
