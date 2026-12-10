## Context

VietCalendar already imports a local iCalendar file and supports weekly recurring events. Subscriptions add a calendar whose publisher controls the contents, while timetable imports create events that users own and can edit.

## Goals / Non-Goals

- Show externally published calendars with periodic refresh and clear refresh status.
- Give students and teachers a preview before importing a term's classes.
- Open meeting links directly from event details using the system URL handler. Conferencing stays in the meeting provider's application.

## Decisions

- Store a feed subscription separately from writable calendars. Publish each successful refresh as a snapshot and reuse feed event identities across refreshes so updates and deletions stay consistent.
- Convert valid pasted or file-based timetable rows into weekly series in the selected calendar timezone. Apply the term bounds to each series and reuse normal event write permissions and recurrence handling.
- Retrieve class and exam schedules only when the institution's portal is available through CQ1. Reuse the import preview and treat dated exams as individual events.
- Store the meeting URL with event details so viewers with details access can open it. Accept HTTP and HTTPS meeting URLs across providers. Provider recognition may inform display without gating the join action.

## Risks / Trade-offs

- Feed outages can leave a stale calendar visible. Keep the last successful snapshot and show refresh status.
- Timetable formats vary by school. Choose the initial supported file format during implementation and document its required columns. Use the preview to surface invalid dates and times.
