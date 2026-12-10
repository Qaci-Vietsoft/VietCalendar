## ADDED Requirements

### Requirement: VietMail invitation handoff and reply-back
**Đợt:** MVP

VietCalendar SHALL accept `METHOD=REQUEST` `.ics` payloads via `POST /invites/import-ics` (and `vietcalendar://` deep links) from VietMail, route unknown senders through invitation approval, and send a `text/calendar; method=REPLY` message back to the organizer when the user responds Yes, No, or Maybe.

#### Scenario: Add invite from VietMail and send RSVP back

- **WHEN** VietMail hands a `METHOD=REQUEST` `.ics` invitation to `POST /invites/import-ics` and the recipient responds Yes
- **THEN** VietCalendar adds the event to the recipient's calendar and queues a `METHOD=REPLY` `.ics` message to the organizer's email.
