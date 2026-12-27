# Change: Fix recurring-occurrence editing and event time zones in the desktop app

## Why

Testing v0.1.2 found two faults in the event form.

1. Editing one occurrence of a repeating event opened the form with the series' first date, not the date clicked. Saving "this event only" added a second event on the first date.
2. Times typed with another time zone selected were read in the computer's zone, so 10:00 Tokyo was stored as 10:00 local.

## What Changes

- The form shows the clicked occurrence. "All events" applies only what was changed, and moves the series by the same difference when the date or time was changed.
- The form reads and writes date and time in the event's selected zone.
- Undo of an edit or a delete restores the previous state of a repeating series.
- Related faults met on the same paths: `.ics` export of device calendars did nothing, an unchanged repeat rule was rewritten on save, and an event ending at midnight also showed on the next day.

## Capabilities

- `calendar-events`: recurrence edit scopes.
- `egui-desktop-client`: event form, time zones, undo, `.ics` export.

## Impact

- `apps/desktop`, `crates/vietcal-core`, `crates/vietcal-store`. No `/api/v1` change.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab VietCalendar: row 22 (Desktop UI / egui client).
- WBS (`WBS & Gantt`): 7.7 (Desktop client).

## Non-Goals

- No server or API change.
- No per-occurrence write to Google Calendar or Microsoft 365: an edited single occurrence of a provider series stays on the device and is shown as not synced, as before.
