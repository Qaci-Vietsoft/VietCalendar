## 1. Can Chi and 2026–2030 lunar verification

- [ ] 1.1 Implement Can Chi (year, month, day) in `apps/api-rs/src/lunar.rs` and `packages/shared/src/lunar/index.ts` and expose `canChiYear`, `canChiMonth`, `canChiDay` in `/almanac`.
- [ ] 1.2 Add a deterministic 2026–2030 UTC+7 Vietnamese lunar reference fixture covering every month start, leap month, Tết, and Can Chi check, verified by both `cargo test` and `pnpm test`.

## 2. Short-month lunar recurrence rule

- [ ] 2.1 Add optional `shortMonth` (`clamp_last_day` | `skip`, default `skip` for backward compatibility, `clamp_last_day` default for birthdays) to `LunarRule` in `docs/api-contract.yaml` and `apps/api-rs/src/time.rs`.
- [ ] 2.2 Add tests verifying lunar day 30 in 29-day months under both `clamp_last_day` and `skip`.

## 3. Solar and lunar birthdays

- [ ] 3.1 Add migration adding `birthday_month`, `birthday_day`, `birthday_year` (optional), `birthday_calendar` (`solar`/`lunar`), and `birthday_leap_month` to `contact`.
- [ ] 3.2 Project contact birthdays into a toggleable "Sinh nhật" calendar overlay in `/occurrences` and add birthday inputs in `ContactsPage.tsx` and Can Chi labels in calendar views.
