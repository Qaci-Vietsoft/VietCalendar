# rust backend port

> Retroactive backfill summary of the Rust Axum backend port before OpenSpec adoption.

## Why

Move the API and static PWA hosting to Axum while preserving the existing API and PostgreSQL data.

## What Changes

- Port handlers, recurrence, mail and migrations to the Rust runtime.
- Verify contract, mail delivery and browser workflows against the Compose stack.

## Capabilities

- `auth-sessions`, `availability`, `booking-pages`, `calendar-events`, `calendar-sharing`, `contacts-directory`, `invitations-rsvp`, `lunar-holidays`, `resources-rooms`, `tasks-notifications`

## Impact

- `apps/api-rs`, `docs/api-contract.yaml`, Compose runtime and `apps/api-rs/scripts/check-review.py`.
