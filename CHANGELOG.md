# Changelog

All notable changes to `telorama` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and all five workspace crates (`telorama`, `telorama-mcp`, `telorama-scene`, `telorama-ingest`, and `telorama-svg`) version in lockstep according to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## 1.0.1 - 2026-12-09

### Added

- **MCP Spec Tool Annotations (`telorama-mcp`)**: Declared `readOnlyHint: true`, `destructiveHint: false`, `idempotentHint: true`, and `openWorldHint: false` on all ten MCP tools.
- **Official MCP Registry, Glama, ToolHive & OCI Packaging**: Added `listings/registry/server.json`, `.github/workflows/publish-mcp-registry.yml` (GitHub OIDC), root `glama.json` + SHA256-verified `listings/glama/Dockerfile`, multi-arch `ghcr.io/david-engelmann/telorama-mcp` OCI publishing in `release.yml`, and `listings/toolhive/server.json`.
- **HOL.org Attested Release Scans & HOL Guard**: Added `.github/workflows/hol-plugin-release.yml` (`plugin_dir: plugin`), embedded `plugin/icon.png` + `mcpServers` in `plugin/.claude-plugin/plugin.json`, and shipped `listings/hol-guard/` read-only policy and extension bindings.
- **GitHub Copilot CLI & Gemini CLI Manifests**: Added root `plugin.json`, `.github/plugin/marketplace.json`, `gemini-extension.json`, and `gemini-extension.md`.

## 1.0.0 - 2026-12-09

### Added

- **Zero-Server WASM Playground (`/viewer/#sandbox`)**: Browser-resident `wasm32-unknown-unknown` build of `telorama-ingest`, `telorama-scene`, and `telorama-svg` with drag-and-drop, file picker, paste drawer, 3 one-click failure stories, mode switching, and frame scrubbing strictly in browser memory.
- **Insights Engine 2.0**: Exemplar-backed `fanout` (downstream N+1 bursts), `thrash` (consecutive failing tool retry streaks), and `cache` (prompt cache miss ratio & uncached input burn) findings in `investigate()`.
- **`token_burn` panel family**: Turn-by-turn stacked token consumption (`cache_read`, `cache_creation`, `input`, `output`) and cumulative USD trendline across `telorama-scene`, `telorama-svg`, `telorama agent --burn`, `telorama-mcp`, and the WASM sandbox.
- **`telorama diff` & `telorama share`**: Percentile/RED trace and agent-session regression diffing (`--fail-on-regression` exit code `2`), plus `telorama share` generating paired `scene-light.svg`, `scene-dark.svg`, zero-script `scene.html`, and paste-ready PR `summary.md`.
- **Editorial SVG elevation**: 4-card executive KPI header ribbon and numbered `#1` / `#2` callout pills anchored directly onto offending waterfall spans, service-map cards, and turn headers (`INV-75` / `INV-76` preserved), with refreshed 2x Retina showcase PNGs.
- **Autonomous MCP tools & Ecosystem CI**: `discover_sessions`, `inspect_latest_session`, and `diff_telemetry` in `telorama-mcp`; composite GitHub Action (`.github/actions/telorama/action.yml`); and checksummed Homebrew formula (`packaging/homebrew/telorama.rb`).

## 0.8.0 - 2026-12-09

### Added

- **Zero-config one-liner CLI commands, stdout piping & session discovery**: `telorama sessions`, `telorama agent --latest`, `telorama mcp-config`, and zero-config `trace`, `map`, `sankey`, `heatmap`, `profile`, and `agent` commands validate, derive, rank findings, and write deterministic SVG/HTML to `--out` or stream directly to stdout without hand-authoring a scene JSON spec first.
- **Native session transcript ingest & auto-detection**: Native `claude_code_jsonl` (`~/.claude/projects/*/*.jsonl`), `codex_jsonl` (`~/.codex/sessions/**/rollout-*.jsonl`), and bounded local session discovery (`default_session_roots`, `discover_local_sessions`) alongside OTLP Claude Code, OTLP Codex, GenAI, and OpenInference adapters, with `--dialect auto` detection across CLI and MCP tools.
- **CLI polish**: `--theme light|dark`, `--html`, `--out -` / stdout piping, `--version` / `-V`, `--help` / `-h`, and themed static framebooks.
- **Interactive MCP Apps view (`ui://telorama/scene`)**: Download SVG button, findings evidence & exemplar chips, clickable panel drill-down pills calling `scene_panel_detail`, zoom/fit controls, and keyboard frame scrubbing.
- **Verdict Studio & Showcase**: Dual-theme `Auto` / `Light` / `Dark` CSS Static Gallery, 9-chapter mdBook Handbook deployed to GitHub Pages, interactive Verdict Studio (`web/` with `Copy SVG`, URL `#hash` deep-linking, `t` theme shortcut, and cross-site navigation), brand SVG lockups, high-DPI media captures, and `assets/social-card.png`.
- **Multi-client plugin packaging & distribution**: Root `.claude-plugin/`, `.codex-plugin/`, and `.cursor-plugin/` manifests backed by `skills/telorama/SKILL.md`, `install.sh` with `SHA256SUMS` verification, `cargo-binstall` metadata, `deny.toml`, multi-OS CI (`ubuntu`, `macos`, `windows`), HOL plugin security scan, and cross-platform `release.yml`.

### Changed

- **Publication-grade SVG renderer (`telorama-svg`)**: Rounded card containers, semantic light/dark surface tokens verified against WCAG contrast floors (`INV-75` / `INV-76`), Bezier service-map edges with pill de-confliction, unclipped right-edge waterfall & agent-run labels, conserved Bezier Sankey flows, RED summary tables, TTFT & permission-wait markers, and structured `ACTIVE` / `WAITING` agent-state cards.
- **Zero-allocation SVG serialization**: Direct buffered writes in `DisplayList::to_svg` producing byte-identical outputs while eliminating temporary per-primitive string allocations.
- **Hardening**: Clean broken-pipe handling and bounded read buffer in `telorama-mcp`; `.total_cmp()` ordering and singular/plural finding phrasing in `telorama-scene`.

## 0.7.0 - 2026-12-01

- Initial five-crate OpenTelemetry-native visualization engine release with scene spec honesty validator, critical path, RED summary, conserved Sankey, real-bucket heatmap, folded flame graph, four-dialect agent ingest, incident composition, session frame streams, ranked `Look here first` investigation, and MCP stdio server (`INV-1` through `INV-94`).
