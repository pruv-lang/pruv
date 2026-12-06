# Chat-folder project candidates

LMAP-PJ ports the pure decisions from Lair commit `509849fc` in `src/backend/chat-folder-projects.ts`. The Node judge checks the exact source lines before running the function with an injected host predicate (LMAP-O).

| Entry | Lair lines | Result |
|---|---:|---|
| `candidate_order(created, ids)` | 12 | Original project indexes ordered by creation time, ID, and input index. |
| `folder_pick(paths, project_path)` | 11, 13 | First exact path match, or `-1`. |
| `candidate_flags(order, folder_idx, any_within)` | 14–18 | Project indexes with a folder index of at least zero and a history flag of 1, in supplied order. |

The host assembles parallel fields from the project and folder iterables, computes `history.some(root => within(root, project.path))` in `workspace.ts`, and reconstructs candidate rows from the retained indexes and folder picks. The judge drives the pinned source with per-root fixture facts, including a match after an earlier miss. Folder paths use exact equality, including case, separators, and Unicode normalization form. Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1). The `i64` values in the API encode indexes and flags.

| Decision | Specification and judge |
|---|---|
| KD1 | The port uses UTF-8 byte order for timestamps and IDs. The judge compares ICU and byte order on generated canonical ASCII ISO timestamps and lowercase hex IDs. Case and accent witnesses exercise the distinct byte-order specification. |
| KD2 | Equal timestamps and equal IDs retain input order. Unique registered IDs normally prevent this tie. The judge includes synthetic duplicate keys and distinguishes rows by input index. |

The ordering entry uses index selection with input index as the final key (LMAPKG-G1) and returns indexes (LMAPGI-G1). Contracts pin order length and index bounds, the folder match boundary, and eligibility plus preservation of an eligible first item. The oracle checks permutation, sorted order, and filter completeness (LMAPKF-C1 / LMAPKK-C1). The judged range caps order at 64 and folder scans at 4,096. The filter skips out-of-range project indexes and expects aligned folder and history columns.

## Run

```sh
python3 bench/l3/chatfolder/run.py
python3 bench/l3/chatfolder/run.py --only cases --hand-only
python3 bench/l3/chatfolder/run.py --only mutants --hand-only
python3 bench/l3/chatfolder/run.py --only cases --lair-copy /path/to/lair-copy
python3 bench/l3/chatfolder/run.py --only perf --rounds 3
```

Set `PRUVC_RS`, `RUSTC`, or `PRUV_CLANG` to select tools. The default checks structure, judges rs/rust and rs/llvm against Node, runs hand and Pruv mutants, and runs smoke timing. The oracle copy defaults to `.lmap/lair-509849fc`. Perf requires no Lair source.

Smoke alternates lanes over 100,000 small project tables with 12 projects per call, a 4,096-path scan, and a tiny three-project filter. Timing is smoke only and owed to REMEAS-n. Ordering and folder scans exercise entry string-length scans (LMAPIZ-P1 / LMAPLG-P1). The rs/llvm order cell also exercises the `str_cmp` byte loop (LMAPKL-P1). The LLVM string cells are informational.
