# Apply judge benchmark (LMAP-UR)

The Pruv and hand Rust ports implement the pure decision part of `judgeApply` in Lair
`src/backend/file-restore.ts` at `f332d96f1`: the chain continuity check, the `others` and `base` picks,
the target path union (sorted), the path limit, and the per-path decision core (`apply_items`: skips, branch-excluded
protect, restore/trash action, reason bits from the chain changers, shared peer pick, judge-changed, primary reason and note).
`chain_unknown`, `shared_peer`, `shared_with_me` are copied unchanged from `bench/l3/restorejudge`, and the
exclusion / safe-path / note callees from `bench/l3/gitrestore` (never re-ported; do not edit those folders).

Host facts replace the file system and the stores: `lstat`, `vault.diffSnapshots/readFile`, `matchesSnapshot`,
`store.checkpointsSince/checkpointsOfOtherKeysSince/readRestoreOp`, session titles and the folder overlap test.
The judge runs exact Lair cuts (11 consecutive cuts) with fake host tables and hands the same facts to the harness.
`throw WireError` for too many paths is `over_limit -> Option<usize>`; the items sort is skipped in the port because the facts arrive sorted
(the path union sort is in `apply_paths`, `vec_sort_by`).

Host contract: session titles arrive already trimmed, session ids are unique, `lstat` answers do not change during one judge.

Known difference (tagged rows, compared against the spec lane, not Lair):

- KD-2: paths and plan items sort by UTF-16 order in Lair and by UTF-8 byte order in the port. They differ only for U+E000..U+FFFF next to astral characters.

Packets are `spec<TAB>lair<TAB>packet` lines (`x<hex>` text, `-` for None, counted lists). Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 5 [--cells items_M,paths_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR`; set `PRUVC_RS` to the pruvc binary. Build output goes under `work/`.
Perf is smoke only; host-fact conversions stay inside the timed region for both lanes.

- Cases: 3000 (seed 1) and 20000 (seed 7); rs/rust and rs/llvm: 0 unexplained differences
- Known differences: KD2 154 of 3000 (seed 1), 1098 of 20000 (seed 7)
- Mutants killed: 50/50 (1 by the compiler, 49 by cases)
- Structure diff vs hand: 0 (15 public signatures)
- Smoke (PC Linux, K=5): see NOTES in the Pruv work folder; paths_M 1.29x rust / 1.24x llvm (extra copy for the dedup)
