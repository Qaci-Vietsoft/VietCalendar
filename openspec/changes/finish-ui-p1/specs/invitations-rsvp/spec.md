## ADDED Requirements

### Requirement: Send-invitation toggle and guest status badges

Event writes with guests SHALL accept an optional `sendInvites` boolean (defaulting to `true`) so organizers can save draft changes without sending mail when set to `false`, and the event detail popover SHALL display each guest's current RSVP status icon.

#### Scenario: Save draft guest change without emailing

- **WHEN** an organizer saves an event with `sendInvites: false`
- **THEN** the event and guest list are updated without enqueueing invitation or update emails.
