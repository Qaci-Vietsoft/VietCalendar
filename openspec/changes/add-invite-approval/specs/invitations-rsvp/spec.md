## ADDED Requirements

### Requirement: Hold stranger invitations for approval
**Đợt:** MVP

When an invitation originates from a sender who is neither in the recipient's organization, personal contacts, nor trusted-sender list, the server SHALL store the invitation with `approval_status = 'pending'` and MUST omit it from calendar occurrences, free/busy intervals, and reminders until the recipient approves it via `POST /invitations/{id}/approve`.

#### Scenario: Unknown sender invitation is quarantined

- **WHEN** an external user not in the recipient's org, contacts, or trusted-sender list invites the recipient
- **THEN** the invitation appears in `GET /invitations/pending` and does NOT appear in `/occurrences`, `/availability`, or reminder alarms.

#### Scenario: Recipient approves and trusts sender

- **WHEN** the recipient calls `POST /invitations/{id}/approve` with `trustSender: true`
- **THEN** the event becomes visible on the recipient's calendar and future invitations from that sender are automatically trusted.
