## ADDED Requirements

### Requirement: Native Rust + egui desktop launch, UI v2 parity, and credential storage

The desktop application SHALL run as a native Rust + `egui`/`eframe` binary for Windows and macOS (with Linux support), reproduce the UI v2 calendar views and Vietnamese typography, authenticate through F-SDK using `FECO_LAUNCH_CODE` (or browser PKCE fallback), store refresh tokens exclusively in the OS secure credential store, store all local application state inside `FECO_APP_DATA_DIR`, and contain no built-in self-updater so updates occur solely via F-Launcher TUF.

#### Scenario: Launch from F-Launcher with launch code

- **WHEN** F-Launcher starts VietCalendar with `FECO_LAUNCH_CODE` and `FECO_APP_DATA_DIR` set
- **THEN** the `egui` desktop client exchanges the launch code via F-SDK, stores the refresh token in the OS keychain, opens the user's calendar session with Vietnamese fonts loaded, and stores cache files only under `FECO_APP_DATA_DIR`.

#### Scenario: No built-in updater

- **WHEN** the desktop binary is built for F-Eco distribution
- **THEN** the binary contains no self-update client or update endpoints and performs no out-of-band self-update checks.
