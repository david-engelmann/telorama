# Worked examples

Four walkthroughs, each runnable from the repository root against the fixtures the test suite uses. The fixtures are realistic and synthetic — a nine-span checkout trace, a single-service API trace, a sampled CPU profile, and agent session exports in four dialects.

- [Trace investigation](trace-investigation.md) — follows one trace from `inspect` and `validate` to a rendered waterfall, stat, and RED row, plus flame and Sankey renders.
- [Agent sessions](agent-session.md) — adapts agent sessions in the **Claude Code**, **Codex**, **GenAI**, and **OpenInference** dialects and explains coverage and pricing disclosure.
- [Incident composition](incident.md) — composes the incident template over the checkout export and shows how the failing service, exemplar trace, and headline are derived.
- [Live session frames](live-session.md) — builds the per-turn frame stream for the demo session and shows why every frame depends strictly on its own prefix.

Build the CLI first, or invoke it with `cargo run -q -p telorama --`:

```sh
cargo build -p telorama
```
