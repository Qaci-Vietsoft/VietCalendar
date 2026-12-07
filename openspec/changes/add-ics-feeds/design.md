# Design: ICS publish and subscribe feeds

## Key Decisions

1. **Secret publish token (`calendar_feed_token`):**
   - Generate a 256-bit CSPRNG token (URL-safe base64), store SHA-256 digest in `calendar_feed_token(calendar_id PRIMARY KEY, token_hash UNIQUE, created_at)`.
   - Rotating or revoking immediately invalidates the old URL (`404`).
   - `GET /public/ics/{token}.ics` returns `Content-Type: text/calendar; charset=utf-8`, `Cache-Control: private, max-age=300` and a weak `ETag` based on calendar event revision.

2. **SSRF-safe external fetcher for subscriptions:**
   - Accept only `https://` (or `webcal://` normalized to `https://`).
   - Resolve DNS before connecting and reject any IP in loopback (`127.0.0.0/8`, `::1`), RFC 1918 (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), link-local/cloud metadata (`169.254.0.0/16`, `fe80::/10`), ULA (`fc00::/7`) or unspecified ranges; re-check on every redirect (max 3 redirects) and pin the resolved IP on the connection to prevent DNS rebinding.
   - Enforce a 10-second timeout, 5 MiB max body and 500-event cap matching existing ICS import limits.

3. **Polling cadence & read-only representation:**
   - Each subscription creates a dedicated read-only `calendar` row (`is_subscription = true`) so existing `/occurrences`, visibility toggles and offline snapshots work seamlessly.
   - Background worker polls due subscriptions every 30 minutes using `If-None-Match` (`ETag`) and `If-Modified-Since` (`Last-Modified`), backing off up to 6 hours on repeated failures and surfacing `lastSyncAt` / `lastError` in the UI.
