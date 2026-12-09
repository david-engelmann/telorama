# Visual Families

`telorama` renders ten panel families across light and dark themes. Every panel uses the Okabe-Ito colorblind-safe palette assigned deterministically by sorted service name, with color never acting as the sole channel.

| Panel | Purpose | Input source | Machine-enforced honesty rule |
| --- | --- | --- | --- |
| `waterfall` | Span timeline & critical path (`CRISP`) | OTLP traces | Self-time accounted strictly; bold `· error` text markers paired with color |
| `service_map` | Layered cross-service dependency graph | OTLP traces | Edges drawn only from real parent/child span links; de-conflicted edge labels |
| `red_row` | Rate, Error ratio, and Duration table | OTLP traces | Counted on server spans when present; 5% error verdict threshold; percentiles only |
| `heatmap` | Latency histogram across real buckets | OTLP traces | Strictly increasing `le` bucket edges declared on data source; longest exemplar named |
| `sankey` | Call-depth flow diagram | OTLP traces | Conserves flow across stages; missing parents/cycles enter a named `residual` bucket |
| `flame` | CPU or trace hierarchy flame graph | Folded stacks or OTLP traces | Declared sample type, floor, and exact sample count checked against input |
| `agent_run` | Multi-turn agent execution timeline | Agent logs / spans | TTFT ticks, permission-wait segments, and disclosed pricing with excluded unpriced models |
| `token_burn` | Turn-by-turn stacked token volumes & cumulative USD spend | Agent logs / spans | Stacked `cache_read`, `cache_creation`, `input`, and `output` volumes with disclosed unpriced models |
| `agent_state` | Live worker status cards (`ACTIVE` / `WAITING`) | Agent state JSON | Refuses empty `agent`, `doing`, or `why` fields; renders explicit `waiting_on` blockers |
| `stat` | Single-metric KPI card | OTLP traces | Only `p50`, `p95`, `p99`, `count`, `rate`, `error_ratio`, or `last` — never average duration |

Browse all 17 committed fixture scenes in both themes in the [Static Gallery](https://david-engelmann.github.io/telorama/gallery/), or inspect recorded outputs frame-by-frame in the [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/).

## Incident composition (`service_map`, `red_row`, `waterfall`, `heatmap`)

The incident template composes four complementary panels under a data-derived headline and the ranked `Look here first` findings card:

- **Service map**: layered call graph with edges derived strictly from cross-service parent/child spans, cubic Bezier connectors, and de-conflicted edge pills.
- **RED summary**: rate, error ratio (with standing 5% verdict threshold), and `p50`/`p95`/`p99` percentiles counted on server spans where present.
- **Waterfall**: critical path (CRISP walk) highlighted with strokes and bottom accent bars, explicit self-time calculations, and bold `· error` markers.
- **Latency heatmap**: real `le` histogram buckets with the longest span in the busiest cell named as the exemplar.

![Incident composition light](media/incident.png)

## Agent runs (`agent_run`)

Displays each turn's token counts and cost alongside model calls (with TTFT markers inside bars), tool executions (with permission-wait lead segments), retries/errors, and nested subagents up to 512 levels deep.

![Agent run diagram](media/agent-run.png)

## Token burn (`token_burn`)

Renders turn-by-turn stacked token volumes (`cache_read`, `cache_creation`, `input`, and `output`) overlaid with cumulative USD spend via `telorama agent <session> --burn`, MCP renders, or the Sandbox `Token Burn` toggle.

<div class="theme-img-light">
  <img alt="Turn-by-turn token burn and cumulative USD spend" src="media/token-burn.png">
</div>
<div class="theme-img-dark">
  <img alt="Turn-by-turn token burn and cumulative USD spend in dark theme" src="media/token-burn-dark.png">
</div>

## Agent state (`agent_state`)

Live status cards drawn from an agent's own structured report (`agent`, `doing`, `why`, plus optional `waiting_on` and `next`), with `ACTIVE` and `WAITING` badges. Entries missing a non-empty action or reason are refused.

![Agent state cards](media/agent-state.png)

## Conserved Sankey flow (`sankey`)

Stages spans by call depth and balances inflow and outflow across every stage. Spans whose parent is missing or whose ancestry cycles enter explicitly through a named residual bucket.

![Sankey call-depth flow](media/sankey.png)

## Flame graphs (`flame`)

Built from folded stack profiles (verified to match the declared sample count exactly) or as a labelled span self-time fallback.

![Sampled CPU flame graph](media/flame.png)
