# Quickstart

Install prebuilt binaries (`telorama` + `telorama-mcp` on Linux and macOS), install via `cargo-binstall`, or build from crates.io:

```sh
curl -fsSL https://raw.githubusercontent.com/david-engelmann/telorama/main/install.sh | sh
# or:
cargo binstall telorama telorama-mcp
# or:
cargo install telorama telorama-mcp --locked
```

## Zero-config one-liners

Discover your local Claude Code / Codex sessions or render any trace or profile directly — `--out` writes to a file or streams straight to stdout when omitted:

```sh
telorama sessions
telorama agent --latest --html > session.html
telorama trace tests/fixtures/otel-demo-checkout.json --out trace.svg
telorama map tests/fixtures/otel-demo-checkout.json --theme dark --out map.html
telorama sankey tests/fixtures/otel-demo-checkout.json --out sankey.svg
telorama heatmap tests/fixtures/otel-demo-checkout.json --out heatmap.svg
telorama profile tests/fixtures/profiles/checkout-cpu.txt --out flame.svg
telorama agent tests/fixtures/agents/claude-code-native.jsonl > run.svg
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

`telorama incident` inspects spans, selects the worst service by error ratio and longest erroring exemplar trace, and builds a four-panel scene:

```sh
cargo run -q -p telorama -- incident \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out incident.json \
  --render incident.svg
```

![Composed checkout incident scene](media/incident.png)
