# LMAP-ABC · Project file input readers

Lair commit `dc75b4738`. Pruv base `65b43126` (first ported by LMAP-LP).
The checked surface is acceptance and which of the four optional fields stay.

| Lair source | Port |
| --- | --- |
| `src/backend/requests/common.ts:71` | `identifier` as `id_ok`. |
| `src/backend/inputs/common.ts:89–91,94,115,123` | `fits` and `noNulTextSchema` as `utf16_fits` / `text_ok(s, max, allow_empty)`, `idSchema`, `sha256Schema` as `sha256_ok`. |
| `src/backend/replace-limits.ts:3–6` | 2000 targets, 20000 matches, 10000 units of match text. |
| `src/backend/inputs/project-files.ts:9–147` | `kind_of -> Option<FileKind>`; `list_dir` (also locate), `read_text`, `write_text`, `create`, `rename`, `exists_read(folder, Option<ExistsInput>)`, `scripts -> bool`; `search -> Option<SearchKeep>`; `quick_open`, `trash -> Option<bool>` (is the budget / restore id kept); `replace_head -> Option<GlobKeep>`, `replace_targets(count, Vec<ReplaceTarget>)`; `glob_keep`, `budget_ok`, `match_ok`, `action_ok`. |

`digit`, `lower_hex`, `id_byte`, `id_ok`, `sha256_ok`, `width` and `utf16_fits` started as
copies of [`bench/l3/viewinput`](../viewinput/).

The host reads unknown values: a text slot is `Option<String>`, `include`, `exclude` and
`restoreOp` are `GlobField { Absent, Wrong, Text }`, the budget is `Option<i64>` (`None`:
not an integer), `dir` is `Option<bool>` and `mode` is `Option<ReplaceMode>`. It builds
return objects and the common rejection. Bit masks exist only in the harness protocol.

Lists:

- `exists_read(folder, input: Option<ExistsInput { count, paths }>)`: `count` is the array
  length with its holes; `input` is `None` when the value is not an array or a present item
  is not a string.
- `replace_targets(count, targets)`: `count` is the array length with its holes. The host
  stops building at the first item that is not a target, so a shorter list rejects. A
  value that is not an array is `count` 1 with an empty list. A hole in `matches` counts
  toward the total and is built as a valid empty match (JS `map` skips holes).
- A `line`, `start` or `end` that is not a safe integer reaches `ReplaceMatch` as -1,
  which every range rejects; a non-string match `text` arrives as U+0000, which rejects.

## Contract gaps

Contracts pin each verdict for ASCII text cutoffs, NUL rejection, missing and wrong
slots, the target count cap, the total cap on the first target and per-match
coordinates (`match_ok`). Exact non-ASCII UTF-16 length (LMAPLP-C1), the full
trim-character walk, kept globs for arbitrary text, and validation of every listed path,
target and running match total are checked against Node only (LMAPGS-E1, LMAPKF-C1).

## KD rows

The judge asserts these independently of the pinned readers.

| Fixture | Behavior | Classification |
| --- | --- | --- |
| Exists holes | A length-20 sparse array with one valid present item is accepted. A present `undefined` fails. | Intent, documented use of `every` |
| Match holes | A sparse matches array consumes budget and its holes pass through `map`. | JS array semantics |
| Target holes | A sparse targets array yields an invalid item during iteration and is rejected. | JS array semantics |
| Array objects | An array with named properties can satisfy the target or match object schema. | Intent, Valibot object semantics |
| Write NUL | Write-text accepts NUL in its payload. | Intent, write-text length-only schema |
| Bad budget | A value below 1000 drops the budget field and the search is accepted. | Intent, optional budget |

## Run

```sh
python3 bench/l3/projfilesin/run.py --only structure
python3 bench/l3/projfilesin/run.py --only cases --hand-only
python3 bench/l3/projfilesin/run.py --only cases
python3 bench/l3/projfilesin/run.py --only mutants
python3 bench/l3/projfilesin/run.py --only perf --rounds 9
```

Lair source is read with `git -C $LAIR_REPO show` (default `~/Projects/lair`). The
judged lines are cut by number and sha256 (`RANGES` in `run.py`, 150 lines in 7
ranges); `judge.mjs` strips the types with Node and runs them with a small Valibot
predicate adapter. `PROJFILESIN_VALIBOT=<valibot/dist/index.mjs>` also checks every
case with real Valibot. Without the repository, build a copy with
`work/gapfix14c7/prep_lair_copy.py` and pass `--lair-copy DIR`.

## Results (2026-12-11, LMAP-GF29C: main `6f27c1be` + `Option<ExistsInput>`)

Mac: cases 1,942, 0 unexplained for hand and Pruv on rs/rust and rs/llvm; structure 0
differences (34 fns, 8 types); mutants 11/11 killed (10 by the verifier, 1 by cases).

Smoke only, PC Linux, 9 alternating rounds, Pruv/hand time:

| Cell | rs/rust | rs/llvm |
|---|---:|---:|
| text_ok L (1 MiB) | 1.00x | 0.99x |
| replace targets M (128 x 16) | 1.04x | 1.24x |
| scripts tiny | 1.00x | 1.00x |
| search tiny | 1.23x | 1.88x |

Memory as in LMAP-ABC. rs/rust `search tiny` was 0.97x there; `search` did not change and
the difference was not profiled. Rows: LMAPLP-P1, LMAPABC-P2, P4, LMAPGF29C-P2.

## Earlier results (2026-12-11, LMAP-ABC)

Cases on the Mac, main `65b43126` + this change: 1,942 (1,667 generated + 275 fixed),
0 unexplained for hand and Pruv on rs/rust and rs/llvm. The Valibot 1.5.0 cross-check
(hand lane) also had 0. Structure: 0 differences (34 fns, 7 types). Mutants 11/11
killed: 10 by the verifier, 1 (skip last exists item) by cases.

Smoke only, PC Linux, 9 alternating rounds, Pruv/hand time:

| Cell | rs/rust | rs/llvm |
|---|---:|---:|
| text_ok L (1 MiB) | 0.99x | 0.95x |
| replace targets M (128 x 16) | 0.98x | 1.36x |
| scripts tiny | 1.01x | 1.07x |
| search tiny | 0.97x | 1.93x |

Memory: rs/rust allocates nothing, as hand. rs/llvm `targets M` allocates 134 times per
call (101 KB peak) where hand allocates nothing: the binding rebuilds each target's
`matches` view (GAPFIX27-R2). `search tiny` is the fixed cost of the rs/llvm boundary
(enum views, representation and UTF-8 checks) on a 6 ns body. Max RSS equals hand.
Rows: LMAPABC-P1..P4 and LMAPLP-P1.
