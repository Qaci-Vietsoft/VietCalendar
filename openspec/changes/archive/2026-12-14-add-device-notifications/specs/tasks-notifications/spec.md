## ADDED Requirements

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
