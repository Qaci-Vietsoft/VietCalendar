# VietCalendar Roadmap — F-Eco (VietSoft) Alignment

VietCalendar is the calendar application in the **VietSoft** productivity suite, distributed to desktop users through the **F-Eco** ecosystem (F-Store and F-Launcher) with companion web hosting for staging and production.

This roadmap replaces the earlier standalone public-MVP plan. See:
- [F-Eco Alignment & Gap Analysis](f-eco-alignment.md) — requirement-by-requirement status against the VietSoft specification.
- [ADR 0001: F-Eco Desktop Architecture](adr/0001-f-eco-desktop-architecture.md) — Tauri 2 desktop shell + hosted Rust/PostgreSQL server + F-Eco SSO & TUF packaging.

---

## Baseline (Already Implemented)

VietCalendar currently ships as a Rust Axum + PostgreSQL API (`apps/api-rs`), shared TypeScript lunar/time library (`packages/shared`), and React/Vite PWA (`apps/web`), specified across 12 capabilities in `openspec/specs/`:

- Day, week, month, list (agenda), and year calendar views with timezone display and per-event timezone support.
- Timed and all-day events, RRULE recurrence with exceptions (`this` / `following` / `all`) across DST boundaries.
- Vietnamese UTC+7 lunar calendar engine (1900–2099), lunar monthly/yearly recurrence, and basic fixed/lunar holiday labels plus admin day adjustments.
- Internal invitations with Yes/No/Maybe responses, alternative-time proposals, and in-app/SMTP outbox plumbing.
- `.ics` import and export preserving recurrence and custom lunar metadata.
- Free/busy queries, common-time finder, resource/room exclusive booking, working hours, personal contacts, org directory, calendar sharing, public booking pages, and read-only PWA offline snapshots.

---

## Wave 1 — Must (F-Eco Desktop Release)

Active OpenSpec change proposals in `openspec/changes/`:

| Change ID | Scope | Target |
| --- | --- | --- |
| `add-feco-sso` | F-Eco OIDC SSO via F-SDK (launch code + PKCE), server-side token validation, pairwise `sub` → user/org mapping, webhooks (`user.revoked`, `user.deleted`), local-auth dev flag | Auth & multi-org isolation |
| `add-desktop-shell` | Tauri 2 desktop shell wrapping `apps/web`, `FECO_APP_DATA_DIR` storage, OS keychain token store, offline read/write cache & local edit history, TUF-only updates | Desktop distribution |
| `add-device-notifications` | Native OS desktop notifications (Tauri plugin + local offline alarm trigger), production SMTP TLS/Auth email reminders, and F-Eco notification integration | Reminders & alerts |
| `add-invite-approval` | Hold invitations from unknown/external senders for explicit user approval before adding to calendar | Anti-spam & trust |
| `add-birthdays-canchi` | Can Chi (Thiên Can / Địa Chi) in almanac, solar & lunar birthdays with short/leap-month rules, and 2026–2030 lunar reference verification | Vietnamese calendar |
| `add-signed-holiday-source` | Ed25519-signed yearly Vietnamese holiday and make-up working-day bundle (including Tết 2027) with signature verification | Holiday accuracy |
| `add-vietnamese-name-sort` | Vietnamese collation and given-name-first sorting for personal contacts and org directory | Vietnamese UX |
| `add-feco-integration-package` | `f-app.toml` manifest, `f-dev validate/pack/publish` workflow, code-signing checks, staging/production web hosting config | F-Eco publishing |
| `add-vietmail-bridge` | Interoperability with VietMail (invite payloads, add-to-calendar deep link, meeting response back to mail) | Suite integration |
| `add-nl-quick-create` | Vietnamese natural-language event quick-create via pluggable on-device small model / user API key / MCP (MVP→Beta) | Smart capture |

---

## Wave 2 — Should

- Inbound iMIP email RSVP (`.ics` replies from Gmail/Outlook).
- Personal contacts vCard (`.vcf`) import and export.
- Organization directory synchronization from F-Eco / org directory service.
- Subscribed external `.ics` feed URLs (read-only refresh).
- Academic timetable and exam schedule import.
- Hardening free/busy privacy controls and ≥5-person common-time finder UX on top of existing `availability` and `resources-rooms` capabilities.

---

## Beta & General Availability (Later)

- Two-way sync with Google Calendar, Apple iCloud (CalDAV), and Microsoft Outlook (Graph).
- Expanded 3-level sharing UX, public booking pages polish, and print view.
- Out-of-Office (OOO) / Focus time blocks (GA).
- AI scheduling assistant via plug-in architecture (GA).

---

## Explicitly Out of Scope (Cross-Suite Boundaries)

- **Video meetings**: VietCalendar accepts and displays any pasted meeting link; a dedicated meeting app (VietMeet) is separate.
- **Tasks**: Task management belongs to **VietNotion**; existing PoC task UI will be hidden/deprecated under the F-Eco suite profile.
- **AI execution**: AI features are strictly plug-ins (user-supplied API key, local on-device model, or MCP) with zero third-party code execution.
