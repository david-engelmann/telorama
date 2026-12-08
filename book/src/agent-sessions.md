# Agent Sessions & Dialects

`telorama-ingest` normalizes four agent telemetry dialects into one canonical `AgentRun` model:

| Dialect | Input source | Fusion & pricing |
| --- | --- | --- |
| `claude_code` | OTLP logs + optional OTLP spans | Events win for tokens, cost, and timing; spans fuse permission waits and subagents |
| `codex` | OTLP logs | Gross input tokens normalized (`reported - cached`); priced from renderer table with disclosed date |
| `genai` | OTLP spans | Reads GenAI semantic conventions across generations (`1.30`, `1.37`, `1.41`); priced from renderer table |
| `openinference` | OTLP spans | Maps OpenInference span kinds (`AGENT`, `LLM`, `TOOL`, `CHAIN`, `RETRIEVER`, `RERANKER`); priced from table |

## Disclosed pricing & unpriced models

When a dialect exports token counts without cost (`codex`, `genai`, `openinference`), `telorama` computes estimates using its built-in price table (dated `2026-11-25`) and prints the disclosure line on every render.

Any model absent from the price table is named explicitly on the diagram as unpriced. Its tokens are counted in the run, and its cost is excluded from totals rather than folded in as `$0.00`.

## Live frame streams

`telorama frames` turns a session into one complete scene per turn boundary. Each frame is a pure function of the session prefix up to that turn. In both the MCP Apps view and the Verdict Studio, stepping replaces the whole frame without animations or tweening.
