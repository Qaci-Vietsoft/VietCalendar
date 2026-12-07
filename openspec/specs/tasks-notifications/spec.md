# tasks-notifications Specification

## Purpose

Track personal tasks and receive scheduled event reminders.

## Requirements

### Requirement: Personal tasks

The application SHALL let users create and complete to-do items through `/tasks` and `/tasks/{id}`.

#### Scenario: Complete a task

- **WHEN** a user checks a task and reloads the app
- **THEN** the task remains completed.

### Requirement: Reminder delivery

The system SHALL schedule configured reminders for eligible events and deliver them through the selected in-app or email channels.

#### Scenario: Trigger a due reminder

- **WHEN** a configured reminder becomes due while its event still exists
- **THEN** the corresponding in-app notification or local email is produced and an in-app item can be marked read.
