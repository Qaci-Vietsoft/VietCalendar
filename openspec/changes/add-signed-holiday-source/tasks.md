## 1. Signed bundle schema and 2026–2027 dataset

- [ ] 1.1 Define the signed holiday bundle schema and create a verified baseline bundle covering 2026 and 2027 (including Tết 2027 holidays and make-up days) with Ed25519 signature tooling.
- [ ] 1.2 Add `GET /holidays/status` and source metadata to `docs/api-contract.yaml` and update the Rust client as needed.

## 2. Verification and runtime integration (`apps/api-rs`)

- [ ] 2.1 Implement Ed25519 signature and monotonic-version verification for embedded and remote HTTPS holiday bundles.
- [ ] 2.2 Merge active verified bundle entries into `/almanac` and `availability.rs` working-day overrides, preserving org `day_adjustment` precedence.
- [ ] 2.3 Add Rust tests verifying valid signature acceptance, tampered payload rejection, downgrade rejection, and Tết 2027 holiday/make-up resolution.
