## 1. Reproduce and fix duplicate egui widget IDs

- [x] 1.1 Add a UI regression test in `apps/desktop/tests/ui_tests.rs` that reproduces overlapping all-day and timed occurrences sharing the same `instance_key` and fails before the fix.
- [x] 1.2 Key interactive chip IDs in `apps/desktop/src/views/time_grid.rs` and `apps/desktop/src/views/month.rs` by `calendar_id`, `event_id`, `instance_key`, and date so overlapping chips always get unique widget IDs.
- [x] 1.3 Verify `cargo fmt`, `cargo clippy --workspace --locked --all-targets -- -D warnings`, `cargo test --workspace --locked`, and `openspec validate --all --strict` pass.
