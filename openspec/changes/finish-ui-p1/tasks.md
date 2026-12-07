## 1. OpenAPI contract and S16 backend typing (`apps/api-rs`)

- [ ] 1.1 Add `meetingUrl`, `sendInvites`, paginated full-history search parameters and per-org `pinnedColleagueIds` to `docs/api-contract.yaml` and run `pnpm gen`.
- [ ] 1.2 Implement `meetingUrl` scheme validation, `sendInvites` suppression, paginated full-history search and Vietnamese error localization for API/ICS errors.
- [ ] 1.3 Refactor core `apps/api-rs` handlers from untyped `Value` helpers to typed `Deserialize` structs (S16) and add Rust integration tests for ACLs, scoped edits and concurrency.

## 2. Frontend P1 UI/UX polish (`apps/web`)

- [ ] 2.1 Refactor Settings into navigable sections (Chung, Lịch âm & ngày lễ, Giờ làm việc, Tổ chức, Tài khoản & Bảo mật, Thông báo, Liên thông lịch).
- [ ] 2.2 Add mobile quick-create bottom sheet for `+`, `meetingUrl` input + "Tham gia" popover button, "Gửi lời mời" footer toggle and per-guest RSVP status icons.
- [ ] 2.3 Integrate active-org rooms/equipment into the guest picker with room icons and busy badges, and sync `Tìm người` pinned colleagues via `/me/settings`.
- [ ] 2.4 Verify WCAG AA keyboard navigation/contrast on core flows and add Playwright E2E coverage for full-history search, meeting links, sectioned settings and mobile bottom sheet.
