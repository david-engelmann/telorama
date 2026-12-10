---
name: telorama
description: Render OpenTelemetry traces, service health, latency, profiles, and agent sessions as deterministic diagrams with the telorama MCP server or CLI. Use when telemetry data is better answered by an honest picture than prose, when an incident needs a composed first scene, or when an agent session run belongs on a timeline.
---

# Telorama

Telorama turns telemetry into deterministic SVG and MCP Apps scenes paired with ranked findings (`Look here first`). A scene is a small validated JSON spec that names its data sources, panels, and the question it answers. Every number on a rendered panel derives directly from the telemetry in Rust and fails validation rather than printing an unearned claim.

## Zero-config CLI commands

When working directly in a shell without writing a scene spec JSON first:

- `telorama sessions [--limit <N>] [--json]`: discover recent local Claude Code (`~/.claude/projects/*/*.jsonl`) and Codex CLI (`~/.codex/sessions/**/rollout-*.jsonl`) transcripts
- `telorama trace <traces.json> [--out <out.svg|out.html|->] [--theme light|dark]`: exemplar waterfall + p95 latency stat + RED row
- `telorama map <traces.json> --out <out.svg|out.html|-> [--theme light|dark]`: cross-service dependency graph + RED summary
- `telorama sankey <traces.json> --out <out.svg|out.html|-> [--theme light|dark]`: conserved call-depth flow with `other` residual bucket
- `telorama heatmap <traces.json> --out <out.svg|out.html|-> [--theme light|dark]`: latency distribution over explicit second buckets
- `telorama profile <stacks.txt> --out <out.svg|out.html|-> [--sample-type cpu]`: sampled flame graph verified against exact stack total
- `telorama agent (<session-file> | --latest) [--dialect auto] [--cost-attr <attr>] [--prices <file.json>] [--fail-over-usd <usd>] --out <out.svg|out.html|-> [--frames | --burn]`: canonical run timeline, `token_burn` chart, or per-turn framebook across all 6 session formats (`claude_code`, `codex`, `claude_code_jsonl`, `codex_jsonl`, `genai`, `openinference`, or `auto`)
- `telorama diff <before> <after> [--cost-attr <attr>] [--prices <file.json>] [--fail-on-regression] --out <diff.svg|diff.html|diff.json|->`: percentile, error, cost, cache, and tool-error regression diff (exit code `2` on regression)
- `telorama share <input> [--cost-attr <attr>] [--prices <file.json>] [--fail-over-usd <usd>] --out <dir>`: emit paired `scene-light.svg`, `scene-dark.svg`, zero-script `scene.html`, paste-ready PR `summary.md`, and machine-readable `findings.json` (`docs/findings-schema.md`)
- `telorama incident --traces <traces.json> --render <out.svg|out.html>`: automated 4-panel incident triage composition

## MCP tools

- `validate_scene` checks a scene spec against the JSON Schema and honesty rules before rendering. Run it first whenever authoring a scene spec by hand.
- `inspect_traces` summarizes an OTLP trace export (span/trace counts, time window, and per-service error breakdown).
- `render_scene` renders a scene and returns the triple contract: a concise text answer for the model, compact `structuredContent` summary + ranked findings, and `_meta["telorama/svg"]` for MCP Apps hosts.
- `session_run` adapts an agent session export into the canonical run model and returns it as JSON (`auto` detects OTLP logs, native Claude Code / Codex JSONL transcripts, GenAI spans, and OpenInference spans).
- `session_frames` builds the turn-by-turn live frame stream (`_meta["telorama/frames"]`), one complete scene per turn boundary where frame *k* is a pure function of turns 1..*k*. The view steps cleanly by replacement.
- `incident_scene` composes the incident template from a trace export and returns the triple contract plus the composed scene spec.
- `discover_sessions` scans bounded local AI session roots (`~/.claude/projects`, `~/.codex/sessions`, or an explicit `dir`) and returns paths, session IDs, dialects, sizes, and timestamps.
- `inspect_latest_session` loads the newest discovered transcript (or explicit `path`) and returns an interactive `agent` or `token_burn` SVG scene + `Look here first` findings.
- `diff_telemetry` compares two OTLP trace exports or two agent sessions and renders an Okabe-Ito regression diff SVG alongside structured delta tables.
- `scene_panel_detail` is app-only (`visibility: ["app"]`) for interactive drill-down in MCP Apps views without adding bulk telemetry into model context.

## When to render what

- **Single trace**: use `waterfall` (critical path + errors highlighted) paired with `stat` (`p95`, never average).
- **Service health & topology**: use `red_row` + `service_map`. Map edges exist strictly where a parent span belongs to another service in the same trace.
- **Call-depth conservation**: use `sankey` with an explicit `residual` bucket for missing parents or cycles.
- **Latency distributions**: use `heatmap` with explicit `le` histogram bucket edges on the data source.
- **Profiles**: use `flame` with exact declared `sample_count` matching the folded stack input.
- **Agent sessions**: normalize **Claude Code** (OTLP logs + span fusion or native `.jsonl`), **Codex** (OTLP logs or native rollout `.jsonl`), **GenAI**, and **OpenInference** exports into `agent_run` or `token_burn` panels.
- **Worker status**: use `agent_state` with non-empty `agent`, `doing`, and `why` (plus optional `waiting_on` / `next`).
- **Incidents**: call `incident_scene` first rather than hand-authoring under pressure.

## Machine-enforced honesty rules

1. Headlines, provenance (`generated_by` + `question`), explicit queries/trace IDs, and sampling state (`unsampled`, `sampled`, or `unknown`) are mandatory.
2. Duration stats allow percentiles (`p50`, `p95`, `p99`), counts, rates, error ratios, or `last`; never averages.
3. Cost is reported from the dialect (`Claude Code` OTLP logs) or estimated using telorama's dated pricing table (`Codex`, `GenAI`, `OpenInference`, native JSONL). Unpriced models stay explicitly named with their cost excluded rather than zeroed.
4. Color (`Okabe-Ito`) is never the sole signal: error spans carry bold `· error` labels.
5. Zero outbound network calls and zero script fetches in all views (`ui://telorama/scene`).

## Hosts

MCP Apps hosts render interactive SVG, findings evidence chips, SVG copy/download, zoom, and frame stepping in `ui://telorama/scene`. Terminal hosts (Claude Code, Codex CLI) consume the concise text answer and `structuredContent` directly, or write standalone zero-script HTML pages via `render-html` / `--html`.
