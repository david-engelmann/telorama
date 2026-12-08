# Architecture

The workspace is structured as five Rust crates with a strict one-way pipeline:

```text
SceneSpec (JSON) ─▶ validate ─▶ derive (pure) ─▶ layout ─▶ DisplayList ─▶ SVG / HTML
```

![How telorama works across inputs, validation/ranking core, and deterministic outputs](media/how-it-works.svg)

| Crate | Responsibility | API docs |
| --- | --- | --- |
| `telorama-scene` | Spec types, JSON Schema, honesty validator, CRISP critical path, RED stats, conserved Sankey flow, heatmap bucketing, flame folding, incident composition, frame streams, ranked investigation | [docs.rs/telorama-scene](https://docs.rs/telorama-scene) |
| `telorama-ingest` | OTLP JSON/JSONL trace and log readers, folded stack parser, four agent dialect adapters, renderer-side token pricing, agent state parser | [docs.rs/telorama-ingest](https://docs.rs/telorama-ingest) |
| `telorama-svg` | Character-class Unicode text width tables (`INV-92`), deterministic layout, light & dark Okabe-Ito palettes, `DisplayList`, canonical SVG and standalone HTML emitters | [docs.rs/telorama-svg](https://docs.rs/telorama-svg) |
| `telorama` | CLI front end (`inspect`, `validate`, `render`, `render-html`, `session`, `frames`, `incident`, `schema`) | [docs.rs/telorama](https://docs.rs/telorama) |
| `telorama-mcp` | JSON-RPC 2.0 stdio MCP server (legacy + modern envelopes) and self-contained `ui://telorama/scene` MCP Apps view | [docs.rs/telorama-mcp](https://docs.rs/telorama-mcp) |

## Scope fences

- **No datastore** — telemetry arrives as files or tool arguments; nothing is persisted across runs.
- **No query language** — scenes name the exact query or trace ID that produced the data.
- **No dashboard editor or alerting** — scenes answer one specific investigative question cleanly.
- **No hosted renderer** — all rendering executes locally and deterministically in-process.
