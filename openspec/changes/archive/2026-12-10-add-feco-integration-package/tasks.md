## Delivered in the PoC

- [x] Add `apps/desktop/f-app.toml` with F-Eco scopes, network permission and Windows and macOS platform entries.
- [x] Add `apps/desktop/scripts/package-feco.sh` to stage platform binaries, license and icons, and run `f-dev validate` and `f-dev pack` when available for the applicable targets.

## Deferred work

- Include a generated `SOURCE.txt`, verify OS signatures and notarization, and verify signed release packages.
- Add release CI for manifest validation, signing and publishing.
- Add isolated staging and production API deployment templates and verify HTTPS, demo-seed and local-auth settings.
