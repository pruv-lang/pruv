# Turn and record diff merge

Lair source at `8bd726318597f67d989e4899e36a423cdec03a51`.

| Piece | Lair lines | Port |
|---|---|---|
| Known caps | `src/shared/turn-diff.ts` 7, 17 | `turn_diff_known_max`, `record_diff_known_max` |
| Signature storage | `src/renderer/state.ts` 1176–1177, 1193 | Host WeakMaps |
| `knownTurnsOf` | `src/renderer/state.ts` 1180–1190 | `known_turns` |
| `knownRecordsOf` | `src/renderer/state.ts` 1197–1215 | Two calls to `known_records` |
| `mergeRecordArray` | `src/renderer/state.ts` 1218–1236 | `merge_array` |
| `mergeRecordDiff` | `src/renderer/state.ts` 1239–1244 | Two `merge_array` plans and `record_diff_result` |
| `mergeTurnDiff` | `src/renderer/state.ts` 1247–1265 | `merge_turns` |

## Plan and host

A plan is `[status, ...codes]`. Status 0 leaves the original array unchanged (TypeScript `undefined`), 1 returns a merged array and 2 signals `null`. Code `c >= 0` selects received index `c`. Code `c < 0` selects kept index `-1 - c`. Received duplicates take the last occurrence. Kept duplicates take the last record or earliest turn. A failed plan retains codes up to the first missing slot. For records, the combined result is `-1` on failure, or a mask with bit 0 for delegations and bit 1 for compactions.

The host owns the objects and their signature WeakMaps, prepares the `has_sig` columns, and assembles the known objects and ID maps. It replays plans to select objects and record string signatures for received items, including the successful prefix of a failed plan. It replays both record plans before applying the combined result.

## Known differences

| Case | Lair | Port spec and judge |
|---|---|---|
| KD-1: `__proto__` in a known object | Assignment to a plain object produces no own entry for this ID, but consumes a cap slot. ID maps retain it. | A dictionary can retain the ID. The judge checks the original omission and map, then reruns Lair with the ID renamed to check the port's entry and cap. Merge maps use the original ID. |

## Running

From this directory:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only hand --lair-copy DIR
python3 run.py --only cases --backend llvm --lair-copy DIR
python3 run.py --only mutants --lair-copy DIR
python3 run.py --only perf --rounds 5 --reps 1000
```

Supply `--lair-copy DIR` to either command on a machine without the Lair repository. Put the two source files at their paths in the table under `DIR`. Otherwise the judge reads from `~/Projects/lair` using `git show`. It checks each range's first line and SHA-256, adds the omitted closing braces and a host record WeakMap, then lets Node strip the types. Use Node 22.13 or later. Use `--seed` and `--random` to vary the 1,000 default random cases.

The hand lane uses plain `rustc`. The full run uses an existing `pruvc-rs` (override with `PRUVC_RS`), covers both backends by default, and needs Clang for LLVM. Mutants must be killed by proof or by the Lair judge.

Perf smoke reports medians for alternating hand and Pruv rounds, with allocation and reallocation counts per call. Cells are 200 and 5,000 turns for `known_turns`, 50 and 2,000 mostly kept turns for `merge_turns`, and a tiny `record_diff_result` cell, the shape of gap LMAPJE-P1 (it did not show here: 1.00-1.11x). Use `TURNMERGE_PC_LINUX=1` for the PC Linux label. There is no performance gate.

## Contract gaps

Judged by the Node judge only; the proofs do not state them (LMAPKF-C1 shape; the map facts are the LMAPFU-V1 / LMAPDO-V1 family).

- `merge_array` / `merge_turns` / `merge_walk`: codes after the first slot are not tied to the id in that slot, nor is a code's range; a kept hit in the first slot is not pinned; "status 2 exactly when some id is in neither map" is not stated. The `last_kept_turn` mutant (earliest-wins replaced by last-wins) passes the proof and is killed only by the judge.
- `index_last` / `index_first`: only one key (the last / first id) is pinned, not the duplicate rule for every key.
- `known_turns` / `known_records`: when the result is at the cap, that it holds the newest (oldest) flagged positions is not stated.

## Perf smoke (PC Linux, 2026-12-06, no gate)

Two runs of `--rounds 9 --reps 2000`, Pruv / hand. Smoke only, owed to REMEAS-n.

| Cell | rs/rust | rs/llvm |
|---|---|---|
| known_turns/M | 1.12, 1.21 | 1.51, 1.52 |
| known_turns/L | 1.23, 1.36 | 2.08, 1.58 |
| merge_turns/M | 1.17, 1.01 | 0.52, 0.44 |
| merge_turns/L | 0.98, 1.01 | 2.28, 1.90 |
| record_diff_result/tiny | 1.00, 1.00 | 1.11, 1.00 |

- `known_turns` rs/llvm (LMAPAN-P2, per-push cost): the IR calls the out-of-line `@pruv_vpush__i64` on a by-memory vector for every push, with a move-out and `pruv_vdrop__i64` around it; hand Rust pushes inline. The binding uses the typed entry, so there is no per-call bool scan. Read from the IR, not isolated by experiment.
- `merge_turns/L` rs/llvm (LMAPHW-P3 family, runtime string map): the IR uses `pruv_str_map_*` (40-byte slots, linear probing, own hash) where hand and rs/rust use std `HashMap`. Replaying the hash over the 1,997 kept keys gives 1.42 mean probes, so clustering does not explain it. The cell where this map is faster (M) uses the same code. Not profiled.
- `known_turns` rs/rust 1.12-1.36x: under 1.5x, not investigated.
