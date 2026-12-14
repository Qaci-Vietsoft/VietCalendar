## ADDED Requirements

### Requirement: Digitally-signed yearly Vietnamese holiday source
**Đợt:** MVP

VietCalendar SHALL load Vietnamese statutory holidays, compensatory days off, and make-up working days (including Tết 2027) from an Ed25519-signed bundle, MUST verify the cryptographic signature and monotonic bundle version before activating any update, and SHALL retain the last verified bundle if a remote update fails verification.

#### Scenario: Reject tampered holiday bundle

- **WHEN** the holiday refresher fetches a bundle whose payload does not match its Ed25519 signature or has a lower `bundleVersion` than the active bundle
- **THEN** the server rejects the update, logs a verification error, and continues serving the previously verified bundle.

#### Scenario: Surface Tết 2027 holiday and make-up day

- **WHEN** a client queries `/almanac` or availability for dates in the verified 2027 bundle
- **THEN** Tết 2027 statutory holidays and any configured make-up working days are reflected in labels and working-day calculations unless overridden by an org `day_adjustment`.
