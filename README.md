<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/telorama-lockup-dark.svg">
    <img alt="telorama" src="docs/media/telorama-lockup-light.svg" height="58">
  </picture>
  <p><strong>OpenTelemetry visualization engine in Rust. Turns OTLP traces, CPU profiles, and AI agent sessions into deterministic SVG and MCP Apps diagrams with ranked findings.</strong></p>
  <p>
    <a href="https://david-engelmann.github.io/telorama/"><img src="https://img.shields.io/badge/docs-handbook-0072B2.svg" alt="Handbook"></a>
    <a href="https://crates.io/crates/telorama"><img src="https://img.shields.io/crates/v/telorama.svg" alt="crates.io version"></a>
    <a href="https://docs.rs/telorama-scene"><img src="https://docs.rs/telorama-scene/badge.svg" alt="docs.rs"></a>
    <a href="https://github.com/david-engelmann/telorama/actions/workflows/ci.yml"><img src="https://github.com/david-engelmann/telorama/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
    <a href="https://crates.io/crates/telorama"><img src="https://img.shields.io/crates/l/telorama.svg" alt="licence"></a>
    <a href="https://registry.modelcontextprotocol.io/v0/servers?search=telorama"><img src="https://img.shields.io/badge/MCP_Registry-active-0072B2.svg" alt="Official MCP Registry"></a>
    <a href="https://glama.ai/mcp/servers/@david-engelmann/telorama"><img src="https://img.shields.io/badge/Glama-MCP_Server-009E73.svg" alt="Glama MCP Server"></a>
    <a href="https://hol.org/registry/plugins/david-engelmann%2Ftelorama"><img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fhol.org%2Fapi%2Fregistry%2Fbadges%2Fplugin%3Fslug%3Ddavid-engelmann%252Ftelorama%26metric%3Drelease" alt="HOL Registry"></a>
  </p>
  <p>
    <a href="https://david-engelmann.github.io/telorama/">Handbook</a> ·
    <a href="https://david-engelmann.github.io/telorama/gallery/">Live Gallery</a> ·
    <a href="https://david-engelmann.github.io/telorama/viewer/">Verdict Studio</a> ·
    <a href="https://david-engelmann.github.io/telorama/viewer/#sandbox">Live WASM Sandbox</a> ·
    <a href="examples/README.md">Examples</a> ·
    <a href="plugin/README.md">MCP &amp; Plugin</a> ·
    <a href="docs/INVARIANTS.md">Invariants</a> ·
    <a href="docs/ROADMAP.md">Roadmap</a>
  </p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/frames-dark.gif">
    <img alt="A live agent session stepping through its frames, the whole picture replaced at each turn boundary" src="docs/media/frames.gif" width="880">
  </picture>
</p>

An AI agent describes the diagram it wants in a small structured document called a **scene spec**. `telorama` validates the spec against machine-enforced honesty rules, computes layout deterministically in Rust, ranks where an investigator should look first, and renders publication-grade diagrams for AI chats, pull requests, terminal exports, or static pages.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/media/how-it-works-dark.svg">
    <img alt="How telorama works: ingesting OTLP traces, profiles, and six agent session formats, validating honesty rules and ranking findings, and rendering for MCP Apps, SVG, HTML, and frame streams" src="docs/media/how-it-works-light.svg" width="880">
  </picture>
</p>

## Why telorama

Most observability MCP servers stop at raw JSON and links to an external UI, while generic chart servers wrap JavaScript libraries without OpenTelemetry semantics. `telorama` computes one set of derivations and serves both readers from it:

- **Deterministic diagrams for humans:** incident views, critical-path waterfalls, service maps with de-conflicted Bezier edges, conserved Sankey flows, real-bucket latency heatmaps, flame graphs, agent timelines, turn-by-turn token burn charts, baseline diffs, and agent state cards in light and dark themes.
- **Ranked evidence for agents:** every render computes a `Look here first` list ordered `errors` → `latency` → `fanout` → `wait` → `cost` → `thrash` → `cache`, backed by exact numbers and real exemplar IDs from the data.
- **Enforced telemetry rules:** duration stats allow percentiles only (never averages), Sankey flows account for missing parents or cycles in a named residual bucket, heatmaps use real histogram edges, unpriced models are excluded and named explicitly, and every panel records its source, query, window, and sampling state.
- **Offline and reproducible:** no HTTP client sits in the render path. Identical spec, data, and engine version always produce byte-identical SVG (`fnv1a64`), verified across 94 tracked invariants.

## Visual families at a glance

| Panel family | Input | Honesty guarantee |
| --- | --- | --- |
| `waterfall` | OTLP trace spans | Critical path (`CRISP`), exact self-time calculation, bold `· error` text markers alongside color |
| `service_map` | OTLP trace spans | Edges derived strictly from cross-service parent/child spans; longest-path layering & de-conflicted pills |
| `red_row` | OTLP trace spans | Counted on server spans where present; `p50`/`p95`/`p99` percentiles only and standing 5% error verdict threshold |
| `heatmap` | OTLP trace spans | Explicit strictly increasing `le` histogram edges declared on the data source; busiest cell names exemplar |
| `sankey` | OTLP trace spans | Conserves inflow/outflow across call depths; missing parents or cycles enter a named `residual` bucket |
| `flame` | Folded CPU stacks or spans | Declared sample type, floor, and exact sample count checked against folded input before rendering |
| `agent_run` | Agent logs / spans | Six session formats normalized (Claude Code OTLP/JSONL, Codex OTLP/JSONL, GenAI, OpenInference); permission-wait lead segments & TTFT ticks; unpriced models disclosed explicitly |
| `agent_state` | Agent state JSON | Refuses empty `doing` or `why` fields; shows `ACTIVE` / `WAITING` status and explicit blockers |
| `token_burn` | Agent logs / spans | Turn-by-turn stacked token volumes (`cache_read`, `cache_creation`, `input`, `output`) and cumulative USD burn |
| `stat` | OTLP trace spans | Percentiles (`p50`/`p95`/`p99`), counts, rates, or error ratios only; averages are rejected (`INV-2`) |

## Quickstart

Install prebuilt binaries (`telorama` + `telorama-mcp` on Linux and macOS), install via `cargo-binstall`, or build from crates.io:

```sh
# Prebuilt release binaries (verifies SHA256SUMS)
curl -fsSL https://raw.githubusercontent.com/david-engelmann/telorama/main/install.sh | sh

# Or via cargo-binstall
cargo binstall telorama telorama-mcp

# Or compile from source on crates.io
cargo install telorama telorama-mcp --locked

# Or via the generated Homebrew formula
brew install --formula packaging/homebrew/telorama.rb
```

### Zero-config one-liners (no hand-written spec needed)

Discover local AI sessions or inspect OTLP traces, folded profiles, and session transcripts directly. `telorama` validates, derives, ranks `Look here first` findings, and writes SVG/HTML to `--out` or streams cleanly to stdout:

```sh
# Discover recent local Claude Code & Codex sessions, then inspect the latest one
telorama sessions
telorama agent --latest --html > latest-session.html

# Render OTLP traces, profiles, or explicit session exports (omit --out to stream SVG/HTML to stdout)
telorama trace tests/fixtures/otel-demo-checkout.json --out trace.svg
telorama map tests/fixtures/otel-demo-checkout.json --theme dark --out map.html
telorama sankey tests/fixtures/otel-demo-checkout.json --out sankey.svg
telorama heatmap tests/fixtures/otel-demo-checkout.json --out heatmap.svg
telorama profile tests/fixtures/profiles/checkout-cpu.txt --out flame.svg
telorama agent tests/fixtures/agents/claude-code-native.jsonl > run.svg
telorama agent tests/fixtures/agents/claude-code-native.jsonl --burn --out burn.svg
telorama diff before.json after.json --fail-on-regression --out diff.svg
telorama share tests/fixtures/otel-demo-checkout.json --out ./pr-preview
```

`--dialect auto` automatically detects all six session formats: OTLP `claude_code` logs, OTLP `codex` logs, native `claude_code_jsonl` (`~/.claude/projects/*/*.jsonl`), native `codex_jsonl` (`~/.codex/sessions/**/rollout-*.jsonl`), `genai` spans, and `openinference` spans.

### Run against the checkout trace fixture

These commands run from a clone against the nine-span OpenTelemetry demo checkout trace:

```sh
git clone https://github.com/david-engelmann/telorama
cd telorama
cargo run -q -p telorama -- inspect tests/fixtures/otel-demo-checkout.json
cargo run -q -p telorama -- validate tests/fixtures/scenes/checkout_scene.json
cargo run -q -p telorama -- render --scene tests/fixtures/scenes/checkout_scene.json --traces tests/fixtures/otel-demo-checkout.json --out checkout.svg
```

Standard output captured on the pinned toolchain:

```text
spans: 9
traces: 1
window: 2026-11-16T14:30:00Z .. 2026-11-16T14:30:00Z
service checkout: 2 spans, 0 errors
service currency: 1 spans, 0 errors
service email: 1 spans, 1 errors
service frontend: 1 spans, 0 errors
service inventory: 1 spans, 0 errors
service payment: 1 spans, 0 errors
service product-catalog: 1 spans, 0 errors
service shipping: 1 spans, 0 errors
valid: Checkout trace 4bf92f35 (3 panels, 1 data sources)
wrote checkout.svg (20986 bytes, fnv1a64 c4c61c30ee1ec4ec)
```

Open `checkout.svg` to see the ranked findings strip, critical-path waterfall, p95 stat card, and RED summary row. See the [trace walkthrough](examples/trace-investigation.md) for a panel-by-panel breakdown.

### Connect via MCP, GitHub Actions, or AI client plugins

Print copy-pasteable config with `telorama mcp-config` (or register `telorama-mcp` in `.mcp.json` / install directly for **Claude Code** `.claude-plugin/`, **Codex** `.codex-plugin/`, or **Cursor** `.cursor-plugin/` using the bundled [`skills/telorama/SKILL.md`](skills/telorama/SKILL.md)). Beyond `validate_scene`, `render_scene`, `incident_scene`, `session_run`, and `session_frames`, MCP agents can autonomously run `discover_sessions`, `inspect_latest_session`, and `diff_telemetry`.

In CI workflows, embed `.github/actions/telorama/action.yml` to generate light/dark SVGs, step summaries, and `--fail-on-regression` gates directly:

```yaml
- uses: david-engelmann/telorama/.github/actions/telorama@main
  with:
    before: traces/baseline.json
    after: traces/candidate.json
    fail-on-regression: "true"
```

```sh
telorama mcp-config claude-code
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

## Showcase

### Incident composition (`incident_scene`)

Given a window of traces, `telorama` identifies the failing service, picks the longest erroring exemplar trace, and composes a service map, RED summary table, exemplar waterfall, and latency heatmap beneath a data-derived headline.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/incident-dark.png">
  <img alt="The incident scene telorama composes for the checkout window, headed by the ranked findings strip" src="docs/media/incident.png">
</picture>

### Agent run timelines across six session formats

`telorama` normalizes **Claude Code** (OTLP logs + span fusion or native `.jsonl` transcripts), **Codex** (OTLP logs or native rollout `.jsonl` with disclosed token pricing), **GenAI** semantic conventions, and **OpenInference** spans into one canonical run diagram with `--dialect auto` detection.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/agent-run-dark.png">
  <img alt="An agent run diagram with turns, model TTFT markers, permission waits, and subagent nesting" src="docs/media/agent-run.png">
</picture>

### Token burn & cumulative spend (`token_burn`)

`telorama agent --burn` renders turn-by-turn stacked token volumes (`cache_read`, `cache_creation`, `input`, and `output`) alongside cumulative USD cost so prompt-cache misses jump straight off the page.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/token-burn-dark.png">
  <img alt="Turn-by-turn token burn stacked bars and cumulative spend trendline" src="docs/media/token-burn.png">
</picture>

### Telemetry regression diff (`telorama diff`)

Compare baseline and candidate OTLP traces or agent sessions side by side in PR comments and CI gates (`--fail-on-regression` exits `2` on error, latency, tool-error, cost, or cache-hit regressions).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/diff-dark.png">
  <img alt="Side-by-side regression diff comparing baseline and candidate windows" src="docs/media/diff.png">
</picture>

### Agent state panels

Working agents report what they are doing, why, what they are waiting on, and what comes next. Entries with an empty action or empty reason are refused rather than drawing blank telemetry.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/agent-state-dark.png">
  <img alt="An agent state panel with ACTIVE and WAITING status badges" src="docs/media/agent-state.png">
</picture>

### Conserved Sankey flow & sampled flame graphs

Sankey diagrams stage spans by call depth and route unstageable or cyclic ancestry into a named residual bucket. Flame graphs verify declared sample counts against folded stacks before rendering.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/sankey-dark.png">
  <img alt="A conserved Sankey call-depth flow diagram across checkout services" src="docs/media/sankey.png">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/flame-dark.png">
  <img alt="A sampled CPU flame graph of the checkout service" src="docs/media/flame.png">
</picture>

Explore all 17 committed scenes in both light and dark themes in the [Live Gallery](https://david-engelmann.github.io/telorama/gallery/) ([static source](docs/gallery.html)), or step through recorded incident and session investigations frame-by-frame in the [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/) ([web source](web/README.md)).

## CLI & MCP server

Every diagram surface speaks the same scene spec and ranks the same findings over the same inputs:

```text
telorama sessions [--limit <N>] [--dir <path>] [--json]
telorama agent (<session-file> | --latest [--dir <path>]) [--spans <spans.json>] [--dialect auto|...] [--cost-attr <attr>] [--prices <prices.json>] [--fail-over-usd <usd>] [--out <out.svg|out.html|->] [--theme light|dark] [--html] [--frames | --burn]
telorama trace <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
telorama map <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
telorama sankey <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
telorama heatmap <traces.json> [--out <out.svg|out.html|->] [--theme light|dark] [--html]
telorama profile <stacks.txt> [--out <out.svg|out.html|->] [--sample-type <type>] [--theme light|dark] [--html]
telorama diff <before> <after> [--dialect <dialect>] [--cost-attr <attr>] [--prices <prices.json>] [--theme light|dark] [--html] [--json] [--fail-on-regression] [--out <diff.svg|diff.html|->]
telorama share <input> --out <dir> [--dialect auto|...] [--cost-attr <attr>] [--prices <prices.json>] [--fail-over-usd <usd>] [--mode auto|...]
telorama incident --traces <traces.json> [--session-logs <logs>] [--session-spans <spans.json>] [--dialect <dialect>] [--theme light|dark] [--out <scene.json>] [--render <out.svg|out.html|->] [--html]
telorama mcp-config [claude-code|claude-desktop|codex|cursor]
telorama inspect <traces.json>
telorama validate <scene.json>
telorama render --scene <scene.json> [--traces <traces.json>] [--profile <stacks.txt>] [--session-logs <logs>] [--session-spans <spans.json>] [--dialect <dialect>] [--state <state.json>] [--theme light|dark] --out <scene.svg|->
telorama render-html --scene <scene.json> [...] [--theme light|dark] --out <scene.html|->
telorama session (--logs <logs> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>]
telorama frames (--logs <logs> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>] [--theme light|dark] --out <frames.jsonl> [--html <framebook.html>]
telorama schema
```

`telorama-mcp` exposes the same engine over JSON-RPC stdio (supporting both `2025-06-18` and `2026-07-28` MCP revisions) with tools `validate_scene`, `inspect_traces`, `render_scene`, `session_run`, `session_frames`, `incident_scene`, `discover_sessions`, `inspect_latest_session`, `diff_telemetry`, and app-only `scene_panel_detail` linked to the self-contained `ui://telorama/scene` MCP Apps view (with findings evidence chips, clickable panel drill-down, SVG copy/download, zoom, and frame stepping). See [plugin](plugin/README.md) and root [`skills/telorama/SKILL.md`](skills/telorama/SKILL.md) for Claude Code, Codex, and Cursor integration.

## Crates

The workspace publishes five crates on crates.io at version `1.0.1`:

| Package | Role |
| --- | --- |
| [telorama](https://crates.io/crates/telorama) | Command line front end |
| [telorama-mcp](https://crates.io/crates/telorama-mcp) | Dual-era MCP server & MCP Apps view |
| [telorama-scene](https://crates.io/crates/telorama-scene) | Scene spec, honesty validator, investigation & telemetry derivations |
| [telorama-ingest](https://crates.io/crates/telorama-ingest) | OTLP trace/log/profile readers & six agent session adapters |
| [telorama-svg](https://crates.io/crates/telorama-svg) | Deterministic DisplayList, light/dark palettes & SVG/HTML emitter |
| [plugin](plugin) | Claude Code plugin packaging and agent skill |

## Documentation

- [Handbook](https://david-engelmann.github.io/telorama/) ([source](book/src/introduction.md)): full guide to visual families, dialects, honesty rules, MCP Apps, CLI, and privacy
- [Live Gallery](https://david-engelmann.github.io/telorama/gallery/) ([static page](docs/gallery.html)): zero-script showcase of every scene family in light and dark themes
- [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/) ([source](web/README.md)) & [Live WASM Sandbox](https://david-engelmann.github.io/telorama/viewer/#sandbox): interactive trace and session inspector plus zero-server browser drop-zone over your own telemetry files
- [Worked examples](examples/README.md): step-by-step walkthroughs for traces, all session formats, incidents, and live frames
- [Invariants](docs/INVARIANTS.md): one-to-one traceability from every guarantee to the test that enforces it
- [Findings JSON & Price Table Schema](docs/findings-schema.md): machine-readable `findings.json` contract from `telorama share` and custom `--prices` format
- [Roadmap](docs/ROADMAP.md) & [Decision record](DECISIONS.md): release roadmap and full historical log
- [API reference](https://docs.rs/telorama-scene) (plus [telorama-ingest](https://docs.rs/telorama-ingest) and [telorama-svg](https://docs.rs/telorama-svg)) on docs.rs

## Related projects

Other open source repositories by the same author:

- [westering](https://github.com/david-engelmann/westering) finds where an AI agent stalled in a recorded trace or tool call log and replays rescue scenarios offline.
- [chronicle-lob](https://github.com/david-engelmann/chronicle-lob) is a single-threaded deterministic limit order book with a CRC32C write-ahead log and atomic snapshots.
- [simraft-kv](https://github.com/david-engelmann/simraft-kv) is a sans-I/O Raft replicated key-value store with deterministic simulation testing.
- [wyrd-ai](https://github.com/david-engelmann/wyrd-ai) is a Rust-first benchmark for data poisoning across pre-training, post-training, knowledge bases, and graphs.

## Licence

`telorama` is available under the MIT licence or the Apache License, Version 2.0, at your choice.
