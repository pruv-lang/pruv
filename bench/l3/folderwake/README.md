# LMAP-MM: folder wait wake order and hold prefix

Port of the pure parts of `src/backend/folder-wait.ts` lines 97-218 at Lair `b7af0679`. Hand Rust is `hand/folderwake.rs`; Pruv is `root.pruv`. The host keeps the wait records, timers, engine updates and the `scheduleLimitStop` side effect.

## Entries

| Entry | Meaning |
|---|---|
| `wake_order(created)` | Indices of the waiters sorted by creation time ascending (stable; ties keep input order). |
| `skip_code(9 flags)` | 0 go on, 1 stop the whole pass (closing / maintenance), 2 skip this waiter, 18 skip and mark `wakeSkipped` (preparing). Busy, engine and gone skips are not observable apart, so they share 2. |
| `target_code(check_pending, limit_stop)` | 5 wait for the state check, 6 drop the waiter (limit), 0 start. The host asks for `limit_stop` only when `check_pending` is 0, so the side effect is not triggered early. |
| `hold_prefix(wait_id, has_wait, prefix)` | `[found, start, end]` as UTF-8 byte offsets. An empty engine part is "not found" (TS `''` is falsy); `has_wait` 0 is always "not found". |
| `queue_after_drop`, `queue_after_hold` | Queue edits by integer id and waiting flag: `[changed, kept indices...]` and `[changed, held flag per item...]`. |

## What is proved and what is judged

Proved: result ranges, the skip/target code tables, hold_prefix offsets, queue edit shapes. Not proved: sort order and stability of `wake_order` (contract gap; judged by Node, rows LMAPKF-C1 / LMAPJR-V1 / LMAPKG-G1). An attempt to prove the order through `push_sorted` invariants failed at the inner loop and was dropped.

Known differences: KD-1, `Date.parse` NaN inputs are outside the range; `hold_prefix` offsets are byte offsets; position counters are i64 in Pruv and `usize` only in `hold_prefix` (no `Vec<usize>` on this base, LMAPLA-G1).

## Running

```
python3 bench/l3/folderwake/run.py --lair-copy DIR
python3 bench/l3/folderwake/run.py --only structure|cases|hand|mutants|perf --lair-copy DIR
```

`DIR/src/backend/folder-wait.ts` is the file from the Lair commit above. 4550 cases (all 512 skip flag combinations, targets, prefixes, queues, boundaries, 1000 seeded random). Seven mutants: tie_order, reverse_time (judge), stop_flag, skip_mark, empty_engine, drop_any_state, drop_keep_hits (proof). Perf smoke cells: wake_order L, hold_prefix M, skip_code tiny; set `FOLDERWAKE_PC_LINUX=1` for the "smoke, PC Linux" label.
