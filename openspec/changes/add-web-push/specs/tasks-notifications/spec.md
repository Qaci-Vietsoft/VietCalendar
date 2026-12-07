## ADDED Requirements

### Requirement: Web Push notifications

When VAPID keys are configured, authenticated users SHALL be able to register and remove browser push subscriptions via `/push/subscriptions` and `/push/subscriptions/{id}` (using the public key from `GET /push/vapid-public-key`), receive due event and task reminders as Web Push notifications, and have expired (`404`/`410`) push endpoints automatically pruned.

#### Scenario: Register device and deliver due reminder

- **WHEN** a signed-in user subscribes via `POST /push/subscriptions` and a configured event or task reminder becomes due
- **THEN** the alarm worker sends an encrypted VAPID push payload to the registered endpoint.

#### Scenario: Prune expired push subscription

- **WHEN** the browser push service responds with `404` or `410` during delivery
- **THEN** the server deletes that subscription row and stops retrying it.
