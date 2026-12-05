# Audit record decisions (LMAP-GX)

The hand Rust and Pruv ports use the same functions, loops, and branches. The entries take borrowed strings and allocate nothing. The Pruv base is `f3c525d7`. The Node judge pins the Lair source at `16373fdf`, checks the exact lines it executes, strips types, and supplies in-memory file names and deletion results to `pruneAudit`.

| Lair source | Entries |
| --- | --- |
| `audit-log.ts:10–14`, `input-limits.ts:6` | `id_ok`, `key_ok`, `text_max`, `list_max`, `page_max` |
| `audit-log.ts:37–55` | `actor_code`, `value_code`, `text_cut` |
| `audit-log.ts:138–150` | `cutoff_of`, `month_expired` |
| `audit-log.ts:154,161,171–179,183–184` | `newer_first`, `keep_event`, `page_limit`, `page_more` |

`month_expired` accepts zero-based month indices 00–99 and applies the `Date.UTC` remapping for years 0000–0099. Equality with the cutoff expires the file. A source code of 0 disables source filtering. Codes 1, 2, and 3 select app, door, and backend.

The host owns file I/O, JSON parsing and row shape checks, `randomUUID`, `Date.parse` and `toISOString`, the `AUDIT_ACTIONS` lookup and known category/action decision, the sort, and the seen set. It registers IDs after duplicate detection and before the remaining filters. For supplied event IDs and the six target keys, the host calls `id_ok`. For arrays, it keeps the first `list_max()` string elements and cuts each with `text_cut`. For page limits it handles NaN and floors numeric values before calling `page_limit` (LG20-L1).

## Known differences

| Row | Spec used by the judge |
| --- | --- |
| Surrogate cut | Stop before a supplementary scalar that would straddle the 200th UTF-16 unit. Return a UTF-8 byte offset. |
| Missing actor ID | A missing ID yields a false host flag. The TS regex coerces missing owner-device or participant IDs to the string `undefined`. |
| Unicode order | Compare UTF-8 bytes in the comparator and event filters. Relative order differs from UTF-16 for supplementary scalars versus U+E000–U+FFFF. |

For LMAPDR-G1, `descending` calls `str_cmp` with reversed arguments. The remaining byte walks use usize counters with casts to i64 at access sites. The verifier proved the `text_cut` bounds and UTF-8 boundary, the `newer_first` range and equality in both directions, and the exact page clamp. It also proved the exact civil-month formula, the exact cutoff verdict of `month_expired` for one well-formed name per source, and for `keep_event` that an event at the cutoff with no filters is kept while a category or person mismatch drops it.

## Running

Use Python 3, Node, rustc, and a prebuilt Pruv compiler for the Pruv lanes. Set `PRUVC_RS` to the compiler path when needed. The LLVM lane uses the repo's shared LLVM build helpers.

```sh
python3 run.py --only cases --hand-only
python3 run.py --lair-copy /path/to/lair-copy
python3 run.py --lair-copy /path/to/lair-copy --only cases
python3 run.py --lair-copy /path/to/lair-copy --only mutants
python3 run.py --only perf
```

The Lair copy needs `src/backend/audit-log.ts` and `src/backend/input-limits.ts` from the pinned commit. The default run checks hand and Pruv on rs/rust and rs/llvm, checks five mutations on rs/rust, and prints Pruv/hand timings for one million calls per cell per round. Timing order alternates across rounds. The timing ratios are informational. The runner removes its temporary directories on exit.

Results on the PC Linux lane: 3,340 cases on rs/rust and rs/llvm, hand and Pruv, zero unexplained differences and 38 known differences per lane (24 surrogate cuts, 2 missing actor IDs, 12 Unicode-order cases). All five mutations are killed: three by the verifier and two by the case comparison.

Perf smoke (PC Linux, 5 rounds, median Pruv/hand; counted numbers are owed to a quiet remeasure):

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `keep_event` | 1.03 | 0.77 |
| `month_expired` | 1.02 | 0.91 |

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.4-2.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | keep_event | 0.986 (0.976-0.989) | at or under hand |
| rs/rust | month_expired | 1.020 (1.019-1.021) | over hand in every run |
| rs/llvm | keep_event | 0.745 (0.739-0.764) | at or under hand |
| rs/llvm | month_expired | 0.914 (0.910-0.917) | at or under hand |
