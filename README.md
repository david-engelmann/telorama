<h1 align="center">telorama</h1>

<p align="center"><strong>Diagrams of OpenTelemetry data, drawn by an engine an agent can drive.</strong></p>

<p align="center">
  <a href="https://crates.io/crates/telorama"><img src="https://img.shields.io/crates/v/telorama.svg" alt="crates.io version"></a>
  <a href="https://docs.rs/telorama"><img src="https://docs.rs/telorama/badge.svg" alt="docs.rs"></a>
  <a href="https://github.com/david-engelmann/telorama/actions/workflows/ci.yml"><img src="https://github.com/david-engelmann/telorama/actions/workflows/ci.yml/badge.svg" alt="CI status"></a>
  <a href="https://crates.io/crates/telorama"><img src="https://img.shields.io/crates/l/telorama.svg" alt="licence"></a>
</p>

An AI agent describes the diagram it wants in a small structured document called a scene spec. telorama checks the spec against a set of honesty rules, works out the geometry itself, and renders a finished diagram that can appear inside an AI chat, a pull request, or a plain file.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/frames-dark.gif">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/frames.gif">
  <img alt="A live session stepping through its frames, the whole picture replaced at each turn boundary" src="docs/media/frames.gif">
</picture>

## Quickstart

```text
cargo install telorama
cargo install telorama-mcp
telorama render --scene scene.json --traces traces.json --out scene.svg
telorama validate scene.json
telorama inspect traces.json
```

The [gallery](docs/gallery.html) shows every scene family rendered from the test fixtures, each carrying the findings the investigation layer reports for its data. The verdict viewer in the web directory renders one recorded investigation end to end, and its [scene reel](docs/media/viewer-reel.mp4) is a recording of the page itself, walked through its sessions frame by frame with the page's own controls.

## What it renders

- **Trace waterfalls** that show where one request spent its time and which part of the work sits on the critical path
- **Service summaries** with rate, error, and duration figures drawn from the same trace data, duration reported as percentiles and never as an average
- **Service maps** whose edges come only from calls the traces actually contain, with a ranked rate, error, and duration summary beneath the map
- **Sankey diagrams** of span flow staged by call depth and counted span by span, with any span whose parent is missing or whose ancestry cycles entering through a named residual bucket instead of being silently staged as a root
- **Latency heatmaps** from declared histogram buckets, naming one real span from the data as the exemplar of the busiest cell and never an invented link
- **Flame graphs** from sampled profiles, checked so a profile carries exactly the sample count the spec declares before it renders
- **Agent run diagrams** that show each turn, each model call and tool call, the time spent waiting on permissions, and what the session cost in tokens and money
- **Agent state panels** drawn from a working agent's own report of what it is doing and why
- **Incident scenes** composed by telorama itself from a window of traces, picking the failing service and one exemplar trace and assembling a service map, a rate error duration summary, the exemplar waterfall, and a latency heatmap under a headline derived from the same numbers the panels print
- **Frame streams** that turn a session into one complete scene per turn boundary, each frame showing the session only up to that turn, so an investigator can step through the run as it unfolded

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/agent-run-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/agent-run.png">
  <img alt="An agent run diagram with its turns, model calls, and cost" src="docs/media/agent-run.png">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/agent-state-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/agent-state.png">
  <img alt="An agent state panel drawn from the agent's own report" src="docs/media/agent-state.png">
</picture>

## What it reads

- OpenTelemetry trace exports in OTLP JSON form and folded stack profiles
- Claude Code session exports, and Codex session exports, which report no cost of their own, so telorama prices the tokens itself and prints on the diagram that the figure is its own estimate
- Agent sessions recorded as spans alone, in the GenAI semantic conventions and in OpenInference, mapped into the same run diagram
- Agent state reports, where an entry with an empty action or an empty reason is refused and a panel with no report behind it fails rather than drawing empty

## The honesty rules

- Every diagram renders deterministically, so the same spec and the same data always produce the same file, byte for byte, and a rendered diagram can be checked in tests and compared across changes
- Every scene prints its source, its query, its time window, and its sampling state, so a reader can tell where each number came from
- A model the price table does not know is named on the diagram as unpriced, with its tokens counted and its cost left out rather than folded in as zero
- Findings rank what an investigator should look at first in a fixed order, errors before latency before waiting before cost, each with its evidence numbers and a real exemplar from the data, and each stating evidence only and never a remedy
- Every scene renders in a light theme or a dark one, the choice carried in the spec itself, with the dark palette checked pair by pair against contrast floors computed from its own constants and the two themes proven to differ only in color

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/media/incident-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/media/incident.png">
  <img alt="The incident scene telorama composes for the checkout window, headed by the ranked findings strip" src="docs/media/incident.png">
</picture>

## How it is used

The command line tool reads a scene spec plus the data its panels name and writes an SVG image. The tool and the MCP server install from crates.io with `cargo install telorama` and `cargo install telorama-mcp`.

```text
telorama render --scene scene.json --traces traces.json --out scene.svg
telorama render --scene flame.json --profile stacks.txt --out flame.svg
telorama render --scene run.json --session-logs logs.json --session-spans spans.json --out run.svg
telorama render --scene run.json --session-logs codex-logs.json --dialect codex --out run.svg
telorama render --scene state.json --state state.json --out state.svg
telorama render-html --scene scene.json --traces traces.json --out scene.html
telorama validate scene.json
telorama schema
telorama inspect traces.json
telorama session --logs logs.json --spans spans.json
telorama session --logs codex-logs.json --dialect codex
telorama session --spans genai-spans.json --dialect genai
telorama incident --traces traces.json --out incident.json --render incident.svg
telorama frames --logs logs.json --spans spans.json --out frames.jsonl --html framebook.html
```

The validate command checks a scene spec against the schema and the honesty rules without rendering it. The schema command prints that schema as JSON, so an agent can read the exact contract before it writes a spec against it. The inspect command summarizes a trace file by service, span count, and time range, so an agent can learn what data exists before it writes a spec. The session command prints an agent run as JSON for tools that read text rather than pictures. Four session dialects are supported, Claude Code, Codex, GenAI, and OpenInference. The incident command composes an incident scene from a trace export and prints the spec, rendering it as well when asked. The frames command writes one JSON payload per turn boundary for a session, and can also write a static framebook page that stacks the frames with no scripts. Renders from the command line and the MCP server carry the ranked findings automatically. Worked examples for all these flows live in the examples directory.

The same engine also runs as an MCP server, the telorama-mcp program, speaking JSON-RPC over standard input and output. A host connects it once and its tools validate a spec, summarize a trace export, adapt a session, build a session frame stream, compose an incident scene, and render a scene. A render returns short text the model can read, structured figures drawn from the same workings as the picture, and the picture itself for hosts that can show the interactive view. The frame stream tool hands the view every frame, and the view steps through them by replacement, and nothing in the data ever animates. One further tool exists only for that view and fetches the detail behind a single panel, so drilling down costs the model no context. The scene spec stays the same across every surface. The plugin directory packages the server for Claude Code together with a skill that teaches an agent when to render what.

## Current state

Milestones 1 through 5 are complete, and three hundred and four rounds of the perfection roadmap have followed them.

- The scene spec, the honesty validator, the field system of units and thresholds, the OTLP trace and profile readers, the session adapters for Claude Code, Codex, GenAI, and OpenInference, the deterministic SVG renderer, the standalone HTML export, the MCP server with its interactive view, incident composition, the Claude Code plugin and agent skill packaging, and worked examples are in place
- The live observability milestone is landed on top of that static core, with renders carrying a ranked investigation layer whose findings derive from the same numbers the panels print
- The renderer covers waterfall, stat, and RED panels, service maps, sankey diagrams, latency heatmaps, flame graphs, agent run diagrams, and agent state panels, with a golden test corpus of seventeen scenes built from realistic fixtures in the shape of the OpenTelemetry Demo and recorded agent sessions in all four dialects, seventeen of the scenes pinned in both themes
- The dialect adapters and the price table are kept current against the conventions as they move, and the engine is proven at ten thousand spans and a hundred thousand samples against wall-clock ceilings set from its own measured runs
- Every public item in the library crates carries a doc comment under a deny gate, every derivation terminates on cyclic input, and agent runs nest under a stated budget of 512 subagent levels that the session builders enforce by refusing a deeper session whole
- The command line and the MCP server rank the same findings over the same inputs for the same session, every crate carries full package metadata, and all five crates are published on crates.io at version 0.7.0

## Licence

telorama is available under the MIT licence or the Apache License, Version 2.0, at your choice.
