# Git status benchmark (LMAP-US)

The Pruv and hand Rust ports implement the pure parts of Lair `src/backend/git-changes.ts` at `f332d96f1`:
`statusEntries` (porcelain v2 `-z` records with `rel` / `kindOf` / `markOf`, the old-path record of `2`), the `listMarks` and `list` cuts and picks,
the `commit` outside check, the `push` and `fetch` remote picks, the `readBadge` line parse, the `readRemote` remote-branch names
(`longest` prefix pick, byte-order sort, 2000 cut), `renamePairs`, `indexEntries`, `headEntry`, `attributes` and the `read` kind decisions.
`glance_branch` is the branch-line scan of the head record. Record scans use `find_byte` (memchr) in Pruv and `split('\0')` in hand Rust.
Not ported: the `stageFiles` picks, the `checkIgnored` lstat walk, the `localeCompare` list sort (host comparator), `badgeUnpushed` and every git process call.

Known differences (tagged rows, compared against the spec lane, not Lair):

- KD2: remote-branch names sort by UTF-8 byte order in the port, UTF-16 order in Lair (differ only near astral characters).
- KD3: counts saturate at 1e15.
- KD4: only ASCII whitespace is trimmed (Lair `trim` also trims Unicode spaces).
- KD5: an off-contract `rel` (empty or unsafe path) gives "".
- KD6: malformed status records are skipped (Lair throws).
- KD7 (audit, off-contract, not generated): a non-ASCII XY in a `1` record adds an unstaged entry (byte vs UTF-16 unit).

Judge rows are `spec<TAB>lair<TAB>packet`; the judge tags a row exactly when spec and Lair differ. Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 5 [--cells status_M,head_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR`; set `PRUVC_RS` to the pruvc binary. Build output goes under `work/`.
Perf is smoke only.

- Cases: 3000 (seed 1) and 20000 (seed 7); rs/rust and rs/llvm: 0 unexplained differences
- Known differences (seed 1, 3000 cases): KD4 132, KD6 92, KD3 74, KD5 64, KD5+KD6 26, KD3+KD5 12, KD2 11, KD3+KD6 9, KD3+KD5+KD6 1
- Mutants killed: 80/80 (7 by the compiler, 73 by cases)
- Structure diff vs hand: 0 (17 public signatures)
- Smoke (PC Linux, K=5): max 1.10x (status_L rs/llvm), rs/rust max 1.07x; details in the Pruv work folder NOTES
