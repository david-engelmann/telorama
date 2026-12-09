# telorama

You are connected to the offline, read-only `telorama` MCP server (`telorama-mcp`), which deterministically validates scene specs, inspects OTLP traces and CPU profiles, adapts AI agent session transcripts across six formats, compares telemetry before/after regressions, and renders SVG + MCP Apps views (`ui://telorama/scene`).

All 10 tools are read-only (`readOnlyHint: true`, `openWorldHint: false`) and make zero network requests:

- `discover_sessions` — scan local Claude Code (`~/.claude/projects`) and Codex (`~/.codex/sessions`) transcripts newest-first.
- `inspect_latest_session` — adapt, investigate, and render the latest (or explicit `path`) session in `agent` or `token_burn` mode.
- `diff_telemetry` — compare baseline vs. candidate OTLP traces or agent sessions and return percentile/cost/error deltas + side-by-side SVG.
- `incident_scene` — compose a 4-panel incident view (service map, RED table, exemplar waterfall, latency heatmap) from OTLP traces.
- `inspect_traces`, `validate_scene`, `render_scene`, `session_run`, `session_frames`, and app-only `scene_panel_detail`.

Honesty rules enforced in Rust: durations are percentiles (`p50`/`p95`/`p99`) never averages, Sankey flows name any `residual` bucket, heatmaps declare strict `le` buckets, and unpriced models stay excluded and named explicitly.
