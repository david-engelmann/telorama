# Telorama plugin

This directory packages telorama for Claude Code as a plugin. It
registers the telorama MCP server and ships the telorama skill,
which teaches an agent when to render what.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../docs/media/agent-state-dark.png">
  <img alt="An agent state panel drawn from a working agent's own report" src="../docs/media/agent-state.png">
</picture>

## What you need first

The plugin starts a binary named `telorama-mcp`, so that binary
has to be on your PATH before the plugin can serve. Install prebuilt
release binaries from [GitHub Releases](https://github.com/david-engelmann/telorama/releases),
via `cargo binstall telorama-mcp`, or from crates.io (`cargo install telorama-mcp --locked`),
or build from source with Cargo:

```sh
cargo build --release -p telorama-mcp
```

Put `target/release/telorama-mcp` somewhere on your PATH, or
install it into your cargo bin directory.

```sh
cargo install --path crates/telorama-mcp
```

## Installing the plugin

Point Claude Code at this directory with its plugin flag, or copy
the directory into your Claude Code plugins directory. The
manifest lives in `.claude-plugin/plugin.json`, the server
registration in `.mcp.json`, and the skill in
`skills/telorama/SKILL.md`.

## What it gives the agent

Ten MCP tools covering scene validation, trace inspection, scene
rendering with the triple contract (including `token_burn` views),
agent session adaptation across all six dialects (`claude_code`,
`codex`, `claude_code_jsonl`, `codex_jsonl`, `genai`, `openinference`),
autonomous local session discovery (`discover_sessions`,
`inspect_latest_session`), baseline-vs-candidate regression diffing
(`diff_telemetry`), incident composition, the session frame stream,
and an app-only panel drill-down for hosts that render MCP Apps.
