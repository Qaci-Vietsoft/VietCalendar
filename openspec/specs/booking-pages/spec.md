# booking-pages Specification

## Purpose

Host-managed appointment schedules and public booking.

## Requirements

### Requirement: Publish bookable times

Hosts SHALL configure weekly windows, duration, buffers and a daily cap through `/schedules` and `/schedules/{id}`.

#### Scenario: Open a published page

- **WHEN** a visitor opens `/book/{slug}` without signing in
- **THEN** the page offers eligible slots from `/public/{slug}/slots`.

### Requirement: Reserve a slot

The public flow SHALL accept a visitor's name and email through `/public/{slug}/bookings` and enforce capacity on write.

#### Scenario: Competing bookings

- **WHEN** two visitors submit the same available start
- **THEN** only one obtains the slot and the successful visitor receives a private management link.

### Requirement: Manage a reservation

Visitors SHALL be able to reschedule or cancel an appointment via `/bookings/{token}`.

#### Scenario: Unavailable replacement time

- **WHEN** a visitor submits a reschedule that fails
- **THEN** the previous reservation is preserved.

#### Scenario: Cancel an appointment

- **WHEN** a visitor cancels using a valid link
- **THEN** the appointment releases the occupied capacity.
