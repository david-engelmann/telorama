# telorama

The command line tool of the telorama visualization engine. It discovers local Claude Code / Codex sessions (`sessions`, `agent --latest`), prints client setup snippets (`mcp-config`), checks specs against schema and honesty rules, compares baseline vs candidate telemetry (`diff`), builds PR-ready light/dark share bundles (`share`), and provides zero-config one-liners (`trace`, `map`, `sankey`, `heatmap`, `profile`, `agent`, and `incident`) with file output or stdout piping across OTLP exports, folded CPU profiles, and native JSONL transcripts.

Install prebuilt binaries from [GitHub Releases](https://github.com/david-engelmann/telorama/releases) (or `cargo binstall telorama` / `cargo install telorama`). The same engine runs as an MCP server from the `telorama-mcp` crate, packaged for Claude Code, Codex, and Cursor together with the `telorama` skill.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/frames-dark.gif">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/frames.gif">
  <img alt="A live session stepping through its frames" src="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/frames.gif">
</picture>

The project lives at [github.com/david-engelmann/telorama](https://github.com/david-engelmann/telorama), with the [Handbook](https://david-engelmann.github.io/telorama/), [Static Gallery](https://david-engelmann.github.io/telorama/gallery/), and interactive [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/).

telorama is available under the MIT licence or the Apache License, Version 2.0, at your choice.
