# Change: Hold invitations from unknown senders for explicit approval

## Why

Calendar spam occurs when unsolicited invitations from strangers automatically appear on a user's calendar grid or block free/busy time. Wave 1 requires that invitations from unknown senders be held in an approval queue until the recipient explicitly accepts or trusts the sender.

## What Changes

- Classify incoming invitations by sender trust: known senders (same organization, user's personal contacts, or previously approved senders) auto-appear on the calendar; unknown senders are marked `approval_status = 'pending'`.
- Exclude `pending` and `rejected` invitations from the calendar grid, free/busy calculations, and reminders until approved.
- Add API endpoints (`GET /invitations/pending`, `POST /invitations/{id}/approve`, `POST /invitations/{id}/reject`) with an optional "Luôn tin cậy người gửi này" (`trustSender`) flag that adds the sender to the recipient's trusted list.
- Add a pending-invitations banner and review drawer in `apps/web`.

## Capabilities

- **Modified:** `invitations-rsvp`

## Impact

- `apps/api-rs`: migration adding `attendee.approval_status` (`trusted`/`pending`/`approved`/`rejected`) and `trusted_sender` table; filtering in `events.rs`, `availability.rs`, `alarms.rs`; new routes in `invitations.rs`.
- `docs/api-contract.yaml` and `packages/shared`: pending invitation list and approve/reject endpoints.
- `apps/web`: pending-invite badge and approval panel.
