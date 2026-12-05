# LMAP-AS: tab suspend plan and reply parts (Lair @ 6b68cbdf)

Which hidden live browser tabs to suspend now (`planSuspend`, with its env config `suspendConfig`), and the split of a
long remote reply into JSON `reply-part` messages (`replyParts`). Hand Rust first (`hand/suspendparts.rs`), Pruv in
the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit 6b68cbdf)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/desktop/browser/tab-suspend.ts` `DEFAULT_BUDGET` / `DEFAULT_AFTER_MS` / `DEFAULT_IDLE_MS` / `RETRY_MS` | 6-13 | four const fns (`BATCH_MS` is timer-only, not ported) |
| same file, `SuspendConfig`, `suspendConfig` (inner `whole`) | 15-21 | `struct SuspendConfig`, `is_space`, `whole`, `suspend_config` (each env value a read `Option<String>`, R-6f-15) |
| `SuspendInput`, `SuspendPlan` | 23-31 | the tab list as three columns `last_used` / `agent` / `blocked` (id = index); `struct SuspendPlan` (internal) |
| `planSuspend` (filter + sort, `later`, the loop, the slow recheck) | 33-51 | `sorts_after`, `stable_order` (bottom-up merge sort, stable like `Array.prototype.sort`), `later`, `plan_suspend` + entries `plan_suspend_suspend` / `plan_suspend_recheck_at` |
| `src/remote/reply-parts.ts` `REPLY_PART_MIN` / `REPLY_PART_SIZE` | 5-6 | two const fns |
| `replyParts` | 8-17 | `utf16_len`, `hex_digit`, `push_unit`, `push_json_text` (JSON.stringify of a string), `astral_at`, `reply_parts` (internal) + entries `reply_parts_some` / `reply_parts_list` (LG-11) |

Not ported: `createSuspender` (timers and Electron views, line 64 on). The judge runs 59 lines in 2 pieces, each
asserted once against the file at 6b68cbdf, plus one appended line exporting the four tab-suspend constants.

## Run

```
python3 bench/l3/suspendparts/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/suspendparts/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/suspendparts/run.py --only perf --rounds 9   # M (100 tabs, 128 KB) and L (100,000 tabs, 8 MB) vs hand, alternating
```

`cases` needs Node 26 and the Lair checkout (`git show 6b68cbdf:...`), or `--lair-copy DIR` holding the two `src/`
files at that commit. Outputs go to `work/` (ignored). Every run also checks the structure (fn names of root.pruv and
hand in file order). The `C` case compares the six constants with the TS literals.

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `raw.trim()` also strips Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port trims ASCII white space only (`\t \n \v \f \r` and space). An env value like `" 7"` is 7 in Lair and the default in the port. Env values are set by hand in a test shell; the narrower rule is the port's intent. | spec.ts (the line with an ASCII-only trim) |
| KD-2 | none (documented) | A part may end inside a surrogate pair. `JSON.stringify` writes the lone half as `\udXXX` (lowercase); the port writes the same escape, so both columns hold the same bytes. Counted, not a difference. | lair.ts itself |

`\d` without the `u` flag is ASCII only, so non-ASCII digits (`٣`, `７`) fall back to the default on both sides; `Number`
of 1-9 ASCII digits equals the port's decimal parse. No bug rows.

## Results (2026-12-04)

- Source: 59 lines in 2 pieces match 6b68cbdf once each.
- Cases (Mac): 3370 (C 1, E 729, P 2407, R 233; boundary pins + 3000 random, seed 1).
  rs/rust: **0 unexplained differences**. KD-1 judged by spec: 247 (all E). KD-2 cut-pair cells: 52 (same bytes in
  both columns). The judge also asserts `planSuspend` leaves its list unchanged. rs/llvm (LGOPTSTR-L1, 2026-12-05): the same
  3370 cases, **0 unexplained differences**, same KD counts.
- Mutants (rs/rust): 25 of 25 killed, none survived: 15 detected by cases, 5 rejected by `ensures`,
  4 by `invariant_preserved`, 1 by `invariant_entry`. `trim_end` was first written as
  `hi > lo + 1`, which is equivalent (the leading trim already ate a lone space); it was replaced by an ASCII-space-only
  trailing trim, which cases detect. `whole_none` (unset gives 0, not the fallback) is rejected by `ensures`.
- Structure: 23 fns in root.pruv, 23 in hand, same names in the same order. Diff 0.

### Perf (PC Linux lane, 9 rounds, median, hand and Pruv timed alternately; ratio = Pruv / hand; allocs per round equal)

| lane | rs/rust M | rs/rust L |
|---|---|---|
| plan (suspend + recheckAt entries) | 0.985 | 0.837 |
| parts (`reply_parts_list`) | 0.994 | 0.978 |
| config (`suspend_config` on `&Option<String>` x3, 100,000 calls) | 0.836 | 0.865 |

rs/llvm (Mac smoke, 7 rounds, LGOPTSTR-L1): M plan 0.982, parts 0.932, config 0.982; L plan 0.834, parts 0.929,
config 0.958 (smoke only, counted in REMEAS-n). The earlier rs/rust plan debt (1.726 / 1.600, LMAPI-N2 runtime `requires forall`) is
gone with R-6f-13 / R-6f-14; the earlier table also timed every hand lane before every Pruv lane.

## Contracts

- `default_*`, `retry_ms`, `reply_part_*`: `result ==` the TS literal.
- `whole`: unset -> fallback; else fallback or 0..999,999,999. `suspend_config`: each unset field is its default,
  every field in 0..999,999,999.
- `stable_order`: same length, every element an index of `last_used`. `later`: result is some and <= `at`, equal to
  `at` or the old value.
- `plan_suspend` (and the two entries): suspend ids are tab indices, at most n; if every tab is unblocked and idle-due,
  all n are suspended; `recheckAt` is null or > now; a blocked idle-due tab forces a recheck.
  Inputs bounded to ±2^50 (TIME_LIMIT) and n < 2^30.
- `utf16_len`: 0..2*len, == len for ASCII. `push_json_text`: len grows by len(t)..6*len(t).
- `reply_parts_some`: for ASCII text, true exactly when len > 65536. `reply_parts_list`: empty or >= 3 parts; for
  ASCII, empty exactly when len <= 65536.

## Gaps

- LMAPAS-G1 closed (R-6f-15, 2026-12-04): `suspend_config` takes the three env values as read `Option<String>`
  entry params (Rust `&Option<String>`, as `std::env::var(..).ok()` gives them); the earlier port used
  `(set: bool, raw: str)` pairs. rs/llvm admits the same entry since LGOPTSTR-L1 (2026-12-05).
- LG-11: an entry result `Option<Vec<String>>` is refused (same message, "in the result"). Port: internal
  `reply_parts` + entries `reply_parts_some` (bool) and `reply_parts_list` (empty for null).
- LMAPI-N2: rs/rust plan perf above.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan 100t/131072b | 0.840 (0.836-0.850) | at or under hand |
| rs/rust | parts 100t/131072b | 0.960 (0.958-0.963) | at or under hand |
| rs/rust | config 100t/131072b | 0.909 (0.884-0.932) | at or under hand |
| rs/rust | plan 100000t/8388608b | 0.831 (0.807-0.844) | at or under hand |
| rs/rust | parts 100000t/8388608b | 0.973 (0.961-0.981) | at or under hand |
| rs/rust | config 100000t/8388608b | 0.922 (0.874-0.931) | at or under hand |
| rs/llvm | plan 100t/131072b | 0.885 (0.865-0.897) | at or under hand |
| rs/llvm | parts 100t/131072b | 1.018 (1.011-1.026) | over hand in every run |
| rs/llvm | config 100t/131072b | 0.777 (0.771-0.789) | at or under hand |
| rs/llvm | plan 100000t/8388608b | 0.897 (0.885-0.911) | at or under hand |
| rs/llvm | parts 100000t/8388608b | 1.029 (1.025-1.030) | over hand in every run |
| rs/llvm | config 100000t/8388608b | 0.774 (0.765-0.789) | at or under hand |
