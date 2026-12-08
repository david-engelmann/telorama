# telorama Verdict Studio

The [telorama Verdict Studio](https://david-engelmann.github.io/telorama/viewer/) is a static web showcase that presents a recorded checkout incident investigation and recorded session frame streams across the **Claude Code**, **Codex**, **GenAI**, and **OpenInference** dialects.

Every SVG and investigation finding shown in the studio is pre-assembled directly from the committed test fixtures (`web/data/record.json`) through the exact same Rust pipeline used by the CLI and MCP server — scene composition, validation, finding ranking, frame building, and deterministic SVG rendering. Stepping between frames replaces the entire scene and recalculates turn-bounded evidence cleanly in both `Light`, `Dark`, and `Auto` themes, with one-click SVG export and a sticky Findings Inspector.

## Local development & static build

```sh
npm install
npm run build
```

`npm run build` outputs a purely static export into `out/` (configurable with `NEXT_PUBLIC_BASE_PATH` for subpath hosting such as `/telorama/viewer`). There is no backend server.

## Record freshness guarantee (`INV-91`)

Regenerate `web/data/record.json` directly from the Rust engine when fixtures or renderer outputs change:

```sh
UPDATE_RECORD=1 cargo test -p telorama-mcp --test viewer_record_tests
```

Running `cargo test -p telorama-mcp --test viewer_record_tests` without `UPDATE_RECORD=1` verifies that `web/data/record.json` matches current engine output and FNV-1a hashes byte for byte (`INV-91`), ensuring the studio never drifts from the deterministic Rust renderer.
