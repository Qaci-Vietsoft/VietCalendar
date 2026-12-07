## MODIFIED Requirements

### Requirement: Reserve a slot

The public flow SHALL accept a visitor's name and email through `/public/{slug}/bookings`, enforce rate limits, payload length bounds and anti-bot checks on public submissions, and enforce capacity on write.

#### Scenario: Competing bookings

- **WHEN** two visitors submit the same available start
- **THEN** only one obtains the slot and the successful visitor receives a private management link.

#### Scenario: Rate-limit public booking spam

- **WHEN** an unauthenticated caller exceeds the `/public/{slug}/bookings` rate limit or trips the anti-bot check
- **THEN** the API rejects the request (`429` or `422`) without creating an event or queueing confirmation mail.
