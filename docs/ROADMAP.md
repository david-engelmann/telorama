# The telorama roadmap

telorama is an OpenTelemetry-native, embed-first visualization engine across five crates (`telorama-scene`, `telorama-ingest`, `telorama-svg`, `telorama`, and `telorama-mcp`, now at `0.8.0`). It validates agent-authored scene specs (and zero-config CLI compositions) against honesty rules, derives critical paths, RED summaries, heatmaps, conserved Sankey flows, flame graphs, and ranked findings deterministically, and renders bespoke SVG and MCP Apps views across six agent telemetry formats (`claude_code`, `codex`, `claude_code_jsonl`, `codex_jsonl`, `genai`, and `openinference`).

This page records the six-slice launch-readiness programme taking `telorama` to `0.8.0` without violating any scope fence: no datastore, no query language, no dashboard editor, no alerting, and no hosted renderer.

## Launch perfection slices (`0.8.0`)

### Slice 1 (Completed): Takeover, Core Safety Hardening & SVG Visual Perfection

- Removed redundant `package.homepage` fields across all five crate manifests, hardened the `telorama-mcp` stdio loop for broken pipes and bounded read buffers, and fixed panic paths and pluralization glitches in `telorama-scene` findings.
- Upgraded `telorama-svg` with rounded card containers, semantic light and dark surface tokens (verified against WCAG contrast floors and color-only theme equivalence), top accent bars, a boxed `Look here first` findings strip, non-overlapping cubic-Bezier service-map edges with de-conflicted edge pills, unclipped waterfalls and agent-run timelines, legend & TTFT markers on agent runs, and structured `ACTIVE` / `WAITING` agent-state cards.
- Eliminated per-primitive `String` allocations in `DisplayList::to_svg`, regenerated all 34 golden SVGs and scale hash pins, and updated the static gallery and Verdict Studio record.

### Slice 2 (Completed): Zero-Config UX & Native Agent Session Ingest

- Added native Claude Code JSONL (`claude_code_jsonl`) and Codex rollout JSONL (`codex_jsonl`) ingest alongside OTLP Claude Code, OTLP Codex, GenAI, and OpenInference, with `--dialect auto` detection across both CLI and MCP tools.
- Added six zero-config CLI one-liners (`trace`, `map`, `sankey`, `heatmap`, `profile`, `agent`) backed by pure validated composers in `telorama-scene`.
- Added `--theme light|dark`, `--html`, `--version` / `-V`, `--help` / `-h`, and themed static framebooks across CLI commands.

### Slice 3 (Completed): Interactive MCP Apps View & Web Verdict Studio

- Upgraded `ui://telorama/scene` (`VIEW_HTML`) with Download SVG, Copy SVG, Zoom (`-`/`Fit`/`+`), findings evidence & exemplar chips, keyboard frame stepping, and clickable panel drill-down pills calling `scene_panel_detail`.
- Upgraded Verdict Studio (`web/`) with `Auto` / `Light` / `Dark` theme switching, turn-jump stepping, SVG export, and sticky Findings Inspector backed by FNV-1a-verified `web/data/record.json`.

### Slice 4 (Completed): Multi-Client AI Plugins & Registry Readiness

- Added root `.claude-plugin/`, `.codex-plugin/`, and `.cursor-plugin/` manifests and marketplace descriptors backed by a synced `skills/telorama/SKILL.md`.
- Added `cargo-deny` (`deny.toml`), HOL `ai-plugin-scanner-action` (`100/100`), Dependabot updates across Cargo/npm/GitHub Actions, `.gitattributes` LF enforcement, and multi-OS CI (`ubuntu-latest`, `macos-latest`, `windows-latest`).

### Slice 5 (Completed): Brand Visuals, Handbook & Distribution

- Shipped light and dark SVG lockups, `how-it-works.svg`, `assets/social-card.png`, high-DPI media captures, 9-chapter mdBook Handbook + Live Gallery + Verdict Studio deployed to GitHub Pages, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `install.sh`, `cargo-binstall` metadata, and `.github/workflows/release.yml` (5-target archives + `SHA256SUMS` + build provenance).

### Slice 6 (Completed): Release Verification & `0.8.0` Launch Readiness

- Verified cross-platform CI (`ubuntu`, `macos`, `windows`), `release.yml` dry-run archive packaging + `SHA256SUMS`, coordinated `0.8.0` manifest & lockstep version bump, and `fleet-records` launch readiness notices.

## History

Milestones 1 through 5 and Rounds 1 through 428 are recorded verbatim in [DECISIONS.md](../DECISIONS.md) and enforced by [docs/INVARIANTS.md](INVARIANTS.md).
