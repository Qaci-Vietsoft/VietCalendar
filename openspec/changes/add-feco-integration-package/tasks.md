## 1. F-Eco manifest and packaging scripts

- [ ] 1.1 Create `integrations/f-eco/f-app.toml` with minimal scopes, permissions, metadata, and `windows/x64` + `macos/arm64` platform entries.
- [ ] 1.2 Add build/pack scripts that bundle `LICENSE` and `SOURCE.txt`, verify OS code signatures, and run `f-dev validate` and `f-dev pack`.
- [ ] 1.3 Add a CI workflow job validating `f-app.toml` on PRs and building/signing/publishing release archives on version tags.

## 2. Staging and production hosting

- [ ] 2.1 Add staging and production deployment configs and `.env.example` templates separating databases, F-Eco OIDC clients, webhook secrets, and SMTP settings.
- [ ] 2.2 Verify `/healthz`, HTTPS cookie flags, and web build serving in both staging and production configurations.
