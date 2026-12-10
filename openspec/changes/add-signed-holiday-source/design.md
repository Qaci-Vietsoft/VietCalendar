# Design: Digitally-Signed Holiday & Make-Up Day Source

## Bundle Format & Verification

- Payload: canonical JSON containing `schemaVersion`, `bundleVersion` (monotonic integer), `publishedAt` (RFC 3339), `validYears` (e.g. `[2026, 2027]`), and `entries` (`date`, `kind`: `holiday` | `compensatory_off` | `makeup_workday`, `nameVi`, `nameEn`, `decreeRef`).
- Signature: Ed25519 signature over the exact UTF-8 payload bytes, distributed alongside the payload (`.json` + `.sig`).
- Trust anchor: pinned Ed25519 public key(s) compiled into `apps/api-rs` (supporting key rotation via a small keyset).
- Rollback protection: reject any bundle whose `bundleVersion` is less than the currently active verified bundle.

## Precedence & Offline Resilience

1. Verified signed official bundle provides nationwide holidays and make-up working days (including Tết 2027).
2. Organization admin `day_adjustment` rows override the official bundle for that organization on matching dates.
3. If the remote HTTPS source is unreachable or serves an invalid signature, VietCalendar logs a warning and continues using the last verified bundle (or embedded baseline).
