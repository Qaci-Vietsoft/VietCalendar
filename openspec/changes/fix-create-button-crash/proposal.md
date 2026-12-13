# Change: Fix Create button stability and clarify Create Event split CTA

## Why

1. Pressing the sidebar "Tạo" button registered two overlapping clickable widgets (`allocate_exact_size(..., Sense::click())` followed by `ui.interact(..., Sense::click())`), and `clamp_popover_pos` (plus `show_tour_overlay` and `bell_invitations_panel`) could panic via `f32::clamp(min, max)` when `min > max` on compact/offset viewports or produce non-finite coordinates when anchored to `Rect::NOTHING`.
2. Users could not tell at a glance what the generic "+ Tạo" button creates (events, focus time, out-of-office blocks, or booking pages).

## What Changes

- Replace the double-registered "+ Tạo" button with a VietSoft Design System split CTA (`+ Tạo sự kiện` primary button + `▾` dropdown arrow) using `allocate_space` and two non-overlapping interactive regions.
- Add a VietSoft menu (`vs_menu_frame`) on the split arrow listing clear Vietnamese options with descriptions:
  - **Sự kiện** (opens Quick-Create as `Event`)
  - **Giờ tập trung** (opens Quick-Create as `Focus`)
  - **Vắng mặt** (opens Quick-Create as `OutOfOffice`)
  - **Lịch hẹn** (shows appointment status hint, matching the sidebar `Lịch hẹn +` control)
- Harden `clamp_popover_pos`, `show_tour_overlay`, and `bell_invitations_panel` so `clamp` bounds always satisfy `min <= max` and non-finite anchor rects fall back safely to the viewport center.
- Update the first-run tour step 1 text to reference "Tạo sự kiện".
- Add unit and UI regression tests covering `clamp_popover_pos` edge cases, repeated Create clicks (including with tour open and close/reopen cycles), and the split dropdown menu options.

## Capabilities

- No behavioral spec changes (`skip_specs: true`; UI stability fix and label/menu clarity preserving existing specifications).

## Impact

- `apps/desktop/src/widgets/mod.rs`
- `apps/desktop/src/widgets/popovers.rs`
- `apps/desktop/src/widgets/help.rs`
- `apps/desktop/src/widgets/d3.rs`
- `apps/desktop/src/app.rs`
- `apps/desktop/tests/ui_tests.rs`

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab VietCalendar: row 22 (Desktop UI / egui client).
- WBS (`WBS & Gantt`): 7.7 (Desktop client).

## Non-Goals

No backend API changes and no changes to the event editor or booking page backend implementation.
