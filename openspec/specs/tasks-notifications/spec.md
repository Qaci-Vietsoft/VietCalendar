# tasks-notifications Specification

## Purpose

Owns scheduled event reminders and in-app notification state. Excludes meeting invitation mail and appointment booking confirmations.

## Requirements

### Requirement: Reminder delivery
**Đợt:** MVP

The system SHALL validate event reminder offsets as integer minutes from `0` through `40320`, deliver due event reminders via in-app notifications or queued email, invalidate pending queued email reminders when an event is edited or deleted and expose notifications through `/notifications` and `/notifications/{id}/read`.

#### Scenario: Trigger a due event reminder

- **WHEN** a configured event reminder becomes due while its event still exists
- **THEN** the corresponding in-app notification or local email is produced and an in-app item from `/notifications` can be marked read via `/notifications/{id}/read`.

#### Scenario: Invalidate pending email reminder on event change

- **WHEN** an event is edited or deleted before a queued email reminder is sent
- **THEN** the pending queued reminder for that event is invalidated so stale reminder mail is not delivered.

### Requirement: Native desktop OS notifications
**Đợt:** MVP

When running in the native desktop client with OS notification permission granted, VietCalendar SHALL fire native OS notifications on time for due event reminders—including while the window is minimized or offline using cached upcoming occurrences—and focus the corresponding event when clicked.

#### Scenario: Due reminder fires native OS notification offline

- **WHEN** a cached event reminder becomes due while the desktop app is minimized or offline
- **THEN** the desktop client displays a native OS notification with the Vietnamese event title and start time, and clicking it focuses the event in VietCalendar.

### Requirement: Authenticated production email reminders
**Đợt:** MVP

The mail worker SHALL support authenticated TLS/STARTTLS SMTP delivery for reminder and invitation emails, applying bounded retries with exponential backoff and marking permanently failing outbox entries as failed instead of retrying indefinitely.

#### Scenario: Bounded retry on SMTP failure

- **WHEN** an outbox email fails delivery beyond the configured maximum attempts
- **THEN** the worker marks the outbox row failed with the last error and stops retrying it.
