# lunar-holidays Specification

## Purpose

Owns Vietnamese lunar date conversion, lunar recurrence, almanac preferences, holiday display and compensatory workday adjustments. Excludes general event lifecycle and meeting suggestions outside date classification.

## Requirements

### Requirement: Lunar display modes
**Đợt:** MVP

Calendar views SHALL support `key` (mùng 1 and rằm, default), `all` and `off` lunar display modes stored per device (`localStorage`), with the header moon button and `L` shortcut switching `off` or `key` to `all` and `all` to `key`, and touch devices showing a full lunar tooltip on day-number tap.

#### Scenario: Toggle lunar density

- **WHEN** the user activates the moon button or presses `L` outside a text field
- **THEN** `off` or `key` switches to `all` and `all` switches to `key`, remembering the mode on this device.

### Requirement: Lunar recurrence and conversion
**Đợt:** MVP

Lunar events SHALL support monthly and yearly recurrence with the selected regular/leap month policy, and lunar data from `/almanac` SHALL cover civil dates `1900-01-01` through `2099-12-31` and distinguish leap months.

#### Scenario: Expand a lunar series

- **WHEN** a recurrence requests lunar day 30 in a short month
- **THEN** that month is skipped.

#### Scenario: Display Tết

- **WHEN** the calendar shows 10 February 2024 with lunar dates enabled
- **THEN** the date is lunar 01/01.

### Requirement: Almanac preferences
**Đợt:** MVP

The calendar SHALL display solar terms and auspicious day/hour information according to their separate settings.

#### Scenario: Change one almanac preference

- **WHEN** the user changes the solar-term setting
- **THEN** auspicious day and hour visibility remains governed by its own setting.

### Requirement: Holidays and adjustments
**Đợt:** MVP

Calendar views SHALL display Vietnamese solar and lunar holidays and merged workday adjustments read from `/almanac` (over `1900-01-01` through `2099-12-31`), administrators SHALL manage adjustments via `/adjustments` and `/adjustments/{id}` (`403` for non-admins), and Vietnamese holidays SHALL default to `dayOff` in `/suggestions` unless overridden by an adjustment.

#### Scenario: Record a compensatory day

- **WHEN** an administrator records `nghỉ bù` or `làm bù` via `/adjustments`
- **THEN** `/almanac` reflects the adjustment on the calendar and `/suggestions` accounts for it (otherwise treating Vietnamese holidays as `dayOff`).
