# ADR 0001: F-Eco Desktop Architecture for VietCalendar

- **Status:** Superseded by [ADR 0002: Native Rust + egui Desktop Client](0002-egui-desktop-client.md)
- **Date:** 2026-12-08
- **Decision Makers:** VietCalendar Owner, VietSoft / F-Eco Architecture

> **Superseded:** On 2026-12-08, the owner decided to build the VietCalendar desktop application as a native Rust + `egui`/`eframe` client rather than a Tauri 2 WebView shell. See [ADR 0002](0002-egui-desktop-client.md) for the active desktop architecture. The shared backend (`apps/api-rs`), F-Eco SSO model, `FECO_APP_DATA_DIR` storage, and TUF-only packaging rules remain in effect and are carried forward in ADR 0002.

---

## Context

VietCalendar is part of the **VietSoft** productivity suite distributed through the **F-Eco** ecosystem (F-Store and F-Launcher). Users expect VietSoft apps to be installable **desktop applications** on Windows and macOS (with Linux support where feasible), launched from F-Launcher with single sign-on (SSO), native OS notifications, and offline usability, while also maintaining staging and production web deployments.

VietCalendar already has a working codebase:
- **Backend:** Rust Axum + PostgreSQL (`apps/api-rs`), implementing events, RRULE/lunar recurrence, invitations, rooms/resources, availability, ICS interchange, and alarms.
- **Frontend:** React + Vite TypeScript PWA (~40 UI components and 5 calendar views) + shared lunar/time package.

We must choose how VietCalendar becomes a desktop F-Eco application while minimizing rework and fitting F-Eco's security, packaging, and update model.

---

## Options Considered

### Option A (Recommended): Tauri 2 Desktop Shell around the former browser client + Hosted VietCalendar Server + Local Offline Cache

Wrap the existing React/Vite frontend in a lightweight **Tauri 2** desktop application (`apps/desktop`), talking over HTTPS to a **hosted VietCalendar Rust Axum + PostgreSQL server** (staging and production), with a local offline cache and write queue stored in `FECO_APP_DATA_DIR`.

- **Pros:**
  - Reuses 100% of the existing React/Vite UI, Vietnamese i18n, drag-and-drop interactions, and shared lunar/time modules.
  - Native Rust Tauri backend integrates directly with F-SDK (`fsdk` Rust crate), OS keychain, native OS notifications, and local SQLite storage in `FECO_APP_DATA_DIR`.
  - Follows the established F-Eco precedent for React/Vite + Tauri 2 + server-backed desktop apps.
  - Small binary footprint (~10–20 MB using OS WebView2 / WKWebView) compared to Electron.
  - Single frontend codebase serves both the F-Launcher desktop app and the hosted web build (staging/production).
- **Cons:**
  - Requires maintaining a Tauri 2 build/signing pipeline for Windows and macOS.
  - Minor platform differences between WebView2 (Windows) and WKWebView (macOS) must be tested.

### Option B: Native Rust + egui Desktop Client

Rewrite the entire calendar frontend in Rust + `egui` (matching F-Launcher's UI stack), talking to the hosted VietCalendar server.

- **Pros:**
  - Zero webview dependency; uniform look-and-feel with F-Launcher.
  - Direct Rust integration with `fsdk` and the former TypeScript library logic (ported from TS to Rust, or reusing `apps/api-rs` crates).
- **Cons:**
  - Full rewrite of ~40 React components, complex drag-and-drop time grids, accessibility, responsive layouts, and rich Vietnamese typography/IME handling.
  - Duplicates frontend effort because staging/production web hosting is also a Wave 1 requirement.
  - High schedule risk for Wave 1.

### Option C: Web App Only Listed in F-Store

Register VietCalendar as a web-only entry in F-Store without a desktop binary.

- **Pros:**
  - Zero desktop packaging, code-signing, or Tauri maintenance effort.
- **Cons:**
  - Fails the core requirement that VietSoft apps ship as desktop applications through F-Launcher.
  - No native OS keychain integration, weaker OS-level notification reliability when browser tabs are closed, and no `FECO_APP_DATA_DIR`-backed offline database or local on-device model integration.

---

## Decision

**Adopt Option A: Tauri 2 desktop shell (`apps/desktop`) wrapping the former browser client, backed by a hosted VietCalendar Rust Axum + PostgreSQL server, with local offline cache in `FECO_APP_DATA_DIR`.**

---

## Architectural Details

### 1. F-Eco SSO & Account Model

- **Desktop login flow (F-SDK / OIDC PKCE):**
  - When launched by F-Launcher, the Tauri Rust backend reads `FECO_LAUNCH_CODE`, `FECO_CLIENT_ID`, `FECO_ISSUER_URL`, `FECO_SERVER_URL`, and `FECO_APP_DATA_DIR` from the environment and uses the Rust F-SDK (`fsdk`) to exchange the one-time launch code (60s TTL) for an OIDC access token and refresh token.
  - When launched directly outside F-Launcher (or when re-consent is required), F-SDK falls back to OAuth 2.0 Authorization Code + PKCE in the system browser with loopback callback (`127.0.0.1`).
  - Refresh tokens are stored exclusively in the **OS secure credential store** (Windows Credential Manager / macOS Keychain / Linux Secret Service) — never in plaintext files or `localStorage`.
  - If the user logs out inside the app while launched from F-Launcher, the desktop backend requests a fresh launch code via `FECO_LAUNCHER_URL` + `FECO_LAUNCHER_SECRET`.
- **Web login flow (staging/production):**
  - Hosted web UI uses standard server-side OIDC Authorization Code + PKCE against F-Eco via `GET /api/v1/auth/feco/login` and `/callback`, issuing an `HttpOnly`, `Secure`, `SameSite=Lax` session cookie.
- **Server-side token validation & identity mapping:**
  - The desktop app exchanges its F-Eco access/ID token with the VietCalendar server (`POST /api/v1/auth/feco/exchange`), which verifies the token signature against F-Eco's OIDC JWKS / issuer and reads profile claims (`/v1/me`) using only declared scopes (`openid`, `offline_access`, `profile`, `email`, `locale`).
  - VietCalendar maps F-Eco's **pairwise `sub`** to `app_user.feco_subject` (unique index). Because `sub` is pairwise per app, VietCalendar never assumes `sub` is shared across other VietSoft apps.
  - First-time F-Eco users are provisioned into their own isolated personal organization (fixing the PoC single-org `demo` leak); organization membership is assigned via org invitation or future F-Eco org directory sync.
- **Webhooks:**
  - VietCalendar exposes `POST /api/v1/webhooks/feco` verifying `F-Eco-Signature` (HMAC-SHA256 with 5-minute timestamp window) and processing events idempotently:
    - `user.revoked`: invalidate all active VietCalendar sessions and tokens for `feco_subject`.
    - `user.deleted`: delete or anonymize personal user data in accordance with retention rules.
- **Local email/password accounts:**
  - In F-Eco production/staging mode (`AUTH_LOCAL_ENABLED=false`), local password registration and password login are disabled; VietCalendar never asks users for their F-Eco password.
  - Local email/password auth remains available behind `AUTH_LOCAL_ENABLED=true` for isolated local development, CI E2E tests, and offline developer demos.

### 2. Where the Server Runs

- **Hosted central server (staging & production):**
  - Calendar collaboration (invitations, RSVP, shared calendars, room conflict locking, free/busy, VietMail integration, email reminders, and webhooks) is inherently multi-user and requires a centrally hosted `apps/api-rs` + PostgreSQL deployment.
  - Running an embedded backend per desktop would break multi-user scheduling, room exclusion constraints, and external webhooks.
- **What runs locally on the desktop:**
  - Tauri 2 shell (`apps/desktop`) serving the bundled the former browser client static assets, managing F-SDK auth, OS notifications, local offline SQLite cache, pending mutation queue, local version history, and optional on-device NL quick-create model.

### 3. Device Notifications

- **Desktop (Tauri 2):** Native OS notifications via Tauri's notification plugin. The desktop shell maintains a lightweight local alarm schedule synced from upcoming occurrences so reminders still fire on time even when offline, supplemented by live server updates (SSE/WebSocket or periodic sync) for new invitations and RSVP changes.
- **Email reminders:** Production SMTP with TLS and authentication (`apps/api-rs/src/mail.rs`) for email reminders and invitation notices.
- **F-Eco integration:** Forward eligible high-priority calendar events/alerts to F-Eco's notification channel where supported by F-Eco APIs, while keeping OS notifications authoritative for time-critical meeting alarms.

### 4. Offline Mode & Local Version History

- All desktop-local state lives inside `FECO_APP_DATA_DIR` (preserved by F-Launcher across updates) and is scoped per `feco_subject` (cleared on logout/revocation).
- **Offline reads:** Synced date ranges, calendars, contacts, and holiday bundles are cached in a local SQLite database inside `FECO_APP_DATA_DIR`.
- **Offline writes:** Event create/edit/delete and RSVP actions queue locally with optimistic UI updates and replay against the hosted API on reconnect using optimistic concurrency (`sequence` / `ETag`). Conflicts prompt the user with a clear merge/overwrite choice.
- **Local version history:** Each local edit records a lightweight JSON snapshot in the local SQLite history table (bounded retention), allowing users to inspect and restore prior versions of an event offline.

### 5. Packaging with `f-app.toml` and `f-dev`

- Maintain `integrations/f-eco/f-app.toml` describing:
  - `id = "vietcalendar"`, `name = "VietCalendar"`, SemVer `version`, `license`, `privacy_policy`, `webhook`, `category = "productivity"`, `summary`, `description`, `features`, `release_notes`, `source`, `website`.
  - `[[platforms]]` entries for `windows/x64` (`VietCalendar.exe`) and `macos/arm64` (`VietCalendar.app/Contents/MacOS/VietCalendar`), plus optional `linux/x64`.
  - Minimal `[scopes]` (`profile` required, `email` required, `locale` optional) with clear Vietnamese and English `purpose` strings.
  - `[permissions]` (`network = true`, `camera = false`, `microphone = false`).
- CI validates and packs releases with `f-dev validate --manifest f-app.toml` and `f-dev pack`, bundling original `LICENSE` and `SOURCE.txt` as required for open-source repositories, and submits signed artifacts with `f-dev publish`.

### 6. Updates via TUF Only (No Own Updater)

- F-Launcher owns installation, integrity verification (TUF metadata + SHA-256), incremental rollout, rollback, and emergency revocation.
- VietCalendar **MUST NOT** ship or enable its own auto-updater. The Tauri F-Eco overlay configuration explicitly disables the Tauri updater (`plugins.updater.endpoints = []`).

### 7. Code Signing

- F-Eco review rejects unsigned binaries (`invalid_package`).
- Release CI signs:
  - **Windows:** Authenticode signing of `VietCalendar.exe` and any bundled helper binaries.
  - **macOS:** Apple Developer ID signing and notarization of `VietCalendar.app`.
- Unsigned builds are restricted strictly to local dev TUF testing.

---

## Consequences

- **Positive:** Fast path to Wave 1 desktop delivery by reusing the former browser client and `apps/api-rs`; single UI for desktop and web; clean alignment with F-Eco SSO, TUF updates, and `FECO_APP_DATA_DIR`.
- **Trade-offs:** Requires hosting and operating staging/production instances of `apps/api-rs` + PostgreSQL, maintaining OS code-signing certificates in CI, and building an offline sync/conflict layer in `apps/desktop`.
