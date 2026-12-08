## 1. Schema, deterministic parser, and plug-in interface

- [ ] 1.1 Define the strict `NlEventDraft` JSON schema and deterministic Vietnamese date/time parser (relative days, Vietnamese weekdays, `XhYY`, lunar date hints like `mùng 1`, `rằm`) in `packages/shared`.
- [ ] 1.2 Implement the plug-in provider abstraction (`local_model`, `user_api_key`, `mcp`, `rule_only`) ensuring data-only JSON responses with no code execution.

## 2. Desktop local-model bridge and QuickCreate UI

- [ ] 2.1 Add desktop and web settings plus OS keychain storage for user-supplied API keys or local model endpoint configuration in `apps/desktop` and `apps/web/src/components/SettingsDialog.tsx`.
- [ ] 2.2 Add natural-language input mode with preview-and-confirm flow in `apps/web/src/components/QuickCreate.tsx`.
- [ ] 2.3 Add unit tests for Vietnamese phrase parsing, malformed model output rejection, and fallback to deterministic parsing.
