# Change: Finish remaining P1 UI/UX gaps, full-history search, meeting links and S16 typing hardening

## Why

Per the 07/12/2026 decision, the remaining P1 daily-use gaps from `docs/gap-google-calendar.md` and `docs/roadmap.md` are part of the MVP: users expect full-history search (not only the visible week), a dedicated online meeting URL field with one-click "Tham gia", sectioned settings (now that Account, Security, Organization and Integrations exist), a mobile quick-create bottom sheet, unified guest + room selection, a "Gửi lời mời" toggle with per-guest RSVP status badges, server-synced `Tìm người` overlays, Vietnamese error messages, and S16 typed request structs/integration tests to prevent future B1/B2 regressions.

## What Changes

- **Full-history occurrence search:** Allow `/occurrences?search=...` (or `/events/search`) to search across all time with cursor/offset pagination when no date range is specified, while preserving Vietnamese diacritic-insensitive matching and `busy`-only omission.
- **Online meeting URL field:** Add an optional validated `meetingUrl` (`https://` / `http://`) field on events and display a one-click "Tham gia cuộc họp" button in the event popover and editor.
- **Sectioned settings:** Refactor the single long Settings modal into navigable sections/tabs: Chung, Lịch âm & ngày lễ, Giờ làm việc, Tổ chức, Tài khoản & Bảo mật, Thông báo, Liên thông lịch.
- **Mobile quick-create bottom sheet:** Open a compact bottom sheet on mobile (`+`) with title, time and calendar before "Thêm chi tiết".
- **Unified guest + room picker:** Allow selecting active-org rooms/equipment directly inside the guest picker with a room icon and busy indicator.
- **Send-invitation toggle & guest RSVP icons:** Add an explicit `sendInvites` toggle in the editor footer (default on when guests change, off for silent draft edits) and show per-guest status icons in the event popover.
- **Server-persisted `Tìm người`:** Persist pinned colleague IDs per `(user_id, org_id)` in account settings instead of `localStorage` only.
- **Vietnamese error localization & S16 typing/tests:** Localize remaining English API/ICS error strings (e.g., F5 invalid `.ics` import), check WCAG AA keyboard/contrast basics, and refactor core `apps/api-rs` handlers from untyped `serde_json::Value` to typed request structs (S16).

## Capabilities

- **Modified:** `calendar-events`, `web-ui`, `invitations-rsvp`, `availability`

## Impact

- `docs/api-contract.yaml` and `packages/shared`: `meetingUrl`, `sendInvites`, paginated full-history search parameters, `pinnedColleagueIds` per org on `/me/settings`.
- `apps/api-rs`: typed request DTOs (S16), `meetingUrl` validation, `sendInvites` flag, full-history paginated search, Vietnamese error messages, Rust integration test suite.
- `apps/web`: sectioned Settings shell, mobile quick-create bottom sheet, unified guest/room picker, popover "Tham gia" button and guest RSVP badges, server-synced `Tìm người`.
