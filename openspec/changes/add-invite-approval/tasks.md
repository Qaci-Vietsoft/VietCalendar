## 1. Schema and OpenAPI contract

- [ ] 1.1 Add migration adding `approval_status` on `attendee` (default `trusted` for existing rows) and `trusted_sender(user_id, sender_email)` table.
- [ ] 1.2 Add `GET /invitations/pending`, `POST /invitations/{id}/approve`, and `POST /invitations/{id}/reject` to `docs/api-contract.yaml` and run `pnpm gen`.

## 2. Backend sender-trust classification and filtering (`apps/api-rs`)

- [ ] 2.1 Classify newly created attendee rows in `invitations.rs` as `trusted` (same org, in `contact`, or in `trusted_sender`) or `pending` (unknown sender).
- [ ] 2.2 Exclude `pending` and `rejected` invitations from occurrence queries, free/busy unions, and alarm scheduling.
- [ ] 2.3 Implement approve/reject endpoints (with optional `trustSender` persistence) and Rust unit/integration tests.

## 3. Approval UI (`apps/web`)

- [ ] 3.1 Display a pending-invitations banner/panel allowing the user to approve, decline, or trust the sender before the event appears on the calendar grid.
