# Original PoC delivery milestones

This historical checklist predates the native desktop client. See [the roadmap](roadmap.md) for desktop delivery and [README](../README.md) for current verification.

Start each milestone from the versioned OpenAPI contract. Frontend can use fixtures and generated types while Backend implements the same operations. Each row defines the evidence required to finish its task.

| Milestone | Owner | Deliverable and done-means |
| --- | --- | --- |
| M1 core calendar + lunar | DevOps | Workspace, Compose, DB readiness, migrations and repeatable seed. One command opens a populated local app and Mailpit. |
| M1 | Backend | Sessions, calendars, permissions, preferences and events. All three recurrence edits preserve prior history as specified; date-only spans and timezone changes pass fixture checks. |
| M1 | Backend | Local lunar conversion, leap policy, holidays, adjustment CRUD and almanac toggles. Known conversions and missing day 30 pass in both directions. |
| M1 | Frontend | Local auth, five responsive views, calendar visibility/colors, sharing, lunar labels and editor. Drag/create/move/resize and keyboard/touch equivalents persist edits in every applicable scope. |
| M1 | QA | Validate OpenAPI and run fixture-based UI/API scenarios for DST, Tết, leap month, moved exceptions, unauthorized reads and Vietnamese formatting. |
| M2 invites + free/busy | Backend | Directory lookup for invitees, RSVP, proposals, outbox/ICS, working hours, focus/absence and availability. Suggestions exclude cross-zone conflicts; Mailpit captures invitation/update/cancel. |
| M2 | Frontend | Guest editor, token invitation view, organizer responses, work windows and scheduling assistant. Two accounts can propose and agree on a replacement time. |
| M2 | QA | Exercise external guest note, repeated RSVP, adjacent intervals and busy-only privacy through search, direct API and calendar views. |
| M3 rooms + booking pages + contacts | Backend | Reservations, public schedules, private management tokens, contacts and full org directory. Simultaneous writes enforce room exclusion, host buffers and daily cap. |
| M3 | Frontend | Resource filters/calendar, contacts/groups autocomplete, host schedule editor, public mobile booking and manage views. Guest books, reschedules and cancels from the confirmation link. |
| M3 | QA | Race two room and public booking requests, fail a reschedule and verify old slot survives. Check personal contact isolation and group deduplication. |
| M4 polish/PWA | Backend | Range search, task list, alarms, notification inbox and ICS import/export. Duplicate import skips existing UIDs and changed events invalidate stale alarms. |
| M4 | Frontend | Install manifest, offline snapshots, themes, shortcuts, tasks, notifications, search and ICS workflows. Reopen a cached week offline and clear private data on logout. |
| M4 | DevOps | Document launch, seed credentials, ports and persistence. Repeat launch on clean Docker host and verify all services healthy. |
| M4 | QA | Run every spec acceptance row on desktop/mobile, test offline account switching, lunar ICS round-trip and Mailpit reminder delivery. Record reproducible results before demo. |
