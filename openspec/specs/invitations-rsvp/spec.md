# invitations-rsvp Specification

## Purpose

Meeting invitations and responses for colleagues and external guests.

## Requirements

### Requirement: Invitation delivery

Organizers SHALL be able to invite colleagues and external addresses and send invitation, update and cancellation mail.

#### Scenario: Send and change an invitation

- **WHEN** an organizer saves a meeting with guests and later updates or cancels it
- **THEN** local mail records the lifecycle, with iCalendar attachments for meeting interchange.

### Requirement: Guest responses

Guests SHALL be able to accept, decline or tentatively accept the series with an optional note through `/events/{id}/rsvp` or `/invites/{token}/rsvp`.

#### Scenario: Answer by private link

- **WHEN** an external guest submits a valid answer from the emailed link
- **THEN** the organizer sees that guest's answer and note.

### Requirement: Alternative times

Guests SHALL be able to propose a time through `/events/{id}/proposal` or `/invites/{token}/proposal`.

#### Scenario: Apply a proposed time

- **WHEN** the organizer selects a submitted proposal in the event editor and saves
- **THEN** the event moves to the proposed interval.
