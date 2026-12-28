## 1. Implementation

- [x] Map linked-calendar attendees, replies, invitation writes, and retries.
- [x] Reuse the desktop guest and reply controls and limit email reminder selection.
- [x] Merge queued edits into the provider's copy, let the user retry or discard refused ones, and notify guests of the organizer's changes.
- [x] Let guests remove a meeting from their calendar and change its reminders.

## 2. Verification

- [x] Exercise provider writes and replies using the HTTP mocks and verify recurring scopes.
- [x] Exercise the guest field and reminder choices in headless desktop tests.
- [x] Validate OpenSpec and run the Rust regression suite.
