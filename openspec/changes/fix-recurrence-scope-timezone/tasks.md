## 1. Tests

- [x] 1.1 Failing tests through the form, the local store and the grid for both faults

## 2. Implementation

- [x] 2.1 Series edit rule in `vietcal-core`, used by the store and the V-Eco client
- [x] 2.2 Form shows the clicked occurrence and uses the selected zone
- [x] 2.3 Undo by stored revision
- [x] 2.4 `.ics` export for device calendars, midnight end, unchanged repeat rule

## 3. Verification

- [x] 3.1 Build, tests of changed packages, `openspec validate --all --strict`
- [x] 3.2 Check both faults in the app on a private X display

## 4. Review findings

- [x] 4.1 Failing tests for the review findings
- [x] 4.2 Wait for the occurrence; "following" fixes; undo of pulled events; offline queue; `TZ` detection

