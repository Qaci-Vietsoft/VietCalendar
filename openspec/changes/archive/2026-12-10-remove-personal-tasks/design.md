## Context

Personal reminders previously wrote to the same notification table as event reminders.

## Decisions

- Remove routes and reminder generation together. Retain event alarm delivery and the notification inbox.
- Apply a new migration inside the existing migration transaction. Delete only legacy personal reminder messages identified by their prefix and lack of event ID, then drop the personal task table. This preserves event notifications and other inbox entries.
- Remove task fixtures and help topics from the desktop app and the demo seed.
