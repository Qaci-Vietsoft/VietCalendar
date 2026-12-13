## MODIFIED Requirements

### Requirement: Native Rust + egui desktop launch, UI v2 parity, and credential storage
**Đợt:** MVP

The native Rust egui/eframe app SHALL support Windows, macOS and Linux, preserve UI v2 views and Vietnamese fonts, and open a device calendar without credentials. F-SDK authentication SHALL use FECO_LAUNCH_CODE or user-initiated browser PKCE. Refresh tokens MUST stay in the OS keychain. SQLite data SHALL respect FECO_APP_DATA_DIR. Updates SHALL use F-Launcher TUF exclusively.

#### Scenario: Launch from F-Launcher with launch code

- **WHEN** F-Launcher starts VietCalendar with `FECO_LAUNCH_CODE` and `FECO_APP_DATA_DIR` set
- **THEN** the `egui` desktop client exchanges the launch code via F-SDK, stores the refresh token in the OS keychain, opens the user's calendar session with Vietnamese fonts loaded, and stores cache files only under `FECO_APP_DATA_DIR`.

#### Scenario: No built-in updater

- **WHEN** the desktop binary is built for F-Eco distribution
- **THEN** the binary contains no self-update client or update endpoints and performs no out-of-band self-update checks.

### Requirement: Desktop offline mutations and local version history
**Đợt:** MVP

When running in the native desktop client without network connectivity, users SHALL be able to view cached ranges (with local recurrence expansion), commit device edits directly, queue linked event create/edit/delete mutations locally in `FECO_APP_DATA_DIR`, replay queued mutations upon reconnect with conflict detection, and inspect or restore prior local revisions of an event.

#### Scenario: Create and edit offline then reconnect

- **WHEN** a desktop user creates or edits a writable linked event while offline and later regains connectivity
- **THEN** the local cache reflects the change immediately, records a local version snapshot, and replays the queued mutation to its writable linked source on reconnect.

#### Scenario: Restore a prior local version

- **WHEN** a user opens an event's local version history in the desktop app and restores an earlier snapshot
- **THEN** the event fields revert to the selected snapshot and a new revision entry is recorded.
