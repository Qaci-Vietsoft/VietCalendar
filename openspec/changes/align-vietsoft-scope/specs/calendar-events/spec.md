## ADDED Requirements

### Requirement: Read-only iCalendar feed subscription
**Đợt:** Beta

Users SHALL be able to subscribe to an HTTP or HTTPS iCalendar (`.ics`) feed URL. The system SHALL show the feed as a separate read-only calendar and refresh it periodically, reflecting additions, changes and removals without duplicating occurrences. A failed refresh SHALL keep the last successful snapshot and show the failure status.

#### Scenario: Subscribe and refresh

- **WHEN** a user adds a valid feed URL and its publisher later updates or removes an event
- **THEN** the events appear in a read-only calendar and the next successful refresh reflects the publisher's changes without duplicates.

#### Scenario: Retain the previous snapshot

- **WHEN** the feed temporarily fails to load or returns invalid calendar data
- **THEN** the previously loaded events remain visible and the subscription shows the refresh failure.

### Requirement: Academic timetable file import
**Đợt:** Beta

The application SHALL accept a school or university timetable from a file, preview the classes with their weekday, local start and end times and term dates, and let a user with write access confirm import to the selected calendar. Confirmed classes SHALL become weekly recurring events restricted to their scheduled term dates. Invalid or missing fields SHALL be reported before confirmation.

#### Scenario: Import a semester timetable

- **WHEN** a user previews and confirms a timetable file containing classes with valid weekly times and a term range
- **THEN** the destination calendar shows the classes at the given local times every scheduled week within the range.

#### Scenario: Correct an invalid timetable

- **WHEN** the file gives a class an end time before its start time
- **THEN** the preview flags that entry and it is not imported.

### Requirement: Pasted event meeting link
**Đợt:** MVP

An event editor SHALL be able to paste, replace, or remove a meeting URL. Event details SHALL recognize valid HTTP and HTTPS meeting links, including VietMeet, Microsoft Teams, Google Meet, Zoom and other providers, and show a “Tham gia” button to users with event detail access. The button SHALL open the saved link with the system URL handler.

#### Scenario: Open a meeting link

- **WHEN** an event editor saves a VietMeet, Teams, Google Meet, Zoom or other valid meeting URL and an authorized viewer selects “Tham gia”
- **THEN** the operating system opens that URL in the associated browser or meeting application.

#### Scenario: Remove the meeting link

- **WHEN** an event editor removes a saved meeting URL
- **THEN** the event details no longer show “Tham gia”.
