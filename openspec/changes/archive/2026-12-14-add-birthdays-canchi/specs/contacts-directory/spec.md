## ADDED Requirements

### Requirement: Contact solar and lunar birthdays
**Đợt:** MVP

Personal contacts SHALL support an optional solar or lunar birthday (month, day, optional birth year, calendar type, and leap-month flag), and VietCalendar SHALL project those birthdays as recurring all-day entries on a toggleable "Sinh nhật" overlay using `clamp_last_day` for lunar short months.

#### Scenario: Lunar birthday appears on calendar

- **WHEN** a user saves a contact with a lunar birthday (e.g., 15/08 âm lịch) and enables the "Sinh nhật" overlay
- **THEN** the corresponding solar date for each queried year displays the contact's birthday entry.
