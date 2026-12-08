# Privacy & Offline Guarantees

`telorama` processes telemetry exclusively on the files and tool payloads you hand it:

- **Zero network in the render path** — none of the five Rust crates include HTTP client dependencies or make outbound network requests.
- **Self-contained exports** — rendered SVGs, `render-html` standalone pages, `docs/gallery.html`, and the `ui://telorama/scene` MCP Apps view contain zero external fonts, zero external images, and zero remote script or API fetches (`connect-src 'none'`).
- **No phone-home or usage telemetry** — neither the CLI nor `telorama-mcp` collects, logs, or transmits analytics.
- **Synthetic committed fixtures** — all example traces, profiles, and agent sessions in the repository are synthetic test fixtures; no private or customer telemetry is committed.
