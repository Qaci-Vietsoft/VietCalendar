# invitations-rsvp Specification

## Purpose

Owns meeting invitation delivery, attendee access boundaries, RSVP responses and alternative-time proposals for organization colleagues and external guests. Excludes calendar sharing ACLs and public appointment booking flows.

## Requirements

### Requirement: Invitation delivery
**Đợt:** MVP

Organizers SHALL be able to invite colleagues and external addresses and send invitation, update and cancellation mail, while guest-list additions or removals on recurring series SHALL be rejected on single-occurrence edits (`scope=this`).

#### Scenario: Send and change an invitation

- **WHEN** an organizer saves a meeting with guests and later updates or cancels it
- **THEN** local mail records the lifecycle, with iCalendar attachments for meeting interchange.

#### Scenario: Reject guest-list changes on a single occurrence

- **WHEN** an organizer attempts to add or remove guests with `scope=this`
- **THEN** the API rejects the request with `422` and instructs changing guests for the whole series.

### Requirement: Attendee access and claim boundary
**Đợt:** MVP

Trusted directory members (organization admins or users assigned to a department or managed group in the organizer's organization) SHALL be linked automatically on invite for in-app access via `/events/{id}`, whereas untrusted or self-registered accounts SHALL receive `404` on `/events/{id}` and `/events/{id}/rsvp` until claiming the emailed `/invites/{token}` link while signed in with the matching email.

#### Scenario: Trusted member vs. self-registered account

- **WHEN** an organizer invites a trusted directory member and a self-registered account outside the trusted directory
- **THEN** the trusted member can access `/events/{id}` immediately, while the self-registered account receives `404` until opening `/invites/{token}` while signed in with the invited email.

#### Scenario: Bearer link used by a different signed-in account

- **WHEN** a user signed in with a different email submits an RSVP or proposal via `/invites/{token}`
- **THEN** the response is recorded for the invitation without linking that account for in-app `/events/{id}` access.

### Requirement: Guest responses
**Đợt:** MVP

Authorized attendees SHALL be able to accept, decline or tentatively accept the series with an optional note through `/events/{id}/rsvp`, and bearer-link holders SHALL be able to respond through `/invites/{token}/rsvp`.

#### Scenario: Answer by private link

- **WHEN** an external guest submits a valid answer from the emailed link
- **THEN** the organizer sees that guest's answer and note.

### Requirement: Alternative times
**Đợt:** Beta

Authorized attendees SHALL be able to propose a time through `/events/{id}/proposal`, and bearer-link holders SHALL be able to propose a time through `/invites/{token}/proposal`.

#### Scenario: Apply a proposed time

- **WHEN** the organizer selects a submitted proposal in the event editor and saves
- **THEN** the event moves to the proposed interval.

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

### Requirement: Hold stranger invitations for approval
**Đợt:** MVP

When an invitation originates from a sender who is neither in the recipient's organization, personal contacts, nor trusted-sender list, the server SHALL store the invitation with `approval_status = 'pending'` and MUST omit it from calendar occurrences, free/busy intervals, and reminders until the recipient approves it via `POST /invitations/{id}/approve`.

#### Scenario: Unknown sender invitation is quarantined

- **WHEN** an external user not in the recipient's org, contacts, or trusted-sender list invites the recipient
- **THEN** the invitation appears in `GET /invitations/pending` and does NOT appear in `/occurrences`, `/availability`, or reminder alarms.

#### Scenario: Recipient approves and trusts sender

- **WHEN** the recipient calls `POST /invitations/{id}/approve` with `trustSender: true`
- **THEN** the event becomes visible on the recipient's calendar and future invitations from that sender are automatically trusted.
