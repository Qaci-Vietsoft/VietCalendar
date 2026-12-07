## ADDED Requirements

### Requirement: ICS feed publishing

Calendar owners and managers SHALL be able to generate, rotate and revoke a secret read-only iCalendar feed URL via `/calendars/{id}/feed-token`, and unauthenticated calendar clients SHALL be able to fetch the calendar via `GET /public/ics/{token}.ics` until the token is rotated or revoked.

#### Scenario: Publish and revoke a secret ICS feed

- **WHEN** a calendar owner generates a feed token and an external client fetches `GET /public/ics/{token}.ics`, and the owner then rotates or revokes the token
- **THEN** the first fetch returns `200` with `text/calendar` content and subsequent fetches using the old token return `404`.

### Requirement: External ICS feed subscriptions

Authenticated users SHALL be able to subscribe to external `https://` (or `webcal://`) iCalendar feeds via `/calendars/subscriptions`, view synced events as a read-only calendar refreshed periodically via `ETag`/`Last-Modified`, and the server SHALL block SSRF targets (loopback, private and link-local IPs) and enforce the 5 MiB / 500-event import limits.

#### Scenario: Subscribe to an external ICS feed

- **WHEN** a user subscribes to a valid public `https://` `.ics` URL
- **THEN** a read-only calendar is created with the parsed events and periodic polling skips unchanged feeds on `304 Not Modified`.

#### Scenario: Block private-network SSRF subscription URL

- **WHEN** a user submits a subscription URL resolving to `127.0.0.1`, `169.254.169.254` or RFC 1918 private addresses
- **THEN** the API rejects the subscription with `422` without fetching the internal address.
