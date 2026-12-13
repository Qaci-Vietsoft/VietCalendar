## 1. Reproduce and harden Create button / popover positioning

- [x] 1.1 Add unit tests for `clamp_popover_pos` (compact/offset screen and `Rect::NOTHING` anchor) and UI tests for repeated Create clicks and split menu options that fail before the fix.
- [x] 1.2 Fix `clamp_popover_pos`, `show_tour_overlay`, and `bell_invitations_panel` so `f32::clamp` never panics and non-finite anchors fall back safely.
- [x] 1.3 Replace the double-registered `+ Tạo` button with a VietSoft Design System split CTA (`+ Tạo sự kiện` + dropdown arrow menu for `Sự kiện`, `Giờ tập trung`, `Vắng mặt`, `Lịch hẹn`) and update tour copy.
- [x] 1.4 Verify `cargo fmt`, `cargo clippy --workspace --locked --all-targets -- -D warnings`, `cargo test --workspace --locked`, `openspec validate --all --strict`, and live desktop app screenshots.
