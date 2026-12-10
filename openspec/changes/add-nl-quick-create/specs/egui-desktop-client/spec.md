## ADDED Requirements

### Requirement: Vietnamese natural-language quick-create via plug-in AI
**Đợt:** Beta

The quick-create UI SHALL accept Vietnamese natural-language event descriptions and produce a reviewable event draft using a user-selected plug-in provider (on-device small model, user-supplied API key, MCP, or deterministic local parser). The parser MUST accept only structured JSON draft data, MUST NOT execute third-party code, and MUST require user confirmation before creating the event.

#### Scenario: Parse Vietnamese phrase with local provider and confirm

- **WHEN** a user enters `"Họp nhóm thứ 5 tuần sau 9h30 đến 11h"` in Quick Create
- **THEN** the active provider (or deterministic fallback) populates a preview draft with the title, date, and 09:30–11:00 range in the user's timezone for confirmation before saving.

#### Scenario: Reject invalid or unsafe provider output

- **WHEN** an AI provider returns non-JSON or out-of-schema output
- **THEN** VietCalendar discards the response without executing it, falls back to the deterministic parser, and shows a Vietnamese notice.
