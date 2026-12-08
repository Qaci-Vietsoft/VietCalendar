# Design: Pluggable Vietnamese NL Quick-Create

## Cross-Suite AI Guardrails

- **No built-in hosted AI service:** VietCalendar ships no hardcoded vendor API keys and sends zero user text to any remote AI service unless the user explicitly configures their own API key or MCP server.
- **No third-party code execution:** Provider outputs are parsed strictly as JSON against a static schema (`NlEventDraft`) and validated before populating the `QuickCreate` form. No eval, script execution, or dynamic plugin code loading is permitted.
- **Human in the loop:** Parsed results always populate the quick-create preview for user review and confirmation before calling `POST /events`.

## Provider Resolution Order

1. User-selected provider in Settings: `local_model` (on-device small model), `user_api_key`, `mcp`, or `rule_only` (deterministic Vietnamese parser).
2. If the selected model provider is unavailable or times out (>3s), gracefully fall back to the deterministic Vietnamese date/time parser and notify the user.
