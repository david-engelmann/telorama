# CLI Reference

```text
Zero-config commands (--out defaults to stdout; use --out - for stdout):
  telorama trace <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
  telorama map <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
  telorama sankey <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
  telorama heatmap <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
  telorama profile <stacks.txt> [--out <out.svg|out.html|->] [--sample-type <type>] [--theme light|dark] [--html]
  telorama agent (<session-file> | --latest [--dir <path>]) [--spans <spans.json>] [--dialect <dialect>] [--burn] [--out <out.svg|out.html|->] [--theme light|dark] [--html] [--frames]
  telorama diff <before> <after> [--theme light|dark] [--html] [--json] [--fail-on-regression] [--out <diff.svg|diff.html|->]
  telorama share <input> --out <dir> [--dialect auto|...] [--mode auto|...]
  telorama incident --traces <traces.json> [--session-logs <logs>] [--session-spans <spans.json>] [--dialect <dialect>] [--theme light|dark] [--out <scene.json>] [--render <out.svg|out.html|->] [--html]

Discovery & setup:
  telorama sessions [--limit <N>] [--dir <path>] [--json]
  telorama mcp-config [claude-code|claude-desktop|codex|cursor]

Scene & session pipeline:
  telorama inspect <traces.json>
  telorama validate <scene.json>
  telorama render --scene <scene.json> [--traces <traces.json>] [--profile <stacks.txt>] [--session-logs <logs>] [--session-spans <spans.json>] [--dialect <dialect>] [--state <state.json>] [--theme light|dark] --out <scene.svg|->
  telorama render-html --scene <scene.json> [...] [--theme light|dark] --out <scene.html|->
  telorama session (--logs <logs> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>]
  telorama frames (--logs <logs> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>] [--theme light|dark] --out <frames.jsonl> [--html <framebook.html>]
  telorama schema
```

All rendering commands accept `--theme light|dark` and emit zero-script standalone HTML whenever `--html` or a `.html` output extension is supplied. Zero-config commands stream to stdout when `--out` is omitted or `-`. Session commands accept `--dialect auto` (default), `claude_code`, `codex`, `claude_code_jsonl`, `codex_jsonl`, `genai`, or `openinference`.

## Subcommands & examples

- **`sessions` / `agent --latest`** — discovers local Claude Code (`~/.claude/projects/*/*.jsonl`) and Codex (`~/.codex/sessions/**/rollout-*.jsonl`) sessions newest-first and renders the latest transcript without copying UUID file paths:

```sh
telorama sessions --limit 5
telorama agent --latest --html > latest.html
```

- **`mcp-config`** — prints ready-to-use `telorama-mcp` configuration snippets for `claude-code`, `claude-desktop`, `codex`, or `cursor`.
- **`trace` / `map` / `sankey` / `heatmap` / `profile`** — zero-config diagram composition straight from telemetry exports:

```sh
telorama trace tests/fixtures/otel-demo-checkout.json > trace.svg
telorama map tests/fixtures/otel-demo-checkout.json --theme dark --out map.html
telorama profile tests/fixtures/profiles/checkout-cpu.txt --out flame.svg
```

- **`agent`** — auto-detects OTLP session exports or native Claude Code / Codex JSONL transcripts and writes either an SVG/HTML timeline, (`--burn`) a turn-by-turn token burn & cumulative spend chart, or (`--frames`) a themed static framebook:

```sh
telorama agent tests/fixtures/agents/claude-code-native.jsonl --out run.svg
telorama agent tests/fixtures/agents/claude-code-native.jsonl --burn --out burn.svg
telorama agent tests/fixtures/agents/codex-rollout-native.jsonl --frames --theme dark --out frames.html
```

- **`diff`** — compares baseline and candidate OTLP traces or agent sessions side by side, highlighting percentile (`p50`/`p95`/`p99`), error rate, cache-hit, tool-error, and spend deltas (`--json`, `--html`, or `--fail-on-regression` exiting `2` on regression):

```sh
telorama diff tests/fixtures/single-service-api.json tests/fixtures/otel-demo-checkout.json --out diff.svg
telorama diff baseline-session.jsonl candidate-session.jsonl --fail-on-regression --html --out diff.html
```

<div class="theme-img-light">
  <img alt="Before vs. after trace regression diff rendered by telorama diff" src="media/diff.png">
</div>
<div class="theme-img-dark">
  <img alt="Before vs. after trace regression diff in dark theme rendered by telorama diff" src="media/diff-dark.png">
</div>

- **`share`** — generates a complete PR-ready review bundle inside `--out <dir>`: paired `scene-light.svg`, `scene-dark.svg`, standalone zero-script `scene.html`, and paste-ready GitHub Pull Request Markdown `summary.md` (`<picture>` dark/light switcher, KPI table, and collapsible findings with exemplars):

```sh
telorama share tests/fixtures/otel-demo-checkout.json --out ./pr-preview
```

- **`inspect`** — summarizes span counts, trace counts, time window, and per-service errors.
- **`validate`** — checks a scene spec against the JSON Schema and honesty rules.
- **`render` / `render-html`** — renders a scene spec deterministically with ranked `Look here first` findings.
- **`session` / `frames`** — normalizes an agent session to canonical JSON or writes per-turn JSONL + static framebooks.
- **`incident`** — composes an incident scene JSON from traces (plus optional overlapping session) and renders SVG/HTML with `--render`.
- **`schema`** — prints the canonical scene spec JSON Schema (`telorama schema > scene.schema.json`).
