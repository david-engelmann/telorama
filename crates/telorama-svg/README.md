# telorama-svg

The deterministic renderer of the telorama visualization engine. It takes a validated scene plus its data and produces an SVG diagram, or a standalone HTML page carrying one, byte for byte the same on every run.

Panels cover trace waterfalls, stat and RED summaries, service maps, sankey flow diagrams, latency heatmaps, flame graphs, agent run diagrams, turn-by-turn token burn panels, and agent state panels, headed by a 4-card executive KPI ribbon and numbered `Look here first` callout pills. A scene may carry a dark theme, whose palette is checked pair by pair against contrast floors computed from its own constants, and the two themes are proven to differ only in color. Renders made through the tools carry the ranked findings strip the scene crate derives.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/incident-dark.png">
  <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/incident.png">
  <img alt="The incident scene telorama composes for the checkout window" src="https://raw.githubusercontent.com/david-engelmann/telorama/main/docs/media/incident.png">
</picture>

The project lives at [github.com/david-engelmann/telorama](https://github.com/david-engelmann/telorama), with the [Handbook](https://david-engelmann.github.io/telorama/), [Static Gallery](https://david-engelmann.github.io/telorama/gallery/), and interactive [Verdict Studio](https://david-engelmann.github.io/telorama/viewer/).

telorama-svg is available under the MIT licence or the Apache License, Version 2.0, at your choice.
