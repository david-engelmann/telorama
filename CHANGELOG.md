# Changelog

All notable changes to `telorama` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and all five workspace crates (`telorama`, `telorama-mcp`, `telorama-scene`, `telorama-ingest`, and `telorama-svg`) version in lockstep according to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

## 0.8.0 - 2026-12-09

### Added

- **Zero-config one-liner CLI commands**: `telorama trace`, `map`, `sankey`, `heatmap`, `profile`, and `agent` automatically validate, derive, rank findings, and emit deterministic SVG or standalone zero-script HTML without hand-authoring a scene JSON spec first.
- **Native session transcript ingest & auto-detection**: Native `claude_code_jsonl` (`~/.claude/projects/*/*.jsonl`) and `codex_jsonl` (`~/.codex/sessions/**/rollout-*.jsonl`) parsers alongside OTLP Claude Code, OTLP Codex, GenAI, and OpenInference adapters, with `--dialect auto` detection across CLI and MCP tools.
- **CLI polish**: `--theme light|dark`, `--html`, `--version` / `-V`, `--help` / `-h`, and themed static framebooks.
- **Interactive MCP Apps view (`ui://telorama/scene`)**: Download SVG button, findings evidence & exemplar chips, clickable panel drill-down pills calling `scene_panel_detail`, zoom/fit controls, and keyboard frame scrubbing.
- **Verdict Studio & Showcase**: Dual-theme `Auto` / `Light` / `Dark` CSS Static Gallery, 9-chapter mdBook Handbook deployed to GitHub Pages, interactive Verdict Studio (`web/`), brand SVG lockups, high-DPI media captures, and `assets/social-card.png`.
- **Multi-client plugin packaging & distribution**: Root `.claude-plugin/`, `.codex-plugin/`, and `.cursor-plugin/` manifests backed by `skills/telorama/SKILL.md`, `install.sh` with `SHA256SUMS` verification, `cargo-binstall` metadata, `deny.toml`, multi-OS CI (`ubuntu`, `macos`, `windows`), HOL plugin security scan, and cross-platform `release.yml`.

### Changed

- **Publication-grade SVG renderer (`telorama-svg`)**: Rounded card containers, semantic light/dark surface tokens verified against WCAG contrast floors (`INV-75` / `INV-76`), Bezier service-map edges with pill de-confliction, unclipped right-edge waterfall & agent-run labels, conserved Bezier Sankey flows, RED summary tables, TTFT & permission-wait markers, and structured `ACTIVE` / `WAITING` agent-state cards.
- **Zero-allocation SVG serialization**: Direct buffered writes in `DisplayList::to_svg` producing byte-identical outputs while eliminating temporary per-primitive string allocations.
- **Hardening**: Clean broken-pipe handling and bounded read buffer in `telorama-mcp`; `.total_cmp()` ordering and singular/plural finding phrasing in `telorama-scene`.

## 0.7.0 - 2026-12-01

- Initial five-crate OpenTelemetry-native visualization engine release with scene spec honesty validator, critical path, RED summary, conserved Sankey, real-bucket heatmap, folded flame graph, four-dialect agent ingest, incident composition, session frame streams, ranked `Look here first` investigation, and MCP stdio server (`INV-1` through `INV-94`).
