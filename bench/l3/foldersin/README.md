# LMAP-LW / LMAP-AAL: folder and project request input checks

Ports the name and place checks and the input verdicts of the 20 readers in Lair `src/backend/inputs/folders.ts:12-162`
(Lair commit `dc75b4738`). `PROJECT_FOLDER_LIMIT = 8` comes from `src/shared/project.ts:9` and `PATH_MAX = 8192` from
`src/shared/input-limits.ts:3`. Path and id schemas follow `src/backend/inputs/common.ts:94,103,121`; the id pattern is
`src/backend/requests/common.ts:71`.

## Pieces

- `hand/foldersin.rs` hand Rust, `root.pruv` Pruv with the same fns and types (`run.py --only structure`).
- `digit`, `lower_hex`, `id_byte`, `id_ok`, `sha256_ok`, `width`, `utf16_fits` come from [viewinput](../viewinput),
  retyped to `u8` / `usize`; the JS whitespace scan `space_at` is from [sessrunin](../sessrunin).
- `harness.rs`, `judge.mjs`, `run.py`.

## Shapes

The host reads fields, decides types and `isAbsolute`, passes the NFC-normalized name (LG-19), picks the reader, and builds
output objects and error text. Value kinds arrive as `PlaceKind`, `OptFlag`, `OptValue` and `Slot`; array items are
`ImportItem` / `FolderItem` records. Readers that can reject in more than one way return `Result<(), Reject>`, the others
`bool`. Name entries return the half-open byte range of the trimmed name (no borrowed str is returned: LMAPKO-G1 /
LMAPJU-G1). Array holes follow Lair (counted in the length, skipped by item checks in import and project-folder arrays,
rejected in reorder). The harness converts these to the judge's text codes. Known differences in the judged range: 0.

One language-forced difference: hand returns `Result<NameRange, Reject>` from `folder_name`, `create_session_folder` and
`rename_session_folder`; Pruv returns `NameCheck { reject: Option<Reject>, range: NameRange }` because rs/llvm refuses
that entry result (GAPS LMAPPLAN169-G1).

## Run

```sh
python3 bench/l3/foldersin/run.py --only structure|cases|mutants|perf
```

`run.py` cuts the judged Lair lines by number, checks each block's SHA-256 (and valibot's), and the judge runs those real
readers and compares verdict, error kind and name byte range. Defaults: `--seed 1 --random 1000`. The Lair checkout is
`$LAIR_REPO` (default `~/Projects/lair`). Without one pass `--lair-copy <dir>` holding the five source files (as made by
`work/gapfix14c7/prep_lair_copy.py`) and `valibot/index.mjs`.

## Contracts and results

`digit`, `lower_hex`, `id_byte` keep the source's contract gap (LMAPKF-C1). The name contract pins empty input, one ASCII
character and the accepted range; the full JS whitespace set, non-ASCII UTF-16 length, compound field combinations and
array item walks are only partly covered by contracts and are checked by the judge. No per-element `forall` is required on
array entries.

Structure: 41 fns and 8 types, 0 differences besides the one above. Hand, rs/rust and rs/llvm each 2899 cases (1261
fixed: control characters in every text field, length and count boundaries, empty and holed arrays, flag x place
combinations), 0 unexplained differences. 13/13 mutants of `root.pruv` dead (6 by cases, 7 rejected by verification).

Perf is smoke only (owed to REMEAS-n), PC Linux, main `0017854e` + this change, rs/rust / rs/llvm: folder_name L 0.81x /
1.14x; status_path_ok L 1.01x / 0.98x; reorder_session_folders L 0.97x / 0.95x; remove_project tiny 0.98x / 0.94x;
map_imported_folders L (100 items) 0.88x / 0.97x. No cell allocates on either side; max RSS 1920 kB for hand and Pruv.
Cells over 1.0x: GAPS LMAPAAL-P1, LMAPAAL-P2.
