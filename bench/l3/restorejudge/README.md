# Restore judge benchmark (LMAP-UO)

The Pruv and hand Rust ports implement the pure decision part of Lair
`src/backend/file-restore.ts` at `b5bfc4fc3`: `firstLine`, `ownerSlot`/`peerIds`/`sharedPeer`/`sharedWithMe`,
`compareDiffBase`, the chain check, the `others` and `base` picks, and the per-path decision core of
`judge` (`judge_items`). The note/wire/exclusion/safe-path callees are copied unchanged from `bench/l3/gitrestore`.

Host facts replace the file system and the stores: `lstat`, `vault.diffSnapshots/readFile`, `matchesSnapshot`,
`store.checkpointsSince/checkpointsOfOtherKeysSince/readRestoreOp`, the session titles, `asyncReplyDisplay`, and
the folder overlap test (`within`). The judge runs exact Lair cuts (10 consecutive cuts) with fake host tables and
hands the same facts to the harness. Overlap is passed as two host facts (`overlap_all`, `overlap_abs`), so
`wsfolder/form.pruv` is not reused here.

Host contract: session titles arrive already trimmed (Lair `title.trim()`), session ids are unique, and `lstat` answers do not change between the two checks of an unknown trash path.

Known differences (tagged rows, compared against the spec lane, not Lair):

- KD-1: `firstLine` cuts at 80 UTF-16 units. Lair keeps a lone surrogate when the cut falls inside a pair; the port drops the pair.
- KD-2: plan items sort by UTF-16 order in Lair and by UTF-8 byte order in the port. They differ only for U+E000..U+FFFF next to astral characters.

Packets are `spec<TAB>lair<TAB>packet` lines. Packet fields are `x<hex>` text, `-` for None, counted lists.
Run from this directory with Node 22.13 or later:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9 [--cells judge_M,first_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` with the pinned file at its relative path.
Set `PRUVC_RS` to the pruvc binary. Build output goes under `work/`. Use the Linux lane for per-lane max RSS.
Perf cells keep the host-fact conversions inside the timed region for both lanes. The scan is quadratic in the
record and candidate counts, so the cells are small.

- Total cases: 3000 (seed 1: judge 1595, chain 363, peer 359, first 371, diff 312), plus 20000 (seed 7)
- Unexplained differences on rs/rust: 0
- Unexplained differences on rs/llvm: 0
- Known differences: KD1 57, KD2 212 (seed 1, 3000 random)
- Mutants killed: 37/37 (2 by the compiler, 35 by cases)
- Structure diff vs hand: 0 (14 public signatures)
