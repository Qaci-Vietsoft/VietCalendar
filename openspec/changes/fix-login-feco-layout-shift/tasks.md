## 1. Reproduce and fix the layout shift

- [x] 1.1 Add regression tests in `apps/desktop/src/app/tests.rs` that fail before the fix (card x-position changes when the F-Eco error or pending status appears).
- [x] 1.2 Wrap `vs_message` and the sign-in status label inside the available width.
- [x] 1.3 Verify `cargo fmt`, `cargo clippy --workspace --locked --all-targets -- -D warnings`, `cargo test --workspace --locked`, and `openspec validate --all --strict` pass.
