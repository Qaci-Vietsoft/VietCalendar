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

- [ ] F1. Open the device calendar before authentication and retain launcher handover.
- [ ] F2. Replace account groups and the File-menu pages with the Lịch của tôi / Lịch người khác sidebar, colour checkboxes, group toggle and hover menu.
- [ ] F3. Build the + chooser, browser sign-in with calendar checklist for Google and Microsoft, the Apple flows per platform, and the Khác link field.
- [ ] F4. Add other people's calendars with search and the not-signed-in hint.
- [ ] F5. Add the unobtrusive F-Eco entry and gate collaboration on sign-in.
- [ ] F6. Remove the account settings and sync screens; verify imports and reminders on desktop.

## Backend (follow-up for the redesign)

- [ ] B9. Add Google and Microsoft OAuth (PKCE, loopback, read-only scopes), calendar listing, keychain refresh tokens and one-way pull; needs the owner's app registrations.
- [ ] B10. Read macOS system calendars through EventKit.

## Beta

- [ ] Enable provider-permitted external calendar writes, replay and conflict recovery.
