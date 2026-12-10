# Change: Add Vietnamese natural-language quick-create via pluggable on-device AI provider

## Why

Wave 1 (MVP→Beta) calls for natural-language event quick-create in Vietnamese (e.g., `"Họp nhóm thứ 5 tuần sau 9h30 đến 11h phòng 302"`), while VietSoft cross-suite rules strictly require that AI features work only as plug-ins (local on-device small model, user-supplied API key, or MCP) with zero third-party code execution.

## What Changes

- Define a strict, data-only `NlEventParser` plug-in interface returning a validated JSON draft (`title`, `start`, `end`, `allDay`, `timezone`, `location`, `repeat`, `lunarRule`) — never executing model-generated code or arbitrary tool scripts.
- Implement three provider modes selectable in Settings (disabled by default until enabled by the user):
  1. **Local on-device small model** (default desktop option, running locally via an OpenAI-compatible local inference endpoint or bundled small-model runtime in `apps/desktop` with zero cloud egress).
  2. **User-supplied API key** (user configures their own endpoint and key stored in OS keychain).
  3. **MCP** (connecting to a user-configured MCP server exposing a structured calendar-parse prompt/resource).
- Add a deterministic rule-based Vietnamese date/time fallback parser so basic phrases work offline even when no model is installed.
- Integrate into the desktop quick-create popover with a preview-and-confirm step (never silently saving unreviewed AI output).

## Capabilities

- **Modified:** `egui-desktop-client`

## Impact

- `apps/desktop`: optional local model runtime / local endpoint bridge and OS keychain storage for user API keys.
- `apps/desktop` and `crates/vietcal-core`: natural-language input bar, deterministic Vietnamese fallback parser, preview-and-confirm form, and AI plug-in provider settings.

## Traceability

- App: VietCalendar.
- VS-FEAT-01, tab [VietCalendar](https://drive.google.com/uc?export=download&id=1QKm-8-n4K8o38LI1dzFAY5KYYl3Nr3Cw): row 4 (Home — Vietnamese natural-language quick-create).
- WBS (`WBS & Gantt`): 7.2 (Home).
- Related ADR: [Desktop ADR](../../../docs/adr/0002-egui-desktop-client.md).

## Non-Goals

No built-in cloud AI service, no third-party code execution, no auto-saving unreviewed drafts, and no AI scheduling or summaries (row 24).
