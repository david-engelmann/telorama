# CLI Reference

```text
telorama inspect <traces.json>
telorama validate <scene.json>
telorama render --scene <scene.json> [--traces <traces.json>] [--profile <stacks.txt>] [--session-logs <logs.json>] [--session-spans <spans.json>] [--dialect <dialect>] [--state <state.json>] --out <scene.svg>
telorama render-html --scene <scene.json> [...] --out <scene.html>
telorama session (--logs <logs.json> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>]
telorama frames (--logs <logs.json> [--spans <spans.json>] | --spans <spans.json>) [--dialect <dialect>] --out <frames.jsonl> [--html <framebook.html>]
telorama incident --traces <traces.json> [--session-logs <logs.json>] [--session-spans <spans.json>] [--dialect <dialect>] [--out <scene.json>] [--render <scene.svg>]
telorama schema
```

## Subcommands

- `inspect` — summarizes span counts, trace counts, time window, and per-service errors.
- `validate` — checks a scene spec against the JSON schema and honesty rules.
- `render` — renders a scene to deterministic SVG, automatically ranking `Look here first` findings over the combined input spans and agent run.
- `render-html` — wraps the deterministic SVG in a zero-script standalone HTML document matching the scene theme (`light` or `dark`).
- `session` — normalizes an agent session (`claude_code`, `codex`, `genai`, or `openinference`) to canonical JSON.
- `frames` — writes one JSONL payload per turn boundary and optionally a static `--html` framebook.
- `incident` — composes an incident scene JSON from traces (and optional overlapping session) and renders it when `--render` is passed.
- `schema` — prints the scene spec JSON Schema.
