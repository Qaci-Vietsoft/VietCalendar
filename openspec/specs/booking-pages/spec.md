# booking-pages Specification

## Purpose

Owns host-managed appointment schedules, public slot discovery, capacity enforcement and visitor self-service reservation management. Excludes internal meeting invitations and resource reservations.

## Requirements

### Requirement: Publish bookable times
**Đợt:** Beta

Hosts SHALL configure weekly windows, duration, buffers and a daily cap (`maxPerDay`) through `/schedules` and `/schedules/{id}`, and public callers SHALL be able to read schedule metadata via `GET /public/{slug}` and eligible slots via `/public/{slug}/slots` in the schedule's local timezone.

#### Scenario: Read a published schedule

- **WHEN** an unauthenticated caller requests schedule metadata and a slot range
- **THEN** `GET /public/{slug}` returns schedule metadata and `GET /public/{slug}/slots` returns eligible slots.

#### Scenario: Enforce buffers and daily cap

- **WHEN** existing confirmed bookings occupy a slot's `bufferBefore`/`bufferAfter` window or reach `maxPerDay` in the schedule's local timezone
- **THEN** conflicting or over-cap slots are omitted from `/public/{slug}/slots` and rejected on booking writes.

### Requirement: Reserve a slot
**Đợt:** Beta

The public flow SHALL accept a visitor's name and email through `/public/{slug}/bookings` and enforce capacity on write.

#### Scenario: Competing bookings

- **WHEN** two visitors submit the same available start
- **THEN** only one obtains the slot and the successful visitor receives a private management link.

### Requirement: Manage a reservation
**Đợt:** Beta

Visitors SHALL be able to view, reschedule or cancel an appointment via `/bookings/{token}`, host edits (`scope=all` on the linked single timed event) or deletions SHALL stay synchronized with the booking and notify the visitor, deleting the host calendar SHALL cancel confirmed bookings with mail, and visitor cancellation via `DELETE /bookings/{token}` SHALL remain available even if the schedule is disabled or the host loses calendar `edit` access.

#### Scenario: Unavailable replacement time

- **WHEN** a visitor submits a reschedule that fails
- **THEN** the previous reservation is preserved.

#### Scenario: Host updates or cancels the linked event or calendar

- **WHEN** the host updates the linked event (`scope=all`), deletes the linked event, or deletes the schedule's calendar
- **THEN** confirmed bookings synchronize to the new time or transition to cancelled and send update or cancellation mail to the visitor.

#### Scenario: Cancel after host access loss or disablement

- **WHEN** a schedule is disabled or the host loses `edit` access to the schedule's calendar
- **THEN** new bookings and visitor reschedules are rejected, while an existing visitor can still cancel via `DELETE /bookings/{token}` and release capacity.
