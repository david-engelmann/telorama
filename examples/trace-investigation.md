# Investigating one trace

The checkout fixture is a nine-span trace of a single request: a frontend root, a checkout span, six service calls beneath it, and an email span that errors at the end. This walkthrough inspects the export, validates a scene written against it, and renders the scene.

## Inspect the export

```sh
telorama inspect tests/fixtures/otel-demo-checkout.json
```

Captured output:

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
```

Inspection is the cheap first move — it tells you whether the export matches expectations before any scene is authored against it.

## Validate the scene

```sh
telorama validate tests/fixtures/scenes/checkout_scene.json
```

```text
valid: Checkout trace 4bf92f35 (3 panels, 1 data sources)
```

The scene names its data entry, a window, provenance, and three panels: a waterfall over the trace, a p95 duration stat, and the RED row for the window. Validation enforces honesty rules directly on the raw spec: a stat must name a percentile and can never ask for an average, a heatmap must declare its bucket edges on its data entry, and provenance is required so an unearned number fails here rather than rendering.

Print the canonical JSON Schema before authoring a spec from scratch:

```sh
telorama schema
```

## Render it

```sh
telorama render --scene tests/fixtures/scenes/checkout_scene.json \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out checkout.svg
```

```text
wrote checkout.svg (18157 bytes, fnv1a64 2730d280cfbb8117)
```

Reading the render top to bottom, the headline states the finding, the waterfall shows the critical path through the frontend root, the checkout span, and the email span (carrying its error marker in bold text as well as color), the stat reports the p95 span duration of 390 ms, and the RED row shows the `email` service at a 100% error ratio over its single call. The caption at the foot states the window, the data entry, and the provenance so the picture carries its own reproducibility.

For a standalone page instead of a bare SVG, swap `render` for `render-html` to write a zero-script HTML document containing the exact same scene.

## Render a profile

The same window also carries a CPU profile in folded stack form — one stack per line with its sample count at the end. The profile fixture holds 7 stacks and 970 samples in all, and `flame_scene.json` declares that exact count so validation verifies the profile before rendering:

```sh
telorama render --scene tests/fixtures/scenes/flame_scene.json \
  --profile tests/fixtures/profiles/checkout-cpu.txt \
  --out flame.svg
```

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../docs/media/flame-dark.png">
  <img alt="A sampled CPU flame graph of the checkout service" src="../docs/media/flame.png">
</picture>

Reading the graph, the `payment/charge` subtree holds 620 of the 970 samples (`63.9%` of total), and the footer states the sample type, floor, and stack count (`970 samples of cpu from 7 folded stacks`).

## Stage the flow

A third reading of the same trace stages its spans by call depth instead of laying them on a timeline. `sankey_scene.json` names a residual bucket (`other`) in the spec — the bucket a span enters when its parent is missing from the data or its ancestry cycles — so unbalanced flows show their gap openly instead of hiding orphaned spans as roots:

```sh
telorama render --scene tests/fixtures/scenes/sankey_scene.json \
  --traces tests/fixtures/otel-demo-checkout.json \
  --out sankey.svg
```

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../docs/media/sankey-dark.png">
  <img alt="A conserved Sankey call-depth flow diagram across checkout services" src="../docs/media/sankey.png">
</picture>

The nine spans stage one at root depth (`depth 0`), one beneath it (`depth 1`), six at `depth 2`, and one nested at `depth 3`. Every parent in this trace stands in the export, so the residual bucket carries zero flow here.
