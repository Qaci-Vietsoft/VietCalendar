## ADDED Requirements

### Requirement: Google Calendar and Outlook .ics timezone and recurrence compatibility
**Đợt:** MVP

The `.ics` importer SHALL map common Windows timezone identifiers (such as `SE Asia Standard Time` → `Asia/Ho_Chi_Minh`) to IANA zones and preserve `RRULE`, `EXDATE`, and `RECURRENCE-ID` semantics when importing recurring events exported from Google Calendar or Microsoft Outlook.

#### Scenario: Import recurring event with Windows TZID and EXDATE

- **WHEN** a user imports an `.ics` file containing `TZID=SE Asia Standard Time` and a weekly `RRULE` with one `EXDATE`
- **THEN** VietCalendar normalizes the event timezone to `Asia/Ho_Chi_Minh` and preserves the recurrence rule and excluded date.
