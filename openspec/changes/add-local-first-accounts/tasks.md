# Implementation backlog

## Backend

- [x] B1. Open the device account and calendar transactionally, and share the existing F-Eco cache without changing its schema or account paths.
- [x] B2. Implement device CRUD, recurrence expansion and bounded revision transactions.
- [x] B3. Connect offline ICS and timetable imports, lunar lookup and reminder queries.
- [x] B4. Store linked-source credentials in the OS keychain and remove linked accounts independently.
- [x] B5. Connect read-only Google secret iCal, published Outlook and generic HTTPS feeds.
- [x] B6. Discover read-only iCloud and generic CalDAV calendars with selection.
- [x] B7. Apply staged read-only snapshots and schedule startup, manual and periodic refresh.
- [x] B8. Preserve the existing authenticated F-Eco API and cache for optional sign-in.

## Frontend

- [x] F1. Open the device calendar before authentication and retain launcher handover.
- [x] F2. Add File menu, account groups and source-aware event editor.
- [x] F3. Build Google secret iCal, iCloud, generic CalDAV and published-feed setup forms.
- [x] F4. Build account settings, calendar selection, refresh and removal.
- [x] F5. Expose read-only links, last refresh and recoverable source errors.
- [x] F6. Gate collaboration on optional F-Eco sign-in and verify local imports/reminders on desktop.

## Beta

- [ ] Add Google OAuth with desktop PKCE and account discovery.
- [ ] Enable provider-permitted external calendar writes, replay and conflict recovery.
