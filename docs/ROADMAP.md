# The telorama roadmap

telorama is an OpenTelemetry-native, embed-first visualization engine across five crates (`telorama-scene`, `telorama-ingest`, `telorama-svg`, `telorama`, and `telorama-mcp`, currently at `0.7.0`). It validates agent-authored scene specs against honesty rules, derives critical paths, RED summaries, heatmaps, conserved Sankey flows, flame graphs, and ranked findings deterministically, and renders bespoke SVG and MCP Apps views across four agent telemetry dialects (`claude_code`, `codex`, `genai`, and `openinference`).

This page sets out the launch-readiness programme taking telorama to its `0.8.0` launch release. Every slice lands cleanly under full workspace verification without violating the core scope fences: no datastore, no query language, no dashboard editor, no alerting, and no hosted renderer.

## Launch perfection slices

### Slice 1 (In Progress): Takeover, Core Safety Hardening & SVG Visual Perfection

- **Core safety & manifest hygiene**: Remove redundant `package.homepage` fields across all five crate manifests, make the `telorama-mcp` stdio loop resilient to broken pipes and oversized read buffers, and eliminate panic paths and pluralization glitches in `telorama-scene` findings.
- **Publication-grade SVG visual overhaul**: Upgrade `telorama-svg` with rounded card containers, semantic light and dark surface tokens (verified against WCAG contrast floors and color-only theme equivalence), top accent bars, a boxed "Look here first" findings strip, non-overlapping cubic-Bezier service-map edges with deterministic pill-label de-confliction, properly margined waterfalls and agent-run timelines with zero right-edge clipping, a legend strip and TTFT markers on agent runs, and structured agent-state cards.
- **Golden & artifact parity**: Regenerate the 34-file golden corpus, scale hash pins, static gallery (`docs/gallery.html`), and web viewer record (`web/data/record.json`), verified visually.

### Slice 2: Zero-Config UX & Native Agent Session Ingest

- **Native session logs**: Ingest native Claude Code JSONL transcripts and Codex rollout JSONL logs directly alongside OTLP JSON exports, with `--dialect auto` detection.
- **Zero-spec one-liner CLI commands**: Ergonomic subcommands (`trace`, `agent`, `profile`, `map`, `sankey`, `heatmap`) that inspect data and compose honest scenes automatically without hand-authoring a JSON spec first.
- **CLI polish**: First-class `--theme`, `--html`, `--version`, and `--help` support, plus a polished static framebook HTML export.

### Slice 3: Interactive MCP Apps View & Web Verdict Studio

- **Interactive MCP Apps view (`VIEW_HTML`)**: Upgrade the embedded `ui://telorama/scene` view with a Findings Inspector, `scene_panel_detail` drill-down wiring, zoom/pan/fit controls, keyboard frame scrubbing, and one-click SVG copy/download.
- **Web Verdict Studio (`web/`)**: Add light/dark theme switching, zoomable scene canvas, keyboard navigation, and a freshly captured `docs/media/viewer-reel.mp4`.

### Slice 4: Multi-Client AI Plugins & Registry Readiness

- **Multi-client plugin packaging**: Add root `.claude-plugin/`, `.codex-plugin/`, and `.cursor-plugin/` manifests and marketplace descriptors backed by a unified `skills/telorama/SKILL.md`.
- **Registry hygiene**: Add `ai-plugin-scanner-action` CI verification and HOL Registry readiness.

### Slice 5: Brand Visuals, Handbook & Distribution

- **Brand media & documentation**: Light and dark SVG lockups, `how-it-works.svg`, social preview cards, high-DPI `docs/media/*` captures, a focused first-screen `README.md`, and an mdBook handbook (`book/`) deployed via GitHub Pages.
- **Project & release infrastructure**: `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `deny.toml`, `install.sh`, `cargo-binstall` metadata, multi-OS CI matrix (`ubuntu`, `macos`, `windows`), and `.github/workflows/release.yml`.

### Slice 6: Release Verification & 0.8.0 Launch Cut

- Cross-OS verification, crates.io release dry runs and coordinated `0.8.0` version cut, plus announcement drafts in `fleet-records`.

## History

Milestones 1 through 5 (scene spec, field system, deterministic SVG/HTML renderer, MCP server and MCP Apps view, incident composition, live frame streams, ranked investigation layer, and four-dialect session ingest) and Rounds 1 through 428 are recorded verbatim in [DECISIONS.md](../DECISIONS.md) and enforced by [docs/INVARIANTS.md](INVARIANTS.md).
