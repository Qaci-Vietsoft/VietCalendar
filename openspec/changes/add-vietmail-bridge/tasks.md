## 1. VietMail invite ingestion and reply-back (`apps/api-rs`, `apps/desktop`)

- [ ] 1.1 Add `POST /invites/import-ics` to `docs/api-contract.yaml` and implement it in `apps/api-rs` to ingest a `METHOD=REQUEST` `.ics` payload from VietMail (routing unknown senders through the approval queue).
- [ ] 1.2 Emit `text/calendar; method=REPLY` emails back to the organizer when a user responds Yes/No/Maybe to a mail-originated invitation.
- [ ] 1.3 Register `vietcalendar://` deep-link handling in `apps/desktop` (with HTTPS web fallback) so "Thêm vào VietCalendar" in VietMail opens the invitation directly.

## 2. Google/Outlook .ics compatibility (`apps/api-rs`)

- [ ] 2.1 Add Windows-to-IANA timezone alias mapping (CLDR subset including `SE Asia Standard Time`, `UTC`, `Pacific Standard Time`, `Eastern Standard Time`, etc.) to `apps/api-rs/src/ics.rs`.
- [ ] 2.2 Add fixture tests importing and re-exporting recurring events with exceptions from Google Calendar and Outlook `.ics` samples.
