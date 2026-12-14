# Change: Add Gmail and Google Calendar iMIP invitation interoperability

## Why

MVP users invite external guests on Gmail / Google Calendar and receive Google Calendar `.ics` invitations. VietCalendar's outbound emails must follow RFC 6047 iMIP conventions (`METHOD:REQUEST`/`CANCEL`, `VTIMEZONE`, `ORGANIZER`, `ATTENDEE` with `PARTSTAT=NEEDS-ACTION;RSVP=TRUE`, and `text/calendar` MIME parts) so Gmail renders the event card and Yes/No/Maybe buttons, and VietCalendar must ingest `METHOD=REPLY` responses and `METHOD=REQUEST` `.ics` attachments from Google Calendar. VietMail-specific deep-link/bridge integration is deferred to `add-vietmail-bridge`.

## What Changes

- **Outbound Gmail-compatible iMIP (`apps/api-rs/src/mail.rs`, `crates/vietcal-core/src/ics.rs`)**:
  - Generate `BEGIN:VTIMEZONE` blocks for non-UTC `TZID` values (including `Asia/Ho_Chi_Minh`) in iMIP `REQUEST` / `CANCEL` payloads.
  - Format `ORGANIZER;CN=...:mailto:...` and `ATTENDEE;ROLE=REQ-PARTICIPANT;PARTSTAT=NEEDS-ACTION;RSVP=TRUE;CN=...:mailto:...` plus `STATUS:CONFIRMED` (or `CANCELLED`) so Gmail / Google Calendar displays RSVP buttons (Yes/No/Maybe).
  - Structure outbound MIME messages with `multipart/mixed` containing `multipart/alternative` (`text/plain` + `text/calendar; charset=utf-8; method=REQUEST`) and `application/ics` (`invite.ics`) attachment.
- **Inbound Gmail/Google Calendar iMIP `REPLY` & `REQUEST` (`apps/api-rs/src/invitations.rs`, `docs/api-contract.yaml`)**:
  - Add `POST /invites/import-ics` to ingest `METHOD=REPLY` `.ics` responses (updating `attendee.answer` and `note` for the matching `event.uid` and `ATTENDEE` email) and `METHOD=REQUEST` `.ics` invitations (creating/updating the event/invitation in the user's calendar, and emitting `METHOD=REPLY` when the user responds).
- **Google/Outlook `.ics` timezone & recurrence hardening (`crates/vietcal-core/src/ics.rs`)**:
  - Map common Windows timezone identifiers (e.g., `SE Asia Standard Time` → `Asia/Ho_Chi_Minh`) to IANA zones, parse `VTIMEZONE` blocks, and preserve `RRULE`, `EXDATE`, and `RECURRENCE-ID` on Google Calendar `.ics` fixtures.
- **Desktop `.ics` invitation import (`apps/desktop`)**:
  - Support importing `.ics` invitation/reply payloads via the existing `.ics` dialog (`POST /invites/import-ics`) and show clear feedback.

## Capabilities

- **Modified:** `invitations-rsvp`, `calendar-events`

## Impact

- `crates/vietcal-core`: `VTIMEZONE` emitter/parser, Windows-to-IANA timezone alias map, iMIP `REQUEST`/`REPLY` parser helpers.
- `apps/api-rs`: `mail.rs` iMIP MIME & `VEVENT` formatting, `POST /invites/import-ics` endpoint, outbound `METHOD=REPLY` on RSVP for external-originated invites.
- `crates/vietcal-client` & `apps/desktop`: `import_invite_ics` client method and desktop `.ics` invite/reply import support.
- `docs/api-contract.yaml`: `/invites/import-ics` endpoint and `IcsInviteImportInput` / `IcsInviteImportResult` schemas.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): rows 11 (Home — Import/Export), 14 (Invitations — Invite attendees, RSVP).
- WBS (`WBS & Gantt`): 7.2 (Home), 7.4 (Invitations).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

VietMail-specific bridge (`vietcalendar://` deep-link handoff from VietMail) is deferred to `add-vietmail-bridge`. No live Gmail OAuth/IMAP polling daemon or two-way Google Calendar API sync.
