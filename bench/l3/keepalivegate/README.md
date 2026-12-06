# LMAP-MZ engine keepalive decisions

Decisions ported from `src/backend/engine-keepalive.ts` of Lair `417befa1`.

| Original lines | Entry |
| --- | --- |
| 8–12, 46–48, 56–57 | `default_max`, `default_value` (default options) |
| 55, 133–148 | `age_secs` (millisecond floor) and `take_gate` (rejection order) |
| 173–179, 183–184 | `park_gate` (rejection order) and `idle_pick` (idle time choice) |
| 183–194 | `evict_count` (eviction count) and `evict_index` (earliest entry choice) |
| 195–197 | `expiry` (expiry time sum) |

Flags and verdicts are `i64` codes. For both gates 0 means pass; the other codes are listed in the notes. Memory is in whole bytes; times and idle durations are whole milliseconds. `evict_count` fixes the closing count from before this park and reduces the remaining count until room opens up. `evict_index` picks the first index of the minimum among times passed in map order; an empty array returns 0. The host repeats index choice and deletion once per eviction.

The host keeps map lookup and same-key replacement, closures and timers, async close and revalidate calls, scope matching, `fingerprintOf` and `stableJson`, `now()`, `availableMemory()`, callbacks and diagnostic output. The Node oracle checks the hash of original lines 8–244 one by one and runs the original functions with the host dependencies stubbed.

## Running

Needs Python 3, Node with `stripTypeScriptTypes`, a built Rust Pruv compiler, Rust and Clang. Set `PRUVC_RS` and `PRUV_CLANG` to point at the tools if needed.

```sh
python3 run.py --lair-copy .lair-copy --perf --rounds 3
```

The runner compares hand and Pruv on the same cases for rs/rust and rs/llvm. Rust backend mutants are built with `--no-verify`. `--seed` and `--random` adjust the random cases. Optional timing covers a small cell per function, `evict_index L` over 4,096 entries, and `take_gate M`, which parses the take rows of generated text and then calls `take_gate` in a loop.

| Gap row | Coverage |
| --- | --- |
| LMAPKF-C1 / LMAPJR-V1 | The `evict_index` contract states the index range and the choice for lengths 0–2. The exact minimum and first-tie choice on longer arrays, and the order of consecutive evictions, are checked by the Node oracle only. |
