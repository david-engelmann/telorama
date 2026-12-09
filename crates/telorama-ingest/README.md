# telorama-ingest

The readers of the telorama visualization engine. This crate parses OpenTelemetry trace exports in OTLP JSON form, folded stack profiles, and agent session exports, and adapts them into the canonical models the scene crate derives from.

Six agent session formats are normalized across four dialects with automatic dialect detection and bounded local session discovery (`~/.claude/projects/*/*.jsonl` and `~/.codex/sessions/**/rollout-*.jsonl`): OTLP Claude Code logs + span fusion, native Claude Code JSONL transcripts, OTLP Codex logs, native Codex CLI rollouts, GenAI semantic convention spans, and OpenInference spans. Formats without exported cost are priced from the engine's dated price table and marked transparently, naming any unpriced models rather than silently zeroing them.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-run-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-run.png">
  <img alt="An agent run diagram drawn from a recorded session" src="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-run.png">
</picture>

The project lives at [github.com/david-engelmann/telorama](https://github.com/david-engelmann/telorama), with the [Handbook](https://david-engelmann.github.io/telorama/), [Static Gallery](https://david-engelmann.github.io/telorama/gallery/), and interactive [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/).

telorama-ingest is available under the MIT licence or the Apache License, Version 2.0, at your choice.
