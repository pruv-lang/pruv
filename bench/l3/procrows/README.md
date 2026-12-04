# LMAP-BB procrows: the process table parsers

Lair `src/backend/system-resources/processes.ts` at commit `5a1b2e62` ported to Pruv (`root.pruv`). The same structure
is written by hand in Rust (`hand/procrows.rs`). Both are judged against the Lair source lines run by Node.

## Pieces

| Lair (5a1b2e62) | line | Pruv entries |
|---|---|---|
| `MONTHS` | 23 | `months` |
| `normalizeStart` | 26 | `normalize_start` |
| `parsePs` (without the `start` field) | 38 | `ps_pid` `ps_ppid` `ps_pgid` `ps_cpu` `ps_memory` `ps_start_text` |
| `TICKS_AT_EPOCH` | 56 | `ticks_at_epoch` |
| `parseWindowsProcesses` | 59 | `win_pid` `win_ppid` `win_memory` `win_cpu_has` `win_cpu` `win_start_has` `win_start` |
| `parseProcStat` | 78 | `proc_stat_has` `proc_stat_start` `proc_stat_ticks` |
| `childIndex` | 160 | `child_index_keys` `child_index_ends` `child_index_rows` |
| `subtreeOf` | 171 | `subtree_of` (rows as columns; returns row indices) |

Results come back one field per entry (LMAPAH-G1). A row list becomes one column per field. A `null` becomes a
`*_has` column next to the value.

- `childIndex` returns three columns:
  - `keys`: parent pids in insertion order.
  - `ends`: the cumulative end of each key's list.
  - `rows`: row indices.
- `subtreeOf` takes the row columns (`pids`, `ppids`, `starts`, `has_start`) and builds both maps itself:
  - `byPid` is `new Map(rows.map(...))`, so the last row with a pid wins.
  - The child index is built the same way as `childIndex`.

The judge in `judge.mjs` (LMAP-O form):

- `run.py` copies the exact source lines (lines 23-47, 56, 58-68, 77-85 and 159-186) into `work/lair/lair.ts`.
  - It asserts that each piece occurs exactly once at the commit.
  - `parseLstart` comes along only because `parsePs` calls it.
  - One line is appended to export `MONTHS` and `TICKS_AT_EPOCH`.
- `spec.ts` is `lair.ts` with the `SPEC_EDITS` (the KD rows below).
- Every case prints `ts\tspec`. Hand and Pruv must equal `spec`.
- A case where `ts != spec` is counted under its KD row.

## Run

```
python3 run.py                    # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases       # --random N (default 3000) --seed N
python3 run.py --only mutants
python3 run.py --only perf        # --cells 500,20000 --rounds 9
```

`--lair-copy DIR` reads the file from a folder instead of `git show 5a1b2e62:` in `/Users/spica4345/Projects/lair`.
Build output goes to `work/` (excluded).

## KD rows (where the port is defined to differ from JS)

| KD | JS | Port (`spec.ts` edit) |
|---|---|---|
| KD-1 | `\s` and `trim()` take Unicode white space (NBSP, U+1680, U+2028/9, U+3000, BOM, ...) | white space is ASCII `[\t\n\v\f\r ]` only, in `normalizeStart`, the ps and Windows regexes and the `/proc` stat split |
| KD-3 | `\d+` / `Number()` of a long digit run rounds to f64 | a number field is 1..15 digits (Windows ticks 1..18); a longer field means no row. A ps cpu text with more than 15 digits is `NaN` |
| KD-4 | Windows start is `Math.round((ticks - TICKS_AT_EPOCH) / 10_000)` in f64 | the exact integer rounding, `(ticks - epoch + 5000) / 10000` (spec: BigInt) |
| KD-5 | `/proc` stat fields go through `Number()` (`+5`, `-1`, `1e3`, `0x1f`, `.5`, `Infinity`, 16+ digits, ...) | a field is a 1..15 digit token, otherwise `NaN`, which gives `null` |

`ps_cpu` returns `m / scale` as f64, with the digits as `m` and `10^decimals` as `scale`. With at most 15 digits this is
exactly `Number(text)`, and the bits are compared.

## Results (seed 1, 3000 random + pins = 3108 cases)

| back end | cases | unexplained differences | `ts != spec` (KD) |
|---|---|---|---|
| rs/rust | 3108 | 0 | 1582 (KD-1 170, KD-1/3 676, KD-1/3/4 429, KD-1/5 307) |
| rs/llvm | 3108 | 0 | 1582 (same) |

A KD count is per case kind, not per cause. A ps case is labelled KD-1/3 whichever of the two made it differ.

- Structure: 42 fns in `root.pruv` and in `hand/procrows.rs`, the same names in the same order (`check_structure`).
- Mutants: 20 edits of `root.pruv` (rs/rust).
  - 6 are rejected by the verifier: ticks_epoch, space_set, norm_space, ps_digits15, win_ticks18, stat_len.
  - The other 14 are detected by the cases.
  - 0 survived.

## Perf (PC Linux lane, median of 9 rounds, ratio = Pruv / hand)

| lane | rows | rs/rust | rs/llvm |
|---|---|---|---|
| ps (pid + cpu + startText) | 500 | 0.757 | 0.899 |
| ps | 20000 | 0.836 | 0.923 |
| win (pid + start) | 500 | 1.015 | 1.299 |
| win | 20000 | 0.833 | 1.151 |
| stat (one line × rows) | 500 | 1.022 | 1.049 |
| stat | 20000 | 1.090 | 1.057 |
| tree (subtree of pid 1, fan-out 8) | 500 | 1.266 | 1.664 |
| tree | 20000 | 1.242 | 1.655 |

Allocations per round are equal on ps / win / stat for rs/rust; rs/llvm has a few more (PruvOwned rewrap).

`tree` is over 1.0×. The hand uses a `HashSet` for `seen`, and so do the 24/34 allocations. Pruv uses a
`HashMap<i64,i64>` with `map_get` + `match` (37/57 allocations) because of these gaps:

- **LMAPBB-G1:** `HashSet` is refused on llvm ("HashSet needs the Rust backend"), and there is no `map_contains`.

rs/llvm `win` and `tree` also pay the LMAPAU-P1 rewrap cost.

## Contracts

All entries verify on rs/rust and rs/llvm (`pruvc ... --manifest pruv.json` → `{"ok": true}`). The main contracts:

- `ticks_at_epoch` and `months` are pinned by their `ensures` (len 12, the constant).
- `is_space` / `is_digit` state the exact byte sets (KD-1).
- `digits_value` takes ≤ 18 digits, gives a result < 10^18, and < 10^15 for ≤ 15 digits (KD-3: every `Number()` exact).
- `cpu_parts` gives `m < 10^15` and `scale ≤ 10^15`.
- `normalize_start` gives `len(result) <= len(text)`.
- `ps_line` / `parse_ps` keep the column lengths equal and the text ranges in bounds.
- `space_end` / `digits_end` give exact scan postconditions.
- `child_index` / `subtree_of` index bounds are proved by loop invariants. The `total <= n` and `len(found) < n` guards
  never fire on real input; they are the proof's bounds.

## Candidate row

- `parseLstart` (line 29) is not ported. It needs a local time-zone civil date → epoch ms, `new Date(y, m, d, h, mi, s)`
  in the host time zone, and there is no LG row for that.
- Candidate: "local civil date → epoch ms (host tz)". Until then the host computes `start` from `startText`.
