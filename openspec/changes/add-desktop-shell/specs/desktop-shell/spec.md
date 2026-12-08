## ADDED Requirements

### Requirement: Tauri desktop launch and credential storage

The desktop application SHALL launch via Tauri 2, authenticate through F-SDK using `FECO_LAUNCH_CODE` (or browser PKCE fallback), store refresh tokens exclusively in the OS secure credential store, store all local application state inside `FECO_APP_DATA_DIR`, and disable any built-in self-updater so updates occur solely via F-Launcher TUF.

#### Scenario: Launch from F-Launcher with launch code

- **WHEN** F-Launcher starts VietCalendar with `FECO_LAUNCH_CODE` and `FECO_APP_DATA_DIR` set
- **THEN** the desktop shell exchanges the launch code via F-SDK, stores the refresh token in the OS keychain, opens the user's calendar session, and stores cache files only under `FECO_APP_DATA_DIR`.

#### Scenario: No built-in updater

- **WHEN** the desktop binary is built for F-Eco distribution
- **THEN** the Tauri updater plugin has empty endpoints and performs no out-of-band self-update checks.
