# telorama

The command line tool of the telorama visualization engine. It reads a scene spec plus the data its panels name and writes an SVG image. It checks a spec against the schema and the honesty rules without rendering it, summarizes a trace export, prints an agent session as JSON, composes an incident scene from a window of traces, and writes a session as a stream of frame payloads, one complete scene per turn boundary.

Install it with cargo install telorama. The same engine runs as an MCP server from the telorama-mcp crate, and the project packages that server for Claude Code together with an agent skill.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/frames-dark.gif">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/frames.gif">
  <img alt="A live session stepping through its frames" src="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/frames.gif">
</picture>

The project lives at [github.com/david-engelmann/telorama](https://github.com/david-engelmann/telorama), with the [Handbook](https://david-engelmann.github.io/telorama/), [Static Gallery](https://david-engelmann.github.io/telorama/gallery/), and interactive [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/).

telorama is available under the MIT licence or the Apache License, Version 2.0, at your choice.
