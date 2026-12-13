## 1. iMIP VTIMEZONE, MIME structure, and Windows TZID mapping (`crates/vietcal-core`, `apps/api-rs`)

- [x] 1.1 Emit `VTIMEZONE` for non-UTC zones and Gmail-compatible `ORGANIZER` / `ATTENDEE` (`RSVP=TRUE;PARTSTAT=NEEDS-ACTION`) + `multipart/alternative` (`text/plain` + `text/calendar`) + `application/ics` in `apps/api-rs/src/mail.rs`.
- [x] 1.2 Add Windows-to-IANA timezone alias mapping (`SE Asia Standard Time` → `Asia/Ho_Chi_Minh`, etc.) and iMIP `REQUEST`/`REPLY` parser in `crates/vietcal-core/src/ics.rs`.

## 2. Inbound iMIP `/invites/import-ics` and reply-back (`apps/api-rs`, `docs/api-contract.yaml`)

- [x] 2.1 Add `POST /invites/import-ics` to `docs/api-contract.yaml` and implement `METHOD=REPLY` status update + `METHOD=REQUEST` invitation import in `apps/api-rs/src/invitations.rs`.
- [x] 2.2 Emit `METHOD=REPLY` `.ics` email back to external organizers when a user RSVPs to an imported invitation.
- [x] 2.3 Add Gmail `.ics` fixture tests (REQUEST, REPLY ACCEPTED/DECLINED/TENTATIVE, VTIMEZONE, Windows TZID) and Mailpit/MIME verification tests.

## 3. Desktop `.ics` invitation import (`crates/vietcal-client`, `apps/desktop`)

- [x] 3.1 Add `import_invite_ics` to `vietcal-client` and support importing Gmail/Google Calendar `.ics` invitations in `apps/desktop`.
