## Why

VietCalendar users need to subscribe to external schedules, turn school and university timetables into recurring events, and open meeting links from event details.

## What Changes

- Define a read-only, periodically refreshed calendar subscription from an iCalendar URL.
- Define paste and file import for academic timetables as bounded weekly event series.
- Define Beta import of class and exam schedules from an academic portal once CQ1 is available.
- Define a meeting link on events and a “Tham gia” action that opens the user's meeting service.

## Capabilities

### Modified Capabilities

- `calendar-events`: Adds external subscriptions, academic timetable import, and event meeting links.

## Impact

This change records requirements. Delivery will affect the desktop client, Rust API, PostgreSQL and OpenAPI contract. Meeting links open their external service. VietCalendar provides no meeting hosting or conferencing.
