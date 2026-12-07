## MODIFIED Requirements

### Requirement: Invitation delivery

Organizers SHALL be able to invite colleagues and external addresses and send invitation, update and cancellation mail via the configured transactional email transport (local Mailpit in dev or authenticated TLS SMTP/HTTP in live environments), while guest-list additions or removals on recurring series SHALL be rejected on single-occurrence edits (`scope=this`).

#### Scenario: Send and change an invitation

- **WHEN** an organizer saves a meeting with guests and later updates or cancels it
- **THEN** the configured mail transport delivers the lifecycle emails, with iCalendar attachments for meeting interchange.

#### Scenario: Reject guest-list changes on a single occurrence

- **WHEN** an organizer attempts to add or remove guests with `scope=this`
- **THEN** the API rejects the request with `422` and instructs changing guests for the whole series.
