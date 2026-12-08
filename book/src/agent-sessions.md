# Agent Sessions & Dialects

`telorama-ingest` normalizes six agent telemetry formats across four harness dialects into one canonical `AgentRun` model (with `--dialect auto` detection):

| Dialect | Input source | Fusion & pricing |
| --- | --- | --- |
| `claude_code` | OTLP logs + optional OTLP spans | Events win for tokens, cost, and timing; spans fuse permission waits and subagents |
| `claude_code_jsonl` | Native `~/.claude/projects/*/*.jsonl` | Pairs `tool_use` / `tool_result` by `tool_use_id`; respects `costUSD` or prices from table |
| `codex` | OTLP logs | Gross input tokens normalized (`reported - cached`); priced from renderer table with disclosed date |
| `codex_jsonl` | Native `~/.codex/sessions/**/rollout-*.jsonl` | Normalizes gross input; pairs `function_call` / `*_output`; prices from renderer table |
| `genai` | OTLP spans | Reads GenAI semantic conventions across generations (`1.30`, `1.37`, `1.41`); priced from renderer table |
| `openinference` | OTLP spans | Maps OpenInference span kinds (`AGENT`, `LLM`, `TOOL`, `CHAIN`, `RETRIEVER`, `RERANKER`); priced from table |

![An agent run diagram showing turns, TTFT ticks, permission waits, and subagent nesting](media/agent-run.png)

## Running each dialect from the CLI

Use `telorama agent <file> --out <out.svg>` for zero-config diagrams or `telorama session` for canonical JSON:

```sh
# Auto-detect any supported export or native JSONL transcript
telorama agent tests/fixtures/agents/claude-code-native.jsonl --out run.svg
telorama session --logs tests/fixtures/agents/codex-rollout-native.jsonl --dialect auto

# Claude Code (OTLP logs + span fusion for permission waits and subagents)
telorama session \
  --logs tests/fixtures/agents/claude-code-session-logs.json \
  --spans tests/fixtures/agents/claude-code-session-spans.json

# Codex (OTLP logs with gross-input normalization and table pricing)
telorama session \
  --logs tests/fixtures/agents/codex-session-logs.json \
  --dialect codex

# OpenTelemetry GenAI semantic conventions (all supported versions)
telorama session \
  --spans tests/fixtures/agents/genai-session-spans.json \
  --dialect genai

# OpenInference span hierarchy
telorama session \
  --spans tests/fixtures/agents/openinference-session-spans.json \
  --dialect openinference
```

## Disclosed pricing & unpriced models

When a dialect exports token counts without cost (`codex`, `genai`, `openinference`), `telorama` computes estimates using its built-in price table (dated `2026-11-25`) and prints the disclosure line on every render.

Any model absent from the price table is named explicitly on the diagram as unpriced. Its tokens are counted in the run, and its cost is excluded from totals rather than folded in as `$0.00`.

## Live frame streams

`telorama frames` turns a session into one complete scene per turn boundary. Each frame is a **pure function of the session prefix up to that turn**: truncating an export at turn `k` produces byte-for-byte identical scene JSON, findings, coverage, and SVG bytes as frame `k` of the full stream.

```sh
telorama frames \
  --logs tests/fixtures/agents/claude-code-session-logs.json \
  --spans tests/fixtures/agents/claude-code-session-spans.json \
  --out frames.jsonl \
  --html framebook.html
```

In both the MCP Apps view (`ui://telorama/scene`) and the [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/), stepping replaces the whole frame without animations or tweening.

![A live agent session stepping cleanly from turn 1 to turn 2](media/frames.gif)
