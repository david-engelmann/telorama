# telorama-ingest

The readers of the telorama visualization engine. This crate parses OpenTelemetry trace exports in OTLP JSON form, folded stack profiles, and agent session exports, and adapts them into the canonical models the scene crate derives from.

Four session dialects are supported. Claude Code and Codex sessions adapt from their log and span exports, and sessions recorded as spans alone map through the GenAI semantic conventions and OpenInference. Codex exports no cost of its own, so calls in that dialect are priced from the engine's own table and marked as its estimate. The GenAI adapter reads the union of the convention generations, pinned to a named commit of the conventions repository, so a span from any generation maps the same way.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-run-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-run.png">
  <img alt="An agent run diagram drawn from a recorded session" src="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-run.png">
</picture>

The project lives at [github.com/david-engelmann/telorama](https://github.com/david-engelmann/telorama), with the [Handbook](https://david-engelmann.github.io/telorama/), [Static Gallery](https://david-engelmann.github.io/telorama/gallery/), and interactive [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/).

telorama-ingest is available under the MIT licence or the Apache License, Version 2.0, at your choice.
