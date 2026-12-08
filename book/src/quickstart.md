# Quickstart

Install the CLI and MCP server crates from crates.io:

```sh
cargo install telorama
cargo install telorama-mcp
```

## First run from a clone

These commands run against the nine-span checkout trace committed in `tests/fixtures/otel-demo-checkout.json`:

```sh
git clone https://github.com/david-engelmann/telorama
cd telorama
cargo run -q -p telorama -- inspect tests/fixtures/otel-demo-checkout.json
cargo run -q -p telorama -- validate tests/fixtures/scenes/checkout_scene.json
cargo run -q -p telorama -- render \
  --scene tests/fixtures/scenes/checkout_scene.json \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out checkout.svg
```

Captured output on the pinned Rust `1.100.0` toolchain:

```text
spans: 9
traces: 1
window: 2026-11-16T14:30:00Z .. 2026-11-16T14:30:00Z
service checkout: 2 spans, 0 errors
service currency: 1 spans, 0 errors
service email: 1 spans, 1 errors
service frontend: 1 spans, 0 errors
service inventory: 1 spans, 0 errors
service payment: 1 spans, 0 errors
service product-catalog: 1 spans, 0 errors
service shipping: 1 spans, 0 errors
valid: Checkout trace 4bf92f35 (3 panels, 1 data sources)
wrote checkout.svg (18157 bytes, fnv1a64 2730d280cfbb8117)
```

## Compose an incident scene automatically

You do not have to write a scene spec by hand to investigate a trace export. `telorama incident` inspects the spans, selects the worst service by error ratio and the longest erroring exemplar trace, and builds a four-panel scene:

```sh
cargo run -q -p telorama -- incident \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out incident.json \
  --render incident.svg
```

![Composed checkout incident scene](media/incident.png)
