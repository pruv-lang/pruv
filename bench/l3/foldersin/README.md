# LMAP-LW: folder and project request input checks

Ports the name and place checks and the input verdicts of the 20 readers in Lair `src/backend/inputs/folders.ts:12-162`
(Lair commit `8bd72631`). `PROJECT_FOLDER_LIMIT = 8` comes from `src/shared/project.ts:8` and `PATH_MAX = 8192` from
`src/shared/input-limits.ts:3`. Path and id schemas follow `src/backend/inputs/common.ts:94,103,121`.

## Pieces

- `hand/foldersin.rs` hand Rust, `root.pruv` Pruv with the same function structure (`run.py --only structure`).
- `digit`, `lower_hex`, `id_byte`, `id_ok`, `sha256_ok`, `width`, `utf16_fits` are copied unchanged from
  [viewinput](../viewinput); the JS whitespace scan `space_at` is copied from [sessrunin](../sessrunin).
  New name and NUL walks use `u8` bytes and `usize` offsets.
- `harness.rs`, `judge.mjs`, `lair-lines.ts` (exact Lair lines, asserted line by line), `run.py`.

## Host and verdict codes

The host reads fields, decides types and `isAbsolute`, passes the NFC-normalized name (LG-19), picks the reader, and builds
output objects and error text. Verdict `0` is a plain reject, `1` accept; name type/control error is `-1`, length error
`-2`, place error `-3`. An accepted name carries the half-open byte range `[start, end)` of the trimmed name (no borrowed
str is returned: LMAPKO-G1 / LMAPJU-G1). `place_code` returns 1 for `'new'` and 2 for an object. Optional values are
absent / null / value; optional booleans are absent / false / true. Array holes follow Lair (counted in the length,
skipped by item checks in import and project-folder arrays, rejected in reorder). Known differences in the judged range: 0.

## Run

```sh
python3 bench/l3/foldersin/run.py --only structure|cases|mutants|perf
```

The judge asserts the pinned Lair lines and the SHA-256 of the Lair files and valibot, then runs the real Lair readers
and compares verdict code, error kind and name byte range. Defaults: `--seed 1 --random 1000`. On a machine without a
Lair checkout pass `--lair-copy <dir>` (made by `lair_checkout_copy(dir)` in `run.py`).

## Contracts and results

`digit`, `lower_hex`, `id_byte` keep the source's contract gap (LMAPKF-C1). The name contract pins empty input, one ASCII
character and the accepted range; the full JS whitespace set, non-ASCII UTF-16 length, compound field combinations and
array item walks are only partly covered by contracts and are checked by the judge. No per-element `forall` is required on
array entries.

PC Linux: structure 40 functions, 0 differences; hand, rs/rust and rs/llvm each 1638 cases, 0 unexplained differences; 4/4
mutants killed. Perf is smoke only (owed to REMEAS-n): folder_name_code L 0.86x rs/rust, 1.14x rs/llvm; status_path_ok L
0.99x / 0.96x; reorder_session_folders L 0.97x / 0.97x; remove_project tiny 1.06x / 1.12x (tiny calls: LMAPJE-P1 /
LMAPKR-P1; Vec<String> entry: LMAPIZ-P1 / LMAPGC-P1 / LMAPEK-P1).
