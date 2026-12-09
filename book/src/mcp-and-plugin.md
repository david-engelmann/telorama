# MCP Server & Plugin

`telorama-mcp` speaks JSON-RPC 2.0 over stdio and supports both the `2025-06-18` legacy initialization handshake and the `2026-07-28` modern envelope (`server/discover`, `resultType`, `io.modelcontextprotocol/serverInfo`, and cache hints).

## Quick configuration (`.mcp.json`)

Install `telorama-mcp` (`cargo install telorama-mcp` or `cargo binstall telorama-mcp`) and print client config snippets with `telorama mcp-config [claude-code|claude-desktop|codex|cursor]`:

```sh
telorama mcp-config claude-desktop
```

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
- `render_scene` — renders a scene to deterministic SVG (including `token_burn` views), returning the triple contract (`content` text summary for the model, `structuredContent` summary + ranked findings, and `_meta["telorama/svg"]` for the view).
- `session_run` — adapts a session export (`claude_code`, `codex`, `claude_code_jsonl`, `codex_jsonl`, `genai`, `openinference`) into canonical `AgentRun` JSON + findings.
- `session_frames` — builds the turn-by-turn frame stream (`_meta["telorama/frames"]`).
- `incident_scene` — composes and renders the four-panel incident template from traces (plus overlapping session if provided).
- `discover_sessions` — scans standard local Claude Code (`~/.claude/projects/*/*.jsonl`) and Codex (`~/.codex/sessions/**/rollout-*.jsonl`) session directories newest-first so an agent can locate recent transcripts autonomously.
- `inspect_latest_session` — reads, adapts, investigates, and renders the newest discovered local session directly into SVG + structured findings (optional `--burn` / `token_burn` mode).
- `diff_telemetry` — compares baseline vs. candidate OTLP traces or agent sessions, returning structured regression deltas plus a side-by-side diff SVG.
- `scene_panel_detail` — app-only drill-down tool (`visibility: ["app"]`) kept out of model context so UI panel inspection costs zero tokens.

## Interactive MCP Apps view (`ui://telorama/scene`)

Hosts that support MCP Apps (SEP-1865) render `VIEW_HTML` inside a sandboxed iframe with `connect-src 'none'`. The view includes frame stepping (`Previous`/`Next` + keyboard arrows), zoom controls (`-`, `Fit`, `+`), `Copy SVG`, `Download SVG`, clickable panel drill-down pills (calling app-only `scene_panel_detail`), and a `Look here first` findings strip with evidence and exemplar chips.

## Multi-client plugin manifests

Root `.claude-plugin/`, `.codex-plugin/`, and `.cursor-plugin/` manifests (together with `plugin/` and synced `skills/telorama/SKILL.md`) register `telorama-mcp` and guide agents on when to choose a waterfall, service map, Sankey, heatmap, flame graph, agent run, `token_burn`, agent state card, regression diff, or incident composition.

![Agent state panel drawn from an active worker report](media/agent-state.png)
