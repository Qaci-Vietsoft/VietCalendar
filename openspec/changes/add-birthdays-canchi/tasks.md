## 1. Can Chi and 2026–2030 lunar verification

- [x] 1.1 Implement Can Chi (year, month, day) in `crates/vietcal-core/src/lunar.rs` and expose `canChiYear`, `canChiMonth`, `canChiDay` in `/almanac`.
- [x] 1.2 Add a deterministic 2026–2030 UTC+7 Vietnamese lunar reference fixture covering every month start, leap month, Tết, and Can Chi check, verified by `cargo test`.

## 2. Short-month lunar recurrence rule

- [x] 2.1 Add optional `shortMonth` (`clamp_last_day` | `skip`, default `skip` for backward compatibility, `clamp_last_day` default for birthdays) to `LunarRule` in `docs/api-contract.yaml` and `crates/vietcal-core/src/time.rs`.
- [x] 2.2 Add tests verifying lunar day 30 in 29-day months under both `clamp_last_day` and `skip`.

## 3. Solar and lunar birthdays

- [x] 3.1 Add migration adding `birthday_month`, `birthday_day`, `birthday_year` (optional), `birthday_calendar` (`solar`/`lunar`), and `birthday_leap_month` to `contact`.
- [x] 3.2 Project contact birthdays into a toggleable "Sinh nhật" calendar overlay in `/occurrences` and add birthday inputs in desktop contacts and Can Chi labels in calendar views.
