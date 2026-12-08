## ADDED Requirements

### Requirement: Desktop offline mutations and local version history

When running in the native desktop client without network connectivity, users SHALL be able to view cached ranges (with local recurrence expansion), queue event create/edit/delete mutations locally in `FECO_APP_DATA_DIR`, replay queued mutations upon reconnect with conflict detection, and inspect or restore prior local revisions of an event.

#### Scenario: Create and edit offline then reconnect

- **WHEN** a desktop user creates or edits an event while offline and later regains connectivity
- **THEN** the local cache reflects the change immediately, records a local version snapshot, and replays the queued mutation to the server on reconnect.

#### Scenario: Restore a prior local version

- **WHEN** a user opens an event's local version history in the desktop app and restores an earlier snapshot
- **THEN** the event fields revert to the selected snapshot and a new revision entry is recorded.
