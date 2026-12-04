# bench/l3/lgset1 — LG-SET-1: HashSet on rs/llvm, set dedupe and a keyword table

`root.pruv` and `hand/lgset1.rs` hold the same three fns (`own` is the Pruv copy of a borrowed `Vec<String>` slot,
R-6e-31f-1; hand uses `to_owned()` inline):

| Cell | Work per call | Pruv |
|---|---|---|
| `set_dedupe_i64` | 1,000,000 inserts of `(k % m) * 7919 % m` into a `HashSet<i64>` (200,003 distinct) | `set_new` / `set_insert` / `len`; rs/llvm uses the host `std::collections::HashSet<i64>` through foreign adapters |
| `set_dedupe_str` | 200,000 words (20,000 distinct) copied into a `HashSet<String>` | rs/llvm uses the native string-keyed table of `HashMap<String, V>` (LG-16, ORDER L-2) |
| `keyword_table` | a 48-keyword `HashMap<String, i64>` built once, then 400,000 token lookups | `map_get` + `match` stands in for `map_contains` (not in the checker yet, lane F) |

`python3 bench/l3/lgset1/run.py [--rounds N]` compiles on rs/rust and rs/llvm, links `harness.rs`, and times each cell
with hand and Pruv rounds alternating; it prints median ns per call, ratio Pruv / hand, allocations per call and the
answer (exit 1 on a mismatch). The allocation counter sees only the Rust global allocator: on rs/llvm the native
table's nodes and key copies come from `runtime.c`, so its rs/llvm Pruv count is not comparable to hand.

Numbers (PC Linux lane via work/gate/linuxrun.sh, 21 rounds, 2026-12-04):

| Cell | rs/rust ratio | rs/llvm ratio |
|---|---|---|
| set_dedupe_i64 | 0.932 | 1.007 |
| set_dedupe_str | 0.979 | 0.979 |
| keyword_table | 1.028 | 0.905 |

These numbers were taken before the review fix that moved the i64 `set_insert` length check out of the shim panic
path (the adapter now compares `len < 2^40` under default checks and returns -1 to the LLVM guard). PC remeasure owed.
