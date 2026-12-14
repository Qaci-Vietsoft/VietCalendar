## ADDED Requirements

### Requirement: Offline Vietnamese natural-language quick-create
**Đợt:** MVP

The desktop Quick Create UI SHALL parse accented and unaccented Vietnamese locally, without a network call, and SHALL present the proposed event fields in an editable preview before allowing the user to save.

#### Scenario: Parse a weekday, afternoon time, and room

- **WHEN** the user enters `họp nhóm 3 giờ chiều thứ Năm phòng 204`
- **THEN** the preview contains the title `họp nhóm`, the next applicable Thursday at 15:00, and the location `phòng 204`

#### Scenario: Parse a time range next week

- **WHEN** the user enters `Họp nhóm thứ 5 tuần sau 9h30 đến 11h`
- **THEN** the preview contains the title `Họp nhóm` and a 09:30–11:00 event next Thursday in the user's timezone

#### Scenario: Parse a Vietnamese lunar date

- **WHEN** the user enters `sinh nhật mẹ 15/8 âm lịch`
- **THEN** the preview contains the next occurrence of the 15th day of the regular eighth lunar month and an editable yearly lunar recurrence

#### Scenario: Parse weekly weekdays without accents while offline

- **GIVEN** the desktop has no server connection
- **WHEN** the user enters `hoc tieng Anh 7h toi thu 2,4,6`
- **THEN** the preview contains a 19:00 event with a weekly recurrence on Monday, Wednesday, and Friday

#### Scenario: Correct an invalid draft before saving

- **WHEN** the user enters an invalid date or time in the phrase
- **THEN** the UI keeps the input available and displays a Vietnamese error

#### Scenario: Save a reviewed draft

- **GIVEN** the preview contains a parsed event
- **WHEN** the user edits a field and chooses Save
- **THEN** VietCalendar creates the event with the edited fields through the usual event save flow
