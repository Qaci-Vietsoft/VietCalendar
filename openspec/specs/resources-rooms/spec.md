# resources-rooms Specification

## Purpose

Discover and reserve seeded rooms and equipment for calendar events.

## Requirements

### Requirement: Resource discovery

The resource picker SHALL list rooms and equipment from `/resources`, with floor, capacity and equipment filters and a way to show their calendars.

#### Scenario: Narrow the resource list

- **WHEN** a meeting organizer applies floor, capacity or equipment filters
- **THEN** the picker displays matching resources for selection.

### Requirement: Exclusive reservations

Event writes SHALL enforce exclusive reservations for rooms and equipment across overlapping instances.

#### Scenario: Competing reservations

- **WHEN** two writes attempt to reserve the same resource for overlapping times
- **THEN** one succeeds and the other reports a conflict.

#### Scenario: Failed recurring edit

- **WHEN** an edited occurrence conflicts with a resource reservation
- **THEN** previous reservations are retained.
