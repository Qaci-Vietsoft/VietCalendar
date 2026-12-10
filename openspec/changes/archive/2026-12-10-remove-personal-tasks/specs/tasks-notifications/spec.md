## MODIFIED Requirements

### Requirement: Reminder delivery
**Đợt:** MVP

The system SHALL validate event reminder offsets as integer minutes from `0` through `40320`, deliver due event reminders via in-app notifications or queued email, invalidate pending queued email reminders when an event is edited or deleted and expose notifications through `/notifications` and `/notifications/{id}/read`.

#### Scenario: Trigger a due event reminder

- **WHEN** a configured event reminder becomes due while its event still exists
- **THEN** the corresponding in-app notification or local email is produced and an in-app item from `/notifications` can be marked read via `/notifications/{id}/read`.

#### Scenario: Invalidate pending email reminder on event change

- **WHEN** an event is edited or deleted before a queued email reminder is sent
- **THEN** the pending queued reminder for that event is invalidated so stale reminder mail is not delivered.

## REMOVED Requirements

### Requirement: Personal tasks
**Đợt:** MVP

**Reason**: VietNotion owns personal task management.

**Migration**: Remove the personal task API, stored task records and their generated notifications. Event reminders and the notification inbox remain available.
