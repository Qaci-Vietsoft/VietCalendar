# Change: Add VietMail invitation interoperability and Google/Outlook .ics compatibility

## Why

Wave 1 requires seamless handoff between VietCalendar and VietMail (sending invites into mail, adding an invitation from VietMail directly into VietCalendar, and returning RSVP/meeting updates back to VietMail), as well as reliable `.ics` import/export compatibility with Google Calendar and Microsoft Outlook.

## What Changes

- Define a VietMail interoperability contract:
  - Outbound invitation and meeting-update emails include RFC 5545 `text/calendar` (`METHOD=REQUEST` / `CANCEL` / `REPLY`) parts plus a VietCalendar deep-link (`vietcalendar://invite?token=...` for desktop).
  - Add an authenticated "Add from VietMail" endpoint (`POST /invites/import-ics`) and desktop deep-link handler so VietMail can hand an `.ics` invitation directly to VietCalendar (subject to stranger-approval rules).
  - When a user responds (Yes/No/Maybe) to an event originated from VietMail, emit a `METHOD=REPLY` `.ics` response back to the organizer's mail address so VietMail reflects the updated meeting status.
- Harden `apps/api-rs/src/ics.rs` with Windows-to-IANA timezone alias mapping (e.g., `SE Asia Standard Time` → `Asia/Ho_Chi_Minh`) and compatibility test fixtures exported from Google Calendar and Outlook.

## Capabilities

- **Modified:** `invitations-rsvp`, `calendar-events`

## Impact

- `apps/api-rs`: `POST /invites/import-ics`, outbound `METHOD=REPLY` builder in `mail.rs`, Windows TZID mapping & compatibility tests in `ics.rs`.
- `apps/desktop`: custom protocol deep-link handler (`vietcalendar://`) opening the invite directly in the `egui` desktop client.
- `docs/api-contract.yaml`: `/invites/import-ics` schema.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): rows 11 (Home — Import/Export), 14 (Invitations — Invite attendees, RSVP), and 16 (Integration — VietMail).
- WBS (`WBS & Gantt`): 7.2 (Home), 7.4 (Invitations), and 7.5 (Integration).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

No two-way Google/Outlook calendar sync and no changes to stranger invitation approval rules.
