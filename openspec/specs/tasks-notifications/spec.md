# tasks-notifications Specification

## Purpose

Owns personal to-do items, scheduled event and task reminders, and in-app notification state. Excludes meeting invitation mail and appointment booking confirmations.

## Requirements

### Requirement: Personal tasks

The application SHALL let users create, list, edit, complete and delete personal to-do items with optional `due` and `reminder` timestamps through `/tasks` and `/tasks/{id}`.

#### Scenario: Edit and complete a task

- **WHEN** a user creates or edits a task with a due date and reminder, checks it complete and reloads the app
- **THEN** the task details and completed state persist, and deleted tasks are removed.

### Requirement: Reminder delivery

The system SHALL validate event reminder offsets as integer minutes from `0` through `40320`, deliver due event reminders via in-app notifications or queued email, invalidate pending queued email reminders when an event is edited or deleted, and emit in-app-only notifications (`Nhắc việc: <title>`) for incomplete tasks whose `reminder` timestamp becomes due, exposing notifications through `/notifications` and `/notifications/{id}/read`.

#### Scenario: Trigger a due event reminder

- **WHEN** a configured event reminder becomes due while its event still exists
- **THEN** the corresponding in-app notification or local email is produced and an in-app item from `/notifications` can be marked read via `/notifications/{id}/read`.

#### Scenario: Invalidate pending email reminder on event change

- **WHEN** an event is edited or deleted before a queued email reminder is sent
- **THEN** the pending queued reminder for that event is invalidated so stale reminder mail is not delivered.

#### Scenario: Trigger or suppress a task reminder

- **WHEN** a task's `reminder` timestamp becomes due while `done` is false
- **THEN** an in-app notification (`Nhắc việc: <title>`) is created once for that reminder timestamp, whereas completed tasks do not emit reminders.
