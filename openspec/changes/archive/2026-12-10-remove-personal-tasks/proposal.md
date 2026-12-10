## Why

VietNotion owns personal task management. VietCalendar keeps reminders and notifications for calendar events.

## What Changes

- Remove personal to-do items, their reminders, and related desktop help and sample data.
- Retire the personal task API and drop the existing table in a new database migration.

## Capabilities

### Modified Capabilities

- `tasks-notifications`: Remove Personal tasks and retain Reminder delivery for events.

## Impact

- Desktop demo calendar and help, Rust API routing and alarm worker, OpenAPI contract, and PostgreSQL migrations.
- Existing personal task records and their generated notifications are removed when the API migrates the database.
