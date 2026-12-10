# `findings.json` Schema (`schema_version: "1"`)

`telorama share <input> --out <dir>` writes `findings.json` next to `summary.md` so CI review gates and downstream agents can read ranked findings and cost/cache/error metrics without scraping Markdown.

## Top-level object

| Field | Type | Description |
| --- | --- | --- |
| `schema_version` | string | Document schema version (`"1"`). |
| `telorama_version` | string | Crate version that generated the bundle (e.g. `"1.0.1"`). |
| `headline` | string | Data-derived headline matching the rendered SVG and `summary.md`. |
| `title` | string | Scene title. |
| `dialect` | string or `null` | Resolved session dialect (`"claude_code"`, `"claude_code_jsonl"`, `"codex"`, `"codex_jsonl"`, `"genai"`, `"openinference"`) for sessions, or `null` for plain OTLP traces / folded profiles. |
| `total_cost_usd` | number | Summed non-negative cost in USD across turns (recorded cost attributes or priced table estimates) or cost-bearing trace spans. |
| `tool_errors` | integer | Count of failing or denied tool calls (`is_error == true`, span `status.code == 2`, or `pi.tool.allowed == false`) across the session (`0` for plain traces/profiles). |
| `cache_hit_ratio` | number or `null` | `cache_read / (uncached_input + cache_read + cache_creation)` in `[0.0, 1.0]`, or `null` when prompt token volume is zero / non-session input. |
| `unpriced_models` | array of strings | Sorted list of models lacking both a recorded cost attribute and a price table entry. |
| `tokens` | object or `null` | `{ uncached_input, cache_read, cache_creation, output, gross_input }` token sums across turns, or `null` for non-session input. |
| `findings` | array of objects | Deterministically ranked findings sorted in fixed kind order: `errors`, `latency`, `fanout`, `wait`, `cost`, `thrash`, `cache`. |

## Finding object (`findings[]`)

| Field | Type | Description |
| --- | --- | --- |
| `rank` | integer | 1-based position (`1..=findings.len()`), matching the order in `summary.md`. |
| `kind` | string | One of `"errors"`, `"latency"`, `"fanout"`, `"wait"`, `"cost"`, `"thrash"`, `"cache"`. |
| `subject` | string | Service, span name, tool name, turn `prompt_id`, or `"session"`. |
| `message` | string | Single-line factual finding statement derived strictly from measured values. |
| `exemplars` | array of strings | Span IDs, trace IDs, or turn `prompt_id` values proving the finding in the source data. |
| `cost_usd` | number or `null` | Numeric USD cost associated with a `"cost"` finding (`turn_cost_usd` when present, otherwise `total_cost_usd`), or `null` for non-cost findings. |
| `evidence` | array of `{label, value}` | Machine-readable key/value proof points backing `message`. |

## Custom price table schema (`--prices <file.json>`)

A user price file passed to `--prices` accepts either a flat model map or a wrapped object with `as_of`:

```json
{
  "as_of": "2026-12-09",
  "models": {
    "cursor-fast": { "input": 0.50, "cached_input": 0.05, "output": 2.00 },
    "glm-4.7": { "input": 0.60, "cached_input": 0.12, "output": 2.20 },
    "minimax-m2": { "input": 0.30, "cached_input": 0.03, "output": 1.20 }
  }
}
```

Rates are in USD per million tokens and must be finite and non-negative (`cached_input` defaults to `0.0` if omitted). When spans carry a recorded cost attribute (`pi.cost_usd`, `gen_ai.usage.cost_usd`, `gen_ai.cost_usd`, or `--cost-attr <name>`), the recorded span cost always takes precedence over both custom and built-in price tables.
