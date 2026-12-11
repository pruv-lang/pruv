# LMAP-AW / LMAP-ADD: Codex last plan and tab tidy (Lair @ dc75b4738)

The "last recorded plan" cut (`fit`: trim, drop empty items, 200 UTF-16 units per item, 30 items and `more`) with the
Codex plan text split (`codexPlan`: one item per line, list markers `-` `*` `N.` removed), and the end-of-turn tab
tidy pick (`planTidy`) with the per-project close count (`countByProject`). Hand Rust first (`hand/plantidy.rs`), Pruv
in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/engine-import.ts` `LAST_PLAN_LIMITS`, `LastPlanItem`, `LastPlan` | 7-14 | `last_plan_items`, `last_plan_text` (const fns, LMAPAL-G2); `LastPlanItem { text: String, status: Option<PlanStatus> }`, `LastPlan { items: Vec<LastPlanItem>, more: usize }` (`more == 0` is no `more`) |
| `src/backend/engine-import/plan.ts` `PlanStatus` | 6 | `enum PlanStatus { Pending, InProgress, Completed }` (`statusOf` stays on the host) |
| same file, `fit` (private) | 16-27 | `is_space`, `is_digit`, `trim_start`, `trim_end`, `utf16_cut`, `fit_text`, `fit(entries: Vec<LastPlanItem>) -> Option<LastPlan>` |
| same file, `codexPlan` | 160-164 | `strip_marker`, `codex_plan(text) -> Option<LastPlan>` |
| `src/desktop/browser/tab-tidy.ts` `LAST_TAB_LIMIT` (private) | 10-11 | `last_tab_limit` (const fn) |
| same file, `TidyInput`, `TidyPlan`, `planTidy` | 13-27 | `TidyInput { id: String, blocked: bool }`, `plan_tidy(tabs: Vec<TidyInput>, last_tab_id: Option<String>) -> Vec<usize>` (result = tab indices; the host maps them back to its records and their `projectKey` / `humanGen`) |
| same file, `countByProject` | 29-34 | `copy_text`, `ProjectCount { project_key: String, count: usize }`, `find_key -> Option<usize>`, `count_by_project(closed) -> Vec<ProjectCount>` (Vec + linear find in insertion order, like the Map) |

Not ported: `plain`, `statusOf`, `ClaudePlanTracker`, `opencodePlan`, `qwenPlan` (plan.ts), `createLastTabs` and
`createTurnTidy` (tab-tidy.ts). `at` only passes through `fit` (`at ? { at } : {}`), so the host keeps it and it is
not a param (the judge checks it passes through unchanged). `LastPlan | undefined` is `Option<LastPlan>`
(None = undefined). The judge runs 51 lines in 5 ranges, each asserted by line number and sha256 against the file at
dc75b4738, plus one appended line exporting `fit` and `LAST_TAB_LIMIT`.

## Run

```
python3 bench/l3/plantidy/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/plantidy/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/plantidy/run.py --only perf --rounds 9   # codex M 64 KB / L 8 MB, count M 1,000x10 / L 100,000x1,000, tidy L 100,000
```

`cases` needs Node 26 and the Lair checkout (`git show dc75b4738:...`), or `--lair-copy DIR` holding the three `src/`
files at that commit (used on the PC lane). Outputs go to `work/` (ignored). Every run first checks the structure of
root.pruv against the hand: fns and types (with member names) in file order, and loops and pushes per fn. The `L` case
compares the three constants with the TS literals. The packet forms (hex text, status codes, parallel lists) exist only
in the case files and `harness.rs`.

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

## Results (2026-12-11, FOLLOW-33: `fit` / `codex_plan` back on rs/llvm, after GAPFIX-33)

- Structure: 16 fns and 5 types, 0 differences. `fit` / `codex_plan` are back at their TS places in both files.
- Cases (Mac): 3255 on rs/rust and on rs/llvm (all `F` / `X` cells run), **0 unexplained differences**.
- Mutants (rs/rust): all 27 killed (11 rejected by contracts, 16 detected by cases).
- Perf smoke (Mac, K=3 x 9 rounds; time ratio = Pruv / hand; allocations equal in every cell):

| cell | rs/rust time | rs/llvm time | rs/llvm peak heap | rs/llvm max RSS |
|---|---|---|---|---|
| codex M 64 KB | 0.909 | 1.027 | 1.093x | 1.038x |
| codex L 8 MB | 0.895 | 1.052 | 1.093x | 3.061x |
| count M 1,000x10 | 0.962 | 1.080 | 1.000x | 1.000x |
| count L 100,000x1,000 | 1.005 | 1.022 | 1.000x | 1.000x |
| tidy L 100,000 | 1.168 | 1.012 | 1.000x | 0.998x |

  rs/rust peak heap and max RSS are 1.000x everywhere. The rs/llvm codex L max RSS depends on the round count (macOS:
  1 round 44 MB, 9 rounds 111 MB, 100 and 300 rounds 303 MB; hand 36 MB at 1, 9 and 30). It is not a leak: live heap
  bytes at the start of each round stay at 8.39 MB and `leaks` finds only the harness's own leaked input. Turning the
  runtime's freed-block cache off changes nothing. The extra peak heap is 2 MiB: `LastPlanItem` is wider in the LLVM
  element layout (`PruvOption<PlanStatus>`), and the wrapper converts the result Vec afterwards.

## Results before FOLLOW-33 (2026-12-11, LMAP-ADD, Rust shape, Lair @ dc75b4738)

- Structure: 16 fns and 5 types in root.pruv and in hand, 0 differences.
- Cases (Mac, 3000 random, seed 1, 20 of them fixed boundary cases): 3255 on rs/rust, **0 unexplained differences**;
  on rs/llvm 0 differences with the 2007 `F` / `X` cells waiting (LMAPPLAN204-G1). KD counts equal to the previous
  shape on the same cases (KD-1 F 701 / X 500, KD-2 F 155 / X 208).
- Mutants (rs/rust): all 27 killed (11 rejected by contracts, 16 detected by cases).
- Perf smoke (PC Linux, K=3 alternating processes x 9 rounds, median; time ratio = Pruv / hand; before = the previous
  column shape, measured the same day). Allocations and peak heap are equal to the hand in every cell, before and after.

| cell | rs/rust before / after | rs/llvm before / after |
|---|---|---|
| codex M 64 KB | 0.895 / 0.897 | 0.918 / wait |
| codex L 8 MB | 0.915 / 0.923 | 0.945 / wait |
| count M 1,000x10 | 0.895 / 1.037 | 1.149 / 1.120 |
| count L 100,000x1,000 | 0.953 / 0.934 | 1.070 / 1.050 |
| tidy L 100,000 | 0.986 / 1.309 | 1.163 / 1.217 |

  Max RSS after: 1.000x everywhere except rs/rust count L and tidy L at 1.0003x (4 KiB). Cells over 1.0x have gap rows
  LMAPADD-P1..P7. tidy L got slower in absolute time on both lanes with record input (hand 154 us to 224 us).

## Contracts

- `last_plan_items` / `last_plan_text` / `last_tab_limit`: `result ==` the TS literal.
- `trim_start` / `trim_end`: result in `lo..hi` on a char boundary, everything skipped is white space, the byte at the
  new edge is not. `utf16_cut`: on a char boundary in `lo..hi`; an ASCII first byte with a positive limit moves it; for
  ASCII text the cut is exactly `min(hi - lo, limit)` bytes.
- `fit_text`: never longer than its input, at most 200 bytes for ASCII, non-empty when the first byte is printable
  ASCII.
- `strip_marker`: no change, or the new start is at least 2 bytes on and follows a white space byte; a first byte above
  `9` that is not `-` / `*` is never a marker.
- `fit` / `codex_plan`: `requires` on the input length and loop invariants only (no `ensures`).
- `plan_tidy`: indices strictly increasing, in range, never a blocked tab; with no last tab and nothing blocked, every
  index.
- `find_key`: a found index is in range. `count_by_project`: at most n keys, at least one when n > 0, every count in
  `1..n`.

## Gaps

- LMAPAW-G1: the `Option<LastPlan>` compile gap with the old column shape is closed by R-6p-21; the row stays open for
  perf (see Results).
- LG-14: `Vec<String>` elements cannot be read in contracts, so "a non-blank text gives a plan" cannot be pinned on
  `fit` / `codex_plan`; the pin sits on `fit_text` instead.
- R-6e-9: a `Vec<String>` element is a view only as a direct `str` argument of a user fn (not inside `subview` /
  `string_from`), hence the `copy_text` helper (the hand has it too).
- LMAPAT-G1 (host boundary): a JS string with a lone surrogate has no UTF-8 form and there is no lossy decode, so the
  host must convert such text before calling the port (KD-2 is the port's own cut, not this).
