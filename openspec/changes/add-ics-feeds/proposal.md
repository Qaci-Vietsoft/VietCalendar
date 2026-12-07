# Change: Add ICS feed publishing and external ICS calendar subscriptions

## Why

Manual `.ics` file import/export does not stay up to date. Users want to publish a read-only secret URL of their VietCalendar (including Vietnamese lunar events) to Apple Calendar, Google Calendar or Outlook, and subscribe to external read-only `.ics` feeds (work, university, sports or public holiday feeds) inside VietCalendar. Both are in MVP-3 scope per the 07/12/2026 decision.

## What Changes

- **ICS Publish:** Allow calendar owners/managers to enable, read and rotate/revoke a secret unauthenticated read-only feed URL (`GET /public/ics/{token}.ics`) per calendar, emitting valid `text/calendar` with `ETag` and `Cache-Control` headers.
- **ICS Subscribe:** Allow authenticated users to subscribe to external `https://` `.ics` URLs (`POST /calendars/subscriptions`, `DELETE /calendars/subscriptions/{id}`, manual refresh) displayed as read-only subscribed calendars and polled periodically using `ETag` / `Last-Modified`.
- **SSRF Protection:** Strictly validate subscription URLs and resolved IPs before every fetch (rejecting loopback, RFC 1918 private networks, link-local/metadata IPs, non-HTTP(S) schemes, excessive redirects and payloads > 5 MiB or > 500 events).

## Capabilities

- **Modified:** `calendar-events`

## Impact

- `apps/api-rs`: migration for `calendar_feed_token` and `calendar_subscription` tables; SSRF-safe HTTP fetcher and periodic sync worker; `ics.rs` feed generator and routes in `routes.rs`.
- `docs/api-contract.yaml` and `packages/shared`: `/calendars/{id}/feed-token` (`POST`, `DELETE`), `/public/ics/{token}.ics`, `/calendars/subscriptions` (`GET`, `POST`), `/calendars/subscriptions/{id}` (`DELETE`, `POST /refresh`).
- `apps/web`: "Xuất liên kết .ics" (copy & rotate secret URL) in calendar settings and "Đăng ký lịch qua URL .ics" flow in sidebar/settings.
