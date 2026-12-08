# MCP Server & Plugin

`telorama-mcp` speaks JSON-RPC 2.0 over stdio and supports both the `2025-06-18` legacy initialization handshake and the `2026-07-28` modern envelope (`server/discover`, `resultType`, `io.modelcontextprotocol/serverInfo`, and cache hints).

## Quick configuration (`.mcp.json`)

Install `telorama-mcp` (`cargo install telorama-mcp`) and register it in any MCP-capable host:

```json
{
  "mcpServers": {
    "telorama": {
      "command": "telorama-mcp"
    }
  }
}
```

## Tools & the triple contract

- `validate_scene` — checks a scene spec JSON against the schema and honesty rules.
- `inspect_traces` — summarizes an OTLP trace export (span/trace counts, time window, per-service error breakdown).
- `render_scene` — renders a scene to deterministic SVG, returning the triple contract (`content` text summary for the model, `structuredContent` summary + ranked findings, and `_meta["telorama/svg"]` for the view).
- `session_run` — adapts a session export (`claude_code`, `codex`, `genai`, `openinference`) into canonical `AgentRun` JSON + findings.
- `session_frames` — builds the turn-by-turn frame stream (`_meta["telorama/frames"]`).
- `incident_scene` — composes and renders the four-panel incident template from traces (plus overlapping session if provided).
- `scene_panel_detail` — app-only drill-down tool (`visibility: ["app"]`) kept out of model context so UI panel inspection costs zero tokens.

## Interactive MCP Apps view (`ui://telorama/scene`)

Hosts that support MCP Apps (SEP-1865) render `VIEW_HTML` inside a sandboxed iframe with `connect-src 'none'`. The view includes frame stepping (`Previous`/`Next` + keyboard arrows), zoom controls (`-`, `Fit`, `+`), `Copy SVG`, and a compact `Look here first` findings strip populated directly from `structuredContent.investigation`.

## Claude Code plugin

The `plugin/` directory in the repository packages `telorama-mcp` together with `skills/telorama/SKILL.md` so an agent knows when to choose a waterfall, service map, Sankey, heatmap, flame graph, agent run, agent state card, or incident composition.

![Agent state panel drawn from an active worker report](media/agent-state.png)
