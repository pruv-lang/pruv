# Step 0 redesign

- Pass a scan as parallel columns, not a record slice: `ids` and `repo_keys` as `Vec<String>`, `has_repo`, `other`, `has_ts` as `[bool]` and `ts` as `[i64]`. Hand Rust uses the same column entry shape (R-6p-21 is absent from SPEC.md, so a borrowed record slice is not available; LMAPQL-G1/G2/G7).
- Kinds are enums (`ScanState`, `Phase`, `StatusKind`, `Follow`, `Other`). The host maps `Option` stamps to `has_ts` plus `ts`, and `Option<repo>` to `has_repo` plus `repo_keys`.
- Order results are row indices in a `Vec<i64>` (no `Vec<usize>`, LMAPLA-G1). `top_order` returns the head row of every top-level item; a head with at least two main rows on its repo is a group, and `group_children(key)` returns its children. `others_order` returns the `other` rows.
- Counts and sizes are `usize` in hand and `i64` with `requires` at the Pruv entry (usize entry params are rejected on rs/llvm, LMAPQT-G1); the harness converts.
- Strings compare by bytes with `str_cmp` and the group id `"g:" + key` is compared without being built (`group_cmp`).
- Not ported (host): `otherLabel` text, `missingEngines`, the millisecond constants and timers, DOM, IPC.

# Known differences

| ID | Detail | Cases |
|---|---|---:|
| LMAPRL-K1 | Lair compares ids with JS `<` (UTF-16 code units). The core compares UTF-8 bytes (code point order). They differ only when a supplementary character meets U+E000..U+FFFF at the same position. The judge runs the pinned code on order-preserving re-encoded ids as the specification and counts the cases where the pinned order differs. | 16 of 748 |
| LMAPRL-C1 | `total_of` clamps each count to [0, 2^40] so the `i64` sum cannot overflow. Host counts are far below it; the corpus stays below it. | 0 |

# Compiler gaps

| ID | Detail |
|---|---|
| LMAPRL-G1 | Column entry shape instead of `[ScanRow]` (R-6p-21 missing; cites LMAPQL-G1/G2/G7, LGOWNOUT-L1). |
| LMAPRL-G2 | No `sort_by` (MAIN-RI1, LMAPKG-G1): stable insertion sort over an index `Vec<i64>` in both hand and Pruv, O(n^2). |
| LMAPRL-G3 | `Vec<usize>` and `usize` entry params unsupported (LMAPLA-G1, LMAPQT-G1): `Vec<i64>` results, `i64` counts. |
| LMAPRL-G4 | No scalar `min`/`max` (only quantifiers): the count clamp is two branches where hand uses `u64::min` (see total_of perf). |
| LMAPRL-V1 | Map value facts need an explicit `map_lookup` invariant (LMAPDO-V1 pattern from actmarks). |
| LMAPRL-M1 | One mutant, flipping the row-versus-group branch of `item_before`, is equivalent: groups are appended after all rows, so the sort never compares a row against a later group. Not counted. |
