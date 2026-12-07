# viewerrows (LMAP-KW)

This bundle ports the viewer tab and editor row decisions in Lair commit **8bd72631**,
`src/renderer/panels/viewer.ts` lines 462–518 and 533–547. Hosts supply facts and
retain the text, keys, targets, closures, editor handles, and mode lists. For
`viewer_tab_info` and `shown_viewer_info`, the facts describe the requested tab,
including whether the editor belongs to that tab.

## Pieces and structure

The hand Rust implementation came first. The Pruv port has the same 14
functions in the same order. `run.py` checks the names and order.

| Functions in source order | Result | Body structure |
| --- | --- | --- |
| `save_code`, `file_code`, `target_code` | Optional save status, file source, and target source | Branches |
| `viewer_info_of`, `viewer_tab_info`, `shown_viewer_info` | Optional tab facts for the indexed or front tab | Early returns and record assembly in the private helper, with two entry wrappers |
| `info_line` | Optional line number | Front editor line, then project line |
| `kind_of_tab`, `label_choice` | Kind and label codes | Priority branches |
| `viewer_tab_rows` | Ordered vector of five-field tab rows | One reserve at input length, one while loop, one push per tab |
| `abs_code`, `modes_source`, `editor_mode`, `editor_row_of` | Editor row and its source codes | Branches and record assembly |

Every public Pruv function has exact postconditions. The two optional info
contracts pin absence and every field when present. The rows contract pins
length and all five fields at each index. The batch and info entry bounds are
10,000 tabs.

## Codes

| Field | Codes |
| --- | --- |
| Kind | file 0, tool 1, source 2, preview 3 |
| Label | tool label 0, project-relative path 1, tab path 2, name 3 |
| Save | absent 0, available 1, busy 2 |
| File | absent 0, project files 1, outside path 2 |
| Target | absent 0, tab target 1, joined workspace path 2 |
| Editor absolute path | absent 0, tab path 1, joined project path 2 |
| Mode | preview 0, code 1, canvas 2 |
| Mode list source | empty 0, current document 1, tab document view 2, guessed document 3 |

## Running

Use Node with native TypeScript stripping, Python 3, Rust, the Rust Pruv compiler,
and clang for the LLVM lane. Set `PRUVC_RS` if the compiler is outside the default
checkout paths and `PRUV_CLANG` to select a matching clang when available.

```sh
python3 bench/l3/viewerrows/run.py --lair-copy /path/to/lair-at-8bd72631
python3 bench/l3/viewerrows/run.py --only cases --lair-copy /path/to/lair-at-8bd72631
python3 bench/l3/viewerrows/run.py --only mutants --lair-copy /path/to/lair-at-8bd72631
python3 bench/l3/viewerrows/run.py --only perf --cells M,L,editor_row --rounds 5
```

Without `--lair-copy`, the judge reads the commit from `~/Projects/lair` with
`git show`. The runner checks all 72 copied lines at their original positions
before writing the judge's temporary `lair.ts`. Node runs the copied functions
with host fakes. Distinct marker values identify text and mode list sources.
The line test calls a single closure before and after changing the front tab.
The source copy, generated bindings, executables, and new `CARGO_TARGET_DIR`
live in a temporary directory under this benchmark and are removed on exit.

Cases sweep tab and view flags in front and background contexts, every row and
editor flag combination, line presence, index boundaries, and mode selection.
The largest judged batch has 10,000 rows. `--seed` and `--random` control the
additional random info and row cases. Mutants run on rs/rust after the baseline.
A mutation counts as killed on a verifier rejection or a difference from Node.

## Intent, bugs, and incidental behavior

- Intent: tool and source tabs get the minimal info record. Editor save
  requires a front tab and its writable, dirty editor. Project tabs get
  attachment state and a fallback workspace target.
- Intent: a front editor row uses its current document when present. A
  background row uses its saved document view or, for a project text file,
  a guess. A remembered tab mode overrides only Markdown and HTML guesses.
- Incidental behavior retained from Lair: an empty tab path counts as present
  for labels and editor absolute paths (nullish checks), and counts as empty
  for the outside file menu (truthiness check). The project line closure
  consults the front editor line even when it is zero, and reevaluates the
  front tab on every call.
- Bugs: the judged decision outputs showed no mismatches.

## Known differences

The compiler rejects `[RowFacts]` at type checking with `type_argument`
because record values cannot be array elements. Pruv's borrowed
`Vec<RowFacts>` supports record elements, so it preserves the record inputs
and outputs on both backends. Its Rust binding takes a borrowed Rust vector,
while its LLVM binding takes a borrowed `PruvOwned<RowFacts>` buffer.
The harness prepares either representation before measurement. Hand Rust
takes a slice and indexes with `usize`; Pruv indexes with `i64`.

## Results (smoke, PC Linux, 2026-12-06)

- Cases: 199,414 per implementation on each backend, zero differences from
  Node. The structure check reported 14 functions in identical order.
- Mutants: all eight rejected by the rs/rust verifier.
- Perf smoke: five alternating rounds. Values are median ns per call
  (hand / Pruv, ratio). Allocations per call are equal on both sides.

| Cell | Calls per round | rs/rust ns | rs/llvm ns | Allocations per call |
| --- | ---: | ---: | ---: | ---: |
| rows_M (20 tabs) | 10,000 | 36.71 / 37.82 (1.03x) | 36.99 / 70.00 (1.89x) | 1 |
| rows_L (10,000 tabs) | 100 | 15,652 / 13,056 (0.83x) | 16,605 / 30,558 (1.84x) | 1 |
| editor_row | 100,000 | 3.17 / 3.14 (0.99x) | 3.15 / 15.19 (4.82x) | 0 |

These are smoke numbers only. The rs/llvm cells are open gaps. Causes below
come from reading the unoptimised IR and the Rust binding; they were not
isolated by experiment.

- rows: the ABI entry checks the owned buffer and calls `pruv_check_bool` six
  times per input element before the body, and each row goes through
  `pruv_vpush__TabRow` with a move-out / store-back of the vector.
- editor_row: the Rust binding packs the 20-field record into `[i64; 20]`,
  calls an entry in another object, which rebuilds the record, and returns
  the 11-field result through `[i64; 11]`. Hand Rust inlines.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 5.5-5.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | rows_M | 0.983 (0.965-1.006) | noise band (under median) |
| rs/rust | rows_L | 1.000 (0.838-1.028) | noise band (under median) |
| rs/rust | editor_row | 1.027 (0.966-1.052) | noise band (over median) |
| rs/llvm | rows_M | 2.014 (1.982-2.072) | over hand in every run |
| rs/llvm | rows_L | 2.366 (1.888-2.459) | over hand in every run |
| rs/llvm | editor_row | 4.964 (4.823-5.111) | over hand in every run |

## Re-measure on the R-6p-21 ABI (GAPFIX-3B2, 2026-12-07, PC Linux, K=3 alternating processes x 5 rounds)

Not re-ported: the `[RowFacts]` / `&[RowFacts]` slice param is still not an entry spelling (GAPFIX-8, LMAPKW-G1 stays open).
`run.py --only perf --k 3` now runs one process per lane and reports time, allocs, peak heap and RSS (RSS 1.000 everywhere,
allocs and peak heap equal). Ratio = Pruv / hand:

| cell | rs/rust | rs/llvm |
|---|---|---|
| rows M | 1.097 | 1.853 |
| rows L | 1.223 | 2.354 |
| editor_row | 0.981 | 1.559 |
