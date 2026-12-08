# Security Policy

## Reporting a vulnerability

If you discover a security issue in `telorama` or `telorama-mcp`, please do **not** open a public issue with exploit details.

Instead, report it privately via GitHub Security Advisories at:

- https://github.com/david-engelmann/telorama/security/advisories/new

Include steps to reproduce, the affected version or commit, and any synthetic input that triggers the issue.

## Security guarantees

- **Offline by construction**: None of the five Rust crates link an HTTP client or perform outbound network requests.
- **No external scripts or fonts**: All HTML/SVG outputs (`ui://telorama/scene`, `docs/gallery.html`, `telorama render-html`, and `telorama frames --html`) are self-contained (`connect-src 'none'`).
- **Hostile input escaping**: Every telemetry string written to SVG or HTML passes strict XML/HTML character escaping (`INV-88`), and depth/size bounds (`MAX_AGENT_NESTING`) protect stack recursion (`INV-87`).
