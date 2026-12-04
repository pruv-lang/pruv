# LG-MAP-L perf smoke: set / map params + contains

Smoke only, counted in REMEAS-n. `root.pruv` builds a `HashSet<i64>` and a `HashMap<String, i64>` (half the keys) in
the entry and reads them through `&` fn params with `set_contains` / `map_contains`; `hand.rs` is the same in hand Rust
(std `HashSet` / `HashMap`, default SipHash 1-3). Pruv on rs/rust uses std with the same hasher. On rs/llvm the
`HashSet<i64>` is the host std set (SipHash 1-3, same as hand) and the `HashMap<String, _>` is the native string table
(FNV-1a), so the String-map half does not use hand's hasher.

PC Linux lane, 2026-12-05, median of 9 (`python3 bench/l3/setmap_smoke/run.py`):

| Cell | rs/rust Pruv / hand | rs/llvm Pruv / hand |
|---|---|---|
| M 1,000 keys | 1.006 | 1.169 |
| L 100,000 keys | 0.963 | 1.141 |

All cells under 1.5x.
