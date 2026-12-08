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

## Subcommands & examples

- **`inspect`** — summarizes span counts, trace counts, time window, and per-service errors:

```sh
telorama inspect tests/fixtures/otel-demo-checkout.json
```

- **`validate`** — checks a scene spec against the JSON schema and honesty rules:

```sh
telorama validate tests/fixtures/scenes/checkout_scene.json
```

- **`render`** — renders a scene to deterministic SVG, ranking `Look here first` findings over the combined input spans and agent run:

```sh
telorama render \
  --scene tests/fixtures/scenes/checkout_scene.json \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out checkout.svg
```

- **`render-html`** — wraps the deterministic SVG in a zero-script standalone HTML document matching the scene theme (`light` or `dark`):

```sh
telorama render-html \
  --scene tests/fixtures/scenes/checkout_scene.json \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out checkout.html
```

- **`session`** — normalizes an agent session (`claude_code`, `codex`, `genai`, or `openinference`) to canonical JSON:

```sh
telorama session \
  --logs tests/fixtures/agents/codex-session-logs.json \
  --dialect codex
```

- **`frames`** — writes one JSONL payload per turn boundary and optionally a zero-script static `--html` framebook:

```sh
telorama frames \
  --logs tests/fixtures/agents/claude-code-session-logs.json \
  --spans tests/fixtures/agents/claude-code-session-spans.json \
  --out frames.jsonl \
  --html framebook.html
```

- **`incident`** — composes an incident scene JSON from traces (and optional overlapping session) and renders it when `--render` is passed:

```sh
telorama incident \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out incident.json \
  --render incident.svg
```

- **`schema`** — prints the canonical scene spec JSON Schema:

```sh
telorama schema > scene.schema.json
```
