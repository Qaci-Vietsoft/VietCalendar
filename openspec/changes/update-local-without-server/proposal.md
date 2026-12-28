# Change: Run the released desktop app without a VietCalendar server

## Why

The owner stops using the hosted server. The same functions must work from the user's own machine, with as few visible changes as possible.

## What Changes

- The released app has no built-in server address. Server features appear only when an address is configured by environment variable or by a non-default saved setting. The address of the retired test server counts as not configured.
- The existing Danh bạ screen is reachable again and keeps contacts in the local database.
- Solar and lunar birthdays of those contacts show on the calendar, with the same rules and titles as the server.
- A small working-hours setting (days, start, end) with a quiet shade in Day and Week view; the app's own free-time suggestions respect it.
- The keep-alive workflow and the server deploy job are removed; the README describes only what the app does.

## Capabilities

- `desktop-accounts`: server address, offline behaviour, working hours.
- `contacts-directory`: local contacts, birthdays, guest autocomplete.

## Impact

- `apps/desktop`, `crates/vietcal-store` (one additive `contact` table), `crates/vietcal-core` (birthday rules shared with the API).
- `apps/api-rs` uses the shared birthday rules. No `/api/v1` change; the server and Docker Compose stay in the repository.
- `.github/workflows`, `README.md`, `deploy/test/README.md`.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab VietCalendar: row 22 (Desktop UI / egui client). The row numbers for contacts and working hours were not available and need to be confirmed by the PIC.
- WBS (`WBS & Gantt`): 7.7 (Desktop client).

## Non-Goals

- No replacement for server-only features: V-Eco sign-in, server calendars, sharing, server invitations and email sent by the server.
- Guests, replies and email reminders through Google or Microsoft accounts (a separate change).
- No migration of data that exists only on the server, and no deletion of local caches or unsent edits.
- No search box on the Danh bạ screen (it never had one) and no version bump or release.
