# Honesty & Invariants

Every diagram claim in `telorama` is enforced in Rust before rendering begins. Rather than asking a model to remember visualization etiquette in a prompt, invalid or misleading specs are rejected with actionable diagnostics.

## What validation enforces

1. **Percentiles only (`INV-2`):** duration statistics allow `p50`, `p95`, `p99`, `count`, `rate`, `error_ratio`, and `last`. Asking for an average duration fails validation.
2. **Explicit provenance (`INV-3`):** every data source declares its kind, exact query or trace ID, and sampling state (`sampled`, `unsampled`, or `unknown`). Nothing about provenance is implied.
3. **Conserved Sankey flows (`INV-4`):** every Sankey panel names a residual bucket (`residual`) where unstageable or cyclic ancestry lands visibly.
4. **Real histogram buckets (`INV-6`):** heatmaps declare strictly increasing `le` edges on the data entry. No interpolated surfaces.
5. **Verified flame counts (`INV-5`, `INV-30`):** profile flame graphs declare a sample type, floor, and exact sample count, refusing to render on mismatch.
6. **Color is never the only channel (`INV-21`):** error spans carry bold `· error` text markers in addition to vermillion color, using the colorblind-safe Okabe-Ito palette assigned deterministically by sorted service name.
7. **WCAG contrast floors (`INV-75`, `INV-76`):** both light and dark palettes are verified pair-by-pair against contrast floors in the test suite, and both themes differ strictly in color only.
8. **Byte-for-byte determinism (`INV-18`):** identical spec + identical data + identical engine version always produce the exact same SVG bytes regardless of input ordering.

| Spec mistake | Validator verdict |
| --- | --- |
| `stat` panel with `"agg": "avg"` | Rejected; must choose `p50`, `p95`, or `p99` |
| Data source missing `sampling` or `query` | Rejected; provenance must be explicit |
| `sankey` panel missing `residual` label | Rejected; unstageable flow must land in an explicit bucket |
| `heatmap` source missing `buckets` or non-increasing `le` | Rejected; histogram buckets must be declared verbatim |
| `flame` declared sample count != folded stack total | Rejected; profile mismatch refused before layout |
| `agent_state` entry with empty `doing` or `why` | Rejected; blank worker telemetry refused |

## Ranked `Look here first` findings

Every render (`render`, `render-html`, `incident`, `frames`, and all MCP tool responses) runs `telorama_scene::investigate` over the input spans and optional `AgentRun`, ranking findings in deterministic priority order:

1. **`errors`:** erroring services, failing spans (highest error ratio first), and agent errors, pinning an exact failing exemplar trace/span ID or turn.
2. **`latency`:** critical-path and slowest service latency contributors pinned to real trace IDs.
3. **`fanout`:** repeated identical tool calls or excessive span fanout across a trace or agent turn.
4. **`wait`:** permission waits and tool bottlenecks in agent sessions.
5. **`cost`:** dominant token/cost turns and explicit unpriced model disclosures.
6. **`thrash`:** consecutive edit-fail-edit tool loops across turns in an agent session.
7. **`cache`:** dropped or degraded prompt-cache hit rates across agent turns.

See [docs/INVARIANTS.md](https://github.com/david-engelmann/telorama/blob/main/docs/INVARIANTS.md) for the complete 94-invariant traceability ledger.
