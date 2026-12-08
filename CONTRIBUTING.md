# Contributing to telorama

Thank you for helping improve `telorama`!

## Scope principles

Before proposing a feature, please check [docs/INVARIANTS.md](docs/INVARIANTS.md) and [docs/ROADMAP.md](docs/ROADMAP.md). `telorama` intentionally preserves five scope boundaries:

1. No datastore (telemetry arrives per run; nothing persists across runs).
2. No custom query language.
3. No interactive dashboard builder.
4. No alerting engine.
5. No hosted renderer or outbound network requests in any crate.

All public library items carry documentation (`#![deny(missing_docs)]`), and every diagram guarantee maps to a test in the workspace.

## Local verification

Run the full check suite from the repository root before opening a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo test --locked --workspace
```

If you change fixture renders, palette rendering, or showcase records:

- Update golden SVGs only deliberately with `UPDATE_GOLDENS=1` and inspect diffs carefully (`themes_differ_only_in_color` must hold).
- Regenerate the static gallery with `UPDATE_GALLERY=1 cargo test -p telorama-svg --test gallery_tests`.
- Regenerate the Verdict Studio record with `UPDATE_RECORD=1 cargo test -p telorama-mcp --test viewer_record_tests`.

## Code of Conduct

Please follow the [Contributor Covenant](CODE_OF_CONDUCT.md) in all repository interactions.
