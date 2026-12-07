# pwa-offline Specification

## Purpose

Installability and read-only offline calendar access.

## Requirements

### Requirement: Offline calendar ranges

The PWA SHALL cache its app shell and allow the current account to reopen previously loaded calendar ranges with a last-sync indicator.

#### Scenario: Reopen without network

- **WHEN** the user reopens a previously loaded week offline
- **THEN** the cached events and last-sync status appear and edits are disabled.

### Requirement: Private snapshot lifecycle

Offline snapshots SHALL be scoped to the active account and cleared on logout, account switch or confirmed session rejection.

#### Scenario: Switch accounts

- **WHEN** the user signs in with a different account after viewing calendar data
- **THEN** offline views cannot expose the first account's snapshots.
