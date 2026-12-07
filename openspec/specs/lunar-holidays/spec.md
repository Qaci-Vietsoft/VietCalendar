# lunar-holidays Specification

## Purpose

Vietnamese lunar dates, almanac, holiday display and compensatory workdays.

## Requirements

### Requirement: Lunar display modes

Calendar views SHALL support key dates (mùng 1 and rằm), all lunar dates and off, with a header moon button and L shortcut for switching between key dates and all dates.

#### Scenario: Toggle lunar density

- **WHEN** the user activates the moon button or presses L outside a text field
- **THEN** the calendar switches between key dates and all dates and remembers the mode on this device.

### Requirement: Lunar recurrence and conversion

Lunar events SHALL support monthly and yearly recurrence with the selected regular/leap month policy, and lunar data from `/almanac` SHALL distinguish leap months.

#### Scenario: Expand a lunar series

- **WHEN** a recurrence requests lunar day 30 in a short month
- **THEN** that month is skipped.

#### Scenario: Display Tết

- **WHEN** the calendar shows 10 February 2024 with lunar dates enabled
- **THEN** the date is lunar 01/01.

### Requirement: Almanac preferences

The calendar SHALL display solar terms and auspicious day/hour information according to their separate settings.

#### Scenario: Change one almanac preference

- **WHEN** the user changes the solar-term setting
- **THEN** auspicious day and hour visibility remains governed by its own setting.

### Requirement: Holidays and adjustments

The calendar SHALL display Vietnamese solar and lunar holidays and administrator-managed workday adjustments from `/adjustments`.

#### Scenario: Record a compensatory day

- **WHEN** an administrator records nghỉ bù or làm bù
- **THEN** the adjustment appears on the calendar and affects suggested workdays.
