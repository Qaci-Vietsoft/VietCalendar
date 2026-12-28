## ADDED Requirements

### Requirement: Linked calendar invitations
**Đợt:** MVP

The desktop SHALL use the linked Google or Microsoft calendar to manage guests and deliver meeting invitations and cancellations using the existing account authorization.

#### Scenario: Save a meeting while offline
- **WHEN** an organizer saves a Google or Microsoft event with guests while offline
- **THEN** the edit remains queued and retry uses the same operation identity

#### Scenario: Refresh an existing meeting
- **WHEN** the desktop refreshes a meeting from its provider
- **THEN** the guest list displays provider responses and refresh sends no invitations

#### Scenario: Edit a meeting without changing the guests
- **WHEN** an organizer changes ordinary details of a meeting created outside the desktop and leaves the guest list intact
- **THEN** the desktop preserves the provider attendee records and leaves existing meeting update policy to the provider

#### Scenario: Update a Google meeting created by the desktop
- **WHEN** an organizer changes shared event details of a Google meeting created by the desktop
- **THEN** the desktop requests provider notifications for the changed meeting and preserves its attendee records

#### Scenario: Switch to a calendar without invitations
- **WHEN** the user selects a device, Apple, or subscribed calendar in the event editor
- **THEN** the guest field shows that a Google or Outlook calendar is required and retains the draft

### Requirement: Linked calendar responses
**Đợt:** MVP

The desktop SHALL use the linked provider to submit the current attendee's answer.

#### Scenario: Answer a read-only invitation
- **WHEN** an attendee chooses Yes, No, or Maybe on an invitation they cannot edit
- **THEN** the provider receives the selected reply without changes to other event fields

### Requirement: Email reminder availability
**Đợt:** MVP

The desktop SHALL offer new email reminders on Google calendars and display existing email reminders on any calendar that has them.

#### Scenario: Add a reminder on a different calendar
- **WHEN** the user adds a reminder to a non-Google calendar
- **THEN** the editor offers the in-app channel and retains previously saved email reminders
