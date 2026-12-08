# Honesty & Invariants

Every diagram claim in `telorama` is enforced in Rust before rendering begins:

1. **Percentiles only** — duration statistics allow `p50`, `p95`, `p99`, `count`, `rate`, `error_ratio`, and `last`. Asking for an average duration fails validation (`INV-2`).
2. **Explicit provenance** — every data source declares its kind, exact query or trace ID, and sampling state (`sampled`, `unsampled`, or `unknown`). Nothing about provenance is implied (`INV-3`).
3. **Conserved Sankey flows** — every Sankey panel names a residual bucket (`residual`) where unstageable or cyclic ancestry lands visibly (`INV-4`).
4. **Real histogram buckets** — heatmaps declare strictly increasing `le` edges on the data entry. No interpolated surfaces (`INV-6`).
5. **Verified flame counts** — profile flame graphs declare a sample type, floor, and exact sample count, refusing to render on mismatch (`INV-5`, `INV-30`).
6. **Color is never the only channel** — error spans carry bold `· error` text markers in addition to vermillion color (`INV-21`).
7. **WCAG contrast floors** — both light and dark palettes are verified pair-by-pair against contrast floors in the test suite (`INV-75`), and both themes differ strictly in color only (`INV-76`).
8. **Byte-for-byte determinism** — identical spec + identical data + identical engine version always produce the exact same SVG bytes regardless of input ordering (`INV-18`).

See [docs/INVARIANTS.md](https://github.com/david-engelmann/telorama/blob/main/docs/INVARIANTS.md) for the complete 94-invariant traceability ledger.
