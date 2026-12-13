# Implementation backlog

Each checkbox is budgeted at one working day or less after specification approval.

## Backend

- [ ] B1. Migrate the account registry and legacy cache with rollback coverage.
- [ ] B2. Implement local event CRUD, recurrence reads and revision transactions.
- [ ] B3. Connect local ICS and timetable import, lunar lookup and reminder queries.
- [ ] B4. Implement account-scoped keychain lifecycle and removal.
- [ ] B5. Implement Google OAuth, discovery and permission mapping.
- [ ] B6. Implement Google incremental pull and conditional push.
- [ ] B7. Implement CalDAV discovery, authentication and calendar selection.
- [ ] B8. Implement CalDAV pull, conditional writes and deletion handling.
- [ ] B9. Implement read-only ICS refresh and snapshot replacement.
- [ ] B10. Implement outbox replay, scheduling, backoff and cursor recovery.
- [ ] B11. Implement conflict preservation and resolution tests.
- [ ] B12. Bind the F-Eco adapter and validate account isolation on upgrade.

## Frontend

- [ ] F1. Open the device calendar before authentication and retain launcher handover.
- [ ] F2. Add File menu, account groups and source-aware event editor.
- [ ] F3. Build provider chooser and Google browser/fallback states.
- [ ] F4. Build iCloud, generic CalDAV and published-feed setup forms.
- [ ] F5. Build account settings, reconnect and guarded removal.
- [ ] F6. Expose sync state, offline queue and conflict choices.
- [ ] F7. Gate collaboration controls and verify local imports/reminders on desktop.
