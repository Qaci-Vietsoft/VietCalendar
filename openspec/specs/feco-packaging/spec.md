# feco-packaging Specification

## Purpose

Defines the desktop manifest and the packaging script used to prepare VietCalendar for distribution through F-Launcher.

## Requirements

### Requirement: F-Eco manifest and PoC packaging
**Đợt:** MVP

VietCalendar SHALL maintain a desktop `f-app.toml` manifest with Windows and macOS entries, required `profile` and `email` scopes, optional `locale` scope and user-facing descriptions. The packaging script SHALL stage the desktop binary, license and icons, and invoke the applicable F-Eco validation and packaging commands when `f-dev` is available.

#### Scenario: Package a supported desktop target

- **WHEN** the packaging script stages a Windows or macOS target with `f-dev` available
- **THEN** it stages the desktop binary, license and icons, validates the manifest and invokes `f-dev pack`.
