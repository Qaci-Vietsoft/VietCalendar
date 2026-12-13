# Change: Fix sign-in card shifting right after pressing the F-Eco login button

## Why

On the desktop sign-in screen, pressing "Đăng nhập bằng F-Eco" shows an error or a pending status line. These lines were laid out without wrapping, so a long message widened the centered sign-in card and pushed the whole card to the right.

## What Changes

- Wrap `vs_message` text and the sign-in status line inside the available width, so the 380px card keeps its size and stays centered.
- Add regression tests that fail before the fix: the card's horizontal position must not change when an F-Eco error or pending status appears.

## Capabilities

- No behavioral spec changes (`skip_specs: true`; layout bug fix preserving existing specifications).

## Impact

- `apps/desktop/src/widgets/vs.rs`
- `apps/desktop/src/app.rs`
- `apps/desktop/src/app/tests.rs`

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab VietCalendar: row 22 (Desktop UI / egui client).
- WBS (`WBS & Gantt`): 7.7 (Desktop client).

## Non-Goals

No change to the authentication flow or API.
