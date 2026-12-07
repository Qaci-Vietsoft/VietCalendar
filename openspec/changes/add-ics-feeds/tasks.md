## 1. Schema and OpenAPI contract

- [ ] 1.1 Add migration for `calendar_feed_token` and `calendar_subscription` tables and `calendar.is_subscription` flag.
- [ ] 1.2 Add feed-token, `/public/ics/{token}.ics` and `/calendars/subscriptions` endpoints to `docs/api-contract.yaml` and run `pnpm gen`.

## 2. Backend ICS publish and subscribe (`apps/api-rs`)

- [ ] 2.1 Implement `POST/DELETE /calendars/{id}/feed-token` and `GET /public/ics/{token}.ics` with `ETag` and `404` on revoked/rotated tokens.
- [ ] 2.2 Implement SSRF-safe HTTP client (blocking private/loopback/link-local IPs across redirects and enforcing 5 MiB / 500-event caps).
- [ ] 2.3 Implement subscription CRUD, manual refresh and periodic `ETag`/`Last-Modified` polling worker updating the read-only subscribed calendar.
- [ ] 2.4 Add Rust tests for token rotation/revocation, SSRF private-IP rejection, `304 Not Modified` handling and read-only enforcement on subscribed calendars.

## 3. Web UI (`apps/web`)

- [ ] 3.1 Add "Liên kết .ics chỉ đọc" section (create, copy, rotate, revoke URL) in calendar settings.
- [ ] 3.2 Add "Đăng ký lịch ngoài (.ics)" modal/form showing sync status, last error, manual refresh and unsubscribe controls.
