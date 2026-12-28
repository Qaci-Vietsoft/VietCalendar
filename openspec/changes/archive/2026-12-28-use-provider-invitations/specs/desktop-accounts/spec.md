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

#### Scenario: Undo a delete that was not sent
- **WHEN** an organizer deletes a meeting while offline and undoes it before the delete is sent
- **THEN** guests receive neither a cancellation nor a new invitation

#### Scenario: Undo an edit that was not sent
- **WHEN** an organizer undoes an edit that never left the device
- **THEN** nothing is sent to the provider and changes made there in the meantime are kept

#### Scenario: Type a guest and save
- **WHEN** the user saves an event with a valid address typed in the guest field
- **THEN** that address is saved as a guest
- **AND** an invalid address keeps the form open with a message

#### Scenario: Guests changed after the form was opened
- **WHEN** a sync brings another guest while the event form is open and the user saves another change
- **THEN** that guest stays on the meeting

### Requirement: Only the organizer changes a meeting
**Đợt:** MVP

The desktop SHALL treat the user as the organizer only when the provider says so, and MUST NOT change or cancel a meeting for others when the user is a guest or was not invited.

#### Scenario: Someone else's meeting on a shared calendar
- **WHEN** the user edits or deletes a meeting with guests on a writable shared calendar and the provider does not name them as its organizer
- **THEN** the desktop refuses it with a message and nobody is notified

#### Scenario: Event without guests on a shared calendar
- **WHEN** the user edits an event without guests on a writable shared calendar
- **THEN** the change is saved to the provider

#### Scenario: First edit after an upgrade
- **WHEN** the user edits an event that has not been refreshed since the upgrade
- **THEN** the desktop reads the provider's copy before it writes, and refuses the edit if the meeting is not the user's

### Requirement: Meeting change notifications
**Đợt:** MVP

The desktop SHALL have guests notified when the organizer changes the time, place, title, recurrence or guests of a meeting, wherever the meeting was created, and MUST preserve the attendee records the organizer did not change.

#### Scenario: Move a meeting created outside the desktop
- **WHEN** an organizer moves a Google meeting that was created in Google Calendar
- **THEN** the desktop asks Google to notify the guests and leaves the guest list intact

#### Scenario: Change only personal details
- **WHEN** an organizer changes only their reminders or calendar colour
- **THEN** the desktop does not ask the provider to notify anyone

#### Scenario: Change a whole series from its first occurrence
- **WHEN** an organizer changes this and following occurrences starting at the first one
- **THEN** the existing series is updated without a cancellation or a new invitation

#### Scenario: Change only personal details from a later occurrence on
- **WHEN** an organizer changes only reminders, the type, the meeting link or outer spaces for this and following occurrences
- **THEN** the desktop refuses it with a message, and the series is neither split nor sent to guests

#### Scenario: Move a series after a guest answered for one date
- **WHEN** an organizer moves or renames a whole Google series in which a guest answered for one date only
- **THEN** the series is updated and that date shows the new details

### Requirement: Queued meeting edits
**Đợt:** MVP

The desktop SHALL merge a queued edit into the current provider state and send only what the user changed.

#### Scenario: A guest answers before the edit is sent
- **WHEN** a guest's answer changes the provider version of a meeting with a queued edit or cancellation
- **THEN** the edit or cancellation is sent once and the answer is kept

#### Scenario: The provider refuses an edit
- **WHEN** a queued edit cannot succeed because the meeting is gone, read-only or invalid
- **THEN** edits of other events are still sent
- **AND** the user sees which event failed and can retry or discard the change

#### Scenario: A recurring change the provider cannot save
- **WHEN** the user adds a guest to one occurrence and the calendar cannot send that change
- **THEN** the desktop refuses it with a message before anything is queued

#### Scenario: Switch to a calendar without invitations
- **WHEN** the user selects a device, Apple, or subscribed calendar in the event editor
- **THEN** the guest field shows that a Google or Outlook calendar is required and retains the draft

### Requirement: Linked calendar responses
**Đợt:** MVP

The desktop SHALL use the linked provider to submit the current attendee's answer.

#### Scenario: Answer a read-only invitation
- **WHEN** an attendee chooses Yes, No, or Maybe on an invitation they cannot edit
- **THEN** the provider receives the selected reply without changes to other event fields

#### Scenario: Change the answer while one is being sent
- **WHEN** an attendee chooses another answer before the first one is confirmed
- **THEN** the last answer is sent after the first

### Requirement: Invited user's own copy
**Đợt:** MVP

The desktop SHALL let a guest remove a meeting from their own calendar and change its reminders without changing the meeting for others.

#### Scenario: Remove an invitation
- **WHEN** a guest deletes a meeting or a whole series from their calendar
- **THEN** only their copy is removed and no notification is requested

#### Scenario: Change something else
- **WHEN** a guest changes the title, time or guests, or a single occurrence of a series
- **THEN** the desktop refuses it with a message and nothing is queued

### Requirement: Email reminder availability
**Đợt:** MVP

The desktop SHALL offer new email reminders on Google calendars and on calendars of a configured VietCalendar server, and display existing email reminders on any calendar that has them.

#### Scenario: Add a reminder on a different calendar
- **WHEN** the user adds a reminder to a device, Outlook, Apple or subscribed calendar
- **THEN** the editor offers only the in-app channel and retains previously saved email reminders

## MODIFIED Requirements

### Requirement: Collaboration access
**Đợt:** MVP

The desktop SHALL enable server collaboration only for a signed-in F-Eco user with the relevant permission. Guests of a linked Google or Microsoft calendar do not need that sign-in.

#### Scenario: Signed out

- **GIVEN** no F-Eco sign-in
- **WHEN** the user creates an event
- **THEN** server invitations, rooms and booking pages are not offered and the event saves to the selected device or linked calendar.
