## ADDED Requirements

### Requirement: Authenticated TLS mail transport

The mail worker SHALL deliver queued messages using the configured transport (plaintext SMTP for local Mailpit, `STARTTLS`/SMTPS with authentication for free Test MVP providers such as Gmail SMTP, or HTTP API when configured) with a valid `From` header from `MAIL_FROM`.

#### Scenario: Send via authenticated STARTTLS SMTP

- **WHEN** `SMTP_TLS=starttls`, `SMTP_USER`, `SMTP_PASS` and `MAIL_FROM` are configured and a message is enqueued in `mail_outbox`
- **THEN** the worker connects over TLS, authenticates, sends the message with `MAIL_FROM` and marks the outbox row sent.

### Requirement: Non-blocking outbox retries and dead-lettering

The mail worker SHALL claim outbox rows in a short transaction before performing network I/O, retry transient errors with exponential backoff up to `MAIL_MAX_ATTEMPTS`, and transition permanent delivery errors or exhausted retries to `dead_letter` without blocking concurrent API writes.

#### Scenario: Dead-letter a permanent SMTP failure

- **WHEN** the SMTP server returns a permanent 5xx error for a queued message
- **THEN** the worker marks the outbox row `dead_letter` with `last_error` and does not retry it on subsequent ticks.

#### Scenario: Do not block writes during slow SMTP

- **WHEN** an outbound SMTP connection stalls up to the network timeout
- **THEN** concurrent calendar and event writes complete without waiting on the mail worker.
