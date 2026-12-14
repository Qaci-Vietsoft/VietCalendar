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

### Requirement: Can Chi almanac metadata and 2026–2030 reference accuracy
**Đợt:** MVP

The almanac service SHALL return Vietnamese Can Chi labels (`canChiYear`, `canChiMonth`, `canChiDay`) for supported dates (1900–2099), and the UTC+7 lunar conversion engine MUST match 100% of the verified 2026–2030 Vietnamese lunar reference dataset in automated tests.

#### Scenario: Retrieve Can Chi for a date

- **WHEN** a client requests `/almanac` for a date within 1900–2099
- **THEN** the response includes accurate Vietnamese `canChiYear`, `canChiMonth`, and `canChiDay` strings alongside the lunar date.

### Requirement: Lunar short-month recurrence policy
**Đợt:** MVP

Lunar recurrence rules SHALL support a `shortMonth` policy (`clamp_last_day` or `skip`) in addition to `leapMonth` (`regular`, `leap`, `both`) so events anchored on lunar day 30 can either resolve to day 29 in a 29-day lunar month or skip that month.

#### Scenario: Lunar day 30 with clamp_last_day in a 29-day month

- **WHEN** a yearly lunar event on day 30 uses `shortMonth: "clamp_last_day"` and the target year's lunar month has only 29 days
- **THEN** the occurrence expands on lunar day 29 of that month.

### Requirement: Digitally-signed yearly Vietnamese holiday source
**Đợt:** MVP

VietCalendar SHALL load Vietnamese statutory holidays, compensatory days off, and make-up working days (including Tết 2027) from an Ed25519-signed bundle, MUST verify the cryptographic signature and monotonic bundle version before activating any update, and SHALL retain the last verified bundle if a remote update fails verification.

#### Scenario: Reject tampered holiday bundle

- **WHEN** the holiday refresher fetches a bundle whose payload does not match its Ed25519 signature or has a lower `bundleVersion` than the active bundle
- **THEN** the server rejects the update, logs a verification error, and continues serving the previously verified bundle.

#### Scenario: Surface Tết 2027 holiday and make-up day

- **WHEN** a client queries `/almanac` or availability for dates in the verified 2027 bundle
- **THEN** Tết 2027 statutory holidays and any configured make-up working days are reflected in labels and working-day calculations unless overridden by an org `day_adjustment`.
