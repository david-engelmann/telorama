# telorama-mcp

The MCP server of the telorama visualization engine, speaking JSON-RPC over standard input and output. A host connects it once and its tools validate a scene spec, summarize a trace export, adapt a session, build a session frame stream, compose an incident scene, discover local sessions (`discover_sessions`, `inspect_latest_session`), compare telemetry (`diff_telemetry`), and render a scene (including `token_burn` views).

A render returns short text a model can read, structured figures drawn from the same workings as the picture, and the picture itself for hosts that can show the interactive view, an MCP App built on the stable SEP-1865 contract. The frame stream tool hands the view every frame, and the view steps through them by replacement. One further tool exists only for that view and fetches the detail behind a single panel, so drilling down costs the model no context.

Install it via [GitHub Releases](https://github.com/david-engelmann/telorama/releases), `cargo binstall telorama-mcp`, or `cargo install telorama-mcp`. The repository packages the server for Claude Code, Codex, and Cursor together with a skill that teaches agents when to render what across six session dialects (`auto` detection included).

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-state-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-state.png">
  <img alt="An agent state panel drawn from a working agent's own report" src="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/agent-state.png">
</picture>

The project lives at [github.com/david-engelmann/telorama](https://github.com/david-engelmann/telorama), with the [Handbook](https://david-engelmann.github.io/telorama/), [Static Gallery](https://david-engelmann.github.io/telorama/gallery/), and interactive [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/).

telorama-mcp is available under the MIT licence or the Apache License, Version 2.0, at your choice.
