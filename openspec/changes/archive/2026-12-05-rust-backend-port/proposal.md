# rust backend port

## Why

Move the API and static PWA hosting to Axum while preserving the existing API and PostgreSQL data.

## What Changes

- Port handlers, recurrence, mail and migrations to the Rust runtime.
- Verify contract, mail delivery and browser workflows against the Compose stack.
