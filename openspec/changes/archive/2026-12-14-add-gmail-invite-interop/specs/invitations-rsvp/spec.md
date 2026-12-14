## ADDED Requirements

### Requirement: Gmail and Google Calendar iMIP invitation and reply interoperability
**Đợt:** MVP

VietCalendar SHALL emit RFC 6047 iMIP `METHOD=REQUEST` and `METHOD=CANCEL` messages with `VTIMEZONE`, `ORGANIZER`, `ATTENDEE` (`RSVP=TRUE;PARTSTAT=NEEDS-ACTION`), and `text/calendar` MIME parts so Gmail and Google Calendar render RSVP actions, and SHALL accept `METHOD=REPLY` and `METHOD=REQUEST` `.ics` payloads via `POST /invites/import-ics` to update attendee RSVP status or import Google Calendar invitations.

#### Scenario: Outbound invite includes iMIP REQUEST, VTIMEZONE, and RSVP attendee parameters

- **WHEN** an organizer creates or updates an event with an external Gmail guest
- **THEN** the queued email contains `text/calendar; charset=utf-8; method=REQUEST`, a `VTIMEZONE` for the event's IANA timezone, `ORGANIZER`, and `ATTENDEE;ROLE=REQ-PARTICIPANT;PARTSTAT=NEEDS-ACTION;RSVP=TRUE:mailto:<guest>`.

#### Scenario: Ingest Gmail METHOD=REPLY updates attendee status

- **WHEN** a `METHOD=REPLY` `.ics` payload from Gmail/Google Calendar with `ATTENDEE;PARTSTAT=ACCEPTED:mailto:<guest>` is submitted to `POST /invites/import-ics`
- **THEN** VietCalendar updates the matching attendee's `answer` to `yes` (or `no` for `DECLINED`, `maybe` for `TENTATIVE`).

#### Scenario: Import Google Calendar METHOD=REQUEST .ics invitation

- **WHEN** a `METHOD=REQUEST` `.ics` attachment from Google Calendar is submitted to `POST /invites/import-ics`
- **THEN** VietCalendar imports the event into the user's calendar and preserves organizer/attendee metadata.
