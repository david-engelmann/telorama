# Visual Families

`telorama` renders nine panel families across light and dark themes. Every panel uses the Okabe-Ito colorblind-safe palette assigned deterministically by sorted service name, with color never acting as the sole channel.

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

## Agent state (`agent_state`)

Live status cards drawn from an agent's own structured report (`agent`, `doing`, `why`, plus optional `waiting_on` and `next`), with `ACTIVE` and `WAITING` badges. Entries missing a non-empty action or reason are refused.

![Agent state cards](media/agent-state.png)

## Conserved Sankey flow (`sankey`)

Stages spans by call depth and balances inflow and outflow across every stage. Spans whose parent is missing or whose ancestry cycles enter explicitly through a named residual bucket.

![Sankey call-depth flow](media/sankey.png)

## Flame graphs (`flame`)

Built from folded stack profiles (verified to match the declared sample count exactly) or as a labelled span self-time fallback.

![Sampled CPU flame graph](media/flame.png)
