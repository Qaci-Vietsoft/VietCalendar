## 1. Backend and provider adapters

- [x] Implement the design's Store types and async operations with a fake for desktop development.
- [x] Implement account capability detection, incremental consent, source-specific directory and calendar reads, and range-based availability.
- [x] Persist source-qualified follows, migrate existing follows, reconcile duplicates and invalidate revoked data.
- [x] Test mixed sources, scope denial, partial errors, empty availability, privacy downgrade, duplicate add and unlink.
- [x] Verify the existing Render password sign-in with privately supplied owner credentials.

## 2. Desktop

- [x] Disable the server directory and room picker for v0.1.2 and update the V-Eco sign-in entry.

- [x] Replace the grouped sidebar launcher with one accessible people search field, group results by source, expose Thêm and Họp với… on each result and preserve visibility on restart.
- [x] Implement guest draft, availability comparison and invitation actions and actionable empty states in quick create and full editor.
- [x] Place Chia sẻ lịch… in the per-calendar … menu for manageable VietCalendar server calendars with ACL editing and align desktop help with actual controls.
- [x] Enable password sign-in to the test server in release and run the owner walkthrough from a fresh profile.
- [x] Verify work and personal accounts, denial/retry, keyboard paths, grey blocks and private-event redaction with representative provider accounts.
