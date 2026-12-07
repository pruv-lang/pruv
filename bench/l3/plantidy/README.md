# LMAP-AW: Codex last plan and tab tidy (Lair @ b90b6c53)

The "last recorded plan" cut (`fit`: trim, drop empty items, 200 UTF-16 units per item, 30 items and `more`) with the
Codex plan text split (`codexPlan`: one item per line, list markers `-` `*` `N.` removed), and the end-of-turn tab
tidy pick (`planTidy`) with the per-project close count (`countByProject`). Hand Rust first (`hand/plantidy.rs`), Pruv
in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit b90b6c53)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/engine-import.ts` `LAST_PLAN_LIMITS` (+ `LastPlanItem`, `LastPlan` types) | 7-14 | `last_plan_items`, `last_plan_text` (const fns, LMAPAL-G2) |
| `src/backend/engine-import/plan.ts` `PlanStatus` | 6 | status as an i64 code: 0 pending, 1 in_progress, 2 completed, -1 none (`statusOf` stays on the host) |
| same file, `fit` (private) | 16-27 | `is_space`, `is_digit`, `trim_start`, `trim_end`, `utf16_cut`, `fit_text`, `struct LastPlan`, `pub fn fit(texts, statuses) -> Option<LastPlan>` (the hand shape; R-6p-21 `Option<S>` with `Vec<String>` fields) |
| same file, `codexPlan` | 160-164 | `strip_marker`, `pub fn codex_plan(text) -> Option<LastPlan>` |
| `src/desktop/browser/tab-tidy.ts` `LAST_TAB_LIMIT` (private) | 10-11 | `last_tab_limit` (const fn) |
| same file, `TidyInput`, `TidyPlan`, `planTidy` | 13-27 | `plan_tidy(ids: Vec<String>, blocked: Vec<bool>, has_last: bool, last: str) -> Vec<i64>` (columns per field, LMAPAM-P1; `lastTabId` as `(has_last, last)`, LMAPAS-G1; result = tab indices, the host maps them back to its records and their `projectKey` / `humanGen`) |
| same file, `countByProject` | 29-34 | `copy_text`, `struct ProjectCount`, `pub fn count_by_project(closed) -> Vec<ProjectCount>` (Vec + linear find in insertion order, like the Map; a struct-of-Vecs-free record Vec result) |

Not ported: `plain`, `statusOf`, `ClaudePlanTracker`, `opencodePlan`, `qwenPlan` (plan.ts), `createLastTabs` and
`createTurnTidy` (tab-tidy.ts). `at` only passes through `fit` (`at ? { at } : {}`), so the host keeps it and it is
not a param (the judge checks it passes through unchanged). `LastPlan | undefined` is `Option<LastPlan>` (None = undefined). The judge runs 51 lines in 5
pieces, each asserted once against the file at b90b6c53, plus one appended line exporting `fit` and `LAST_TAB_LIMIT`.

## Run

```
python3 bench/l3/plantidy/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/plantidy/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/plantidy/run.py --only perf --rounds 9   # codex M 64 KB / L 8 MB, count M 1,000x10 / L 100,000x1,000, tidy L 100,000
```

`cases` needs Node 26 and the Lair checkout (`git show b90b6c53:...`), or `--lair-copy DIR` holding the three `src/`
files at that commit (used on the PC lane). Outputs go to `work/` (ignored). Every run also checks the structure (fn
names of root.pruv and hand in file order). The `L` case compares the three constants with the TS literals.

## Known differences (KD) and the intent / bug / accident split

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent (ASCII port) | `trim()` and `\s` also match Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port uses ASCII white space only (`\t \n \v \f \r` and space). `"a "` stays as is; `"- a"` keeps its marker. | kd1.ts: the three `trim()` and the `\s+` replaced by ASCII-only forms |
| KD-2 | accident | `text.slice(0, 200)` counts UTF-16 units and can end between the halves of a pair, leaving a lone high surrogate that UTF-8 cannot hold; the port leaves the whole pair out (199 units). | spec.ts: kd1.ts plus a cut that drops a trailing lone high surrogate |

The judge prints three columns (lair.ts, kd1.ts, spec.ts); a case where lair.ts and spec.ts differ is counted under
the KD row whose edit makes the difference. `\d` without the `u` flag is ASCII, so `١.` / `１.` are not markers on
either side. `/\r?\n/` is the port's split on `\n` with one trailing `\r` dropped (the ASCII trim would drop it too).

Kept as Lair does it (accidents, not changed): a bare marker line (`-`, `- `, `1.`) stays an item `-` / `1.` (the
trim removes the space the marker needs); a CR-only line end (`a\rb`) does not split; the second `.trim()` after the
marker strip changes nothing (the marker's `\s+` is greedy and the end is already trimmed), so a mutant that drops it
is equivalent and is not in the list. No bug rows.

## Results (2026-12-07, GAPFIX-3B2, re-port on the R-6p-21 record ABI)

- Entries are the hand shape now: `fit`, `codex_plan` return `Option<LastPlan>`, `count_by_project` returns `Vec<ProjectCount>`;
  the seven wrapper entries are gone. Structure: 15 fns in root.pruv, 15 in hand, same names in the same order.
  (The `LastPlan` result with three `Vec` fields works on both back ends for free: a struct-of-Vecs result is not a gap here.)
- Cases (Mac, default 3000 random, seed 1): 3235 on rs/rust and on rs/llvm, **0 unexplained differences** (KD-1 / KD-2 counts unchanged).
- Mutants (rs/rust, 300 random): all 25 detected or rejected (`more_value` and `count_key` anchors moved to the new bodies).
  The `ensures` on `fit` / `codex_plan` were dropped (Option contents cannot be stated; LG-14); invariants and `requires` stay.
- Perf (PC Linux lane, K=3 alternating processes, 9 rounds, median; ratio = Pruv / hand; allocs and peak heap equal unless noted; RSS 1.000 everywhere):

| cell | rs/rust | rs/llvm |
|---|---|---|
| codex M 64 KB / L 8 MB | 0.881 / 0.920 | 0.980 / 0.982 |
| count M 1,000x10 / L 100,000x1,000 | 0.967 / 1.012 | 1.103 / 1.144 |
| tidy L 100,000 | 0.959 | 1.449 (allocs 17/16, peak heap 1,648,568 / 1,048,576) |

  Over 1.0x: rs/rust count L 1.012 (one K=3 run, not noise-checked), rs/llvm count M/L 1.10/1.14 and tidy L 1.449 (tidy takes
  `Vec<String>` and `Vec<bool>` params: LMAPAU-P1 family, not re-investigated here).

## Contracts

- `last_plan_items` / `last_plan_text` / `last_tab_limit`: `result ==` the TS literal.
- `trim_start` / `trim_end`: result in `lo..hi` on a char boundary, everything skipped is white space, the byte at the
  new edge is not. `utf16_cut`: on a char boundary in `lo..hi`; an ASCII first byte with a positive limit moves it; for
  ASCII text the cut is exactly `min(hi - lo, limit)` bytes.
- `fit_text`: never longer than its input, at most 200 bytes for ASCII, non-empty when the first byte is printable
  ASCII.
- `fit`: at most 30 items, one status per item, `0 <= more <= n`, `more > 0` only with 30 items,
  `n <= 30` gives `more == 0`.
- `strip_marker`: no change, or the new start is at least 2 bytes on and follows a white space byte; a first byte above
  `9` that is not `-` / `*` is never a marker. `codex_plan`: at most 30 items, `more >= 0`.
- `plan_tidy`: indices strictly increasing, in range, never a blocked tab; with no last tab and nothing blocked, every
  index.
- `count_by_project`: at most n keys, at least one when n > 0, every count in `1..n`.

## Gaps

- LMAPAW-G1: the `Option<LastPlan>` compile gap is closed by R-6p-21; the row stays open for perf (rs/llvm count 1.10-1.14, tidy 1.449 with extra peak heap).
- LG-14: `Vec<String>` elements cannot be read in contracts, so "a non-blank text gives a plan" cannot be pinned on
  `fit` / `codex_plan`; the pin sits on `fit_text` instead.
- R-6e-9: a `Vec<String>` element is a view only as a direct `str` argument of a user fn (not inside `subview` /
  `string_from`), hence the `fit_text` and `copy_text` helpers (the hand has them too).
- LMAPAU-P1: rs/llvm allocations above.
- LMAPAT-G1 (host boundary): a JS string with a lone surrogate has no UTF-8 form and there is no lossy decode, so the
  host must convert such text before calling the port (KD-2 is the port's own cut, not this).
- LMAPAS-G1: `lastTabId: string | null` as `(has_last, last)`.
