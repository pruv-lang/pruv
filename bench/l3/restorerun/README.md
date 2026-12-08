# File restore decisions benchmark (LMAP-VA)

The Pruv and hand Rust ports implement the pure decisions of Lair `src/backend/file-restore.ts` at `eaaf5fab3`:
`run` (request-id reuse, the re-judged plan gate, the work filter over restore / trash / protect items), `write` (action pick,
pending rows, the outside-path skip), `settle` and `late` (trash result mapping by host-computed rel, the late path union),
`view` counts, `finish` (resolve marks: undone / redone), `mark` (after-turn pick, 500-unit title cut, last 20 rows) and `recover`.
The host does every store read and save, the snapshots, the claim, file IO and relative path math; the port is one decision
function per step, and the harness calls them in Lair order.
`unit_of` / `cut_units` are copied unchanged from `bench/l3/wtmerge` (LMAP-UX).
Not ported: `placeSnapshotFile`, `lstat`, `randomUUID`, hashing, timers, the i18n wire texts (host).

Entry shapes: `Vec<Item>` / `Vec<FileResult>` / `Vec<Got>` / `Vec<Mark>` in, `Vec<String>` path lists, enum verdicts
(`PlanGate`, `Action`, `Stage`, `Resolve`), `Option<usize>` picks, borrowed `&str` title cut. `Option<String>` params stand in for
`Option<&str>` (K07).

Known differences (tagged rows, compared against the spec lane, not Lair):

- KD-8: the 500 UTF-16 unit title cut drops an astral char that would straddle the cut; Lair keeps a lone high surrogate.

Judge rows are `spec<TAB>lair<TAB>packet`; the judge tags a row exactly when spec and Lair differ. Fixed boundary rows come before the random rows.
The Lair methods are run from exact line cuts (asserted by line) with fake host results.
Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9 [--cells settle_M,late_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` (a directory containing `src/backend/file-restore.ts`); set `PRUVC_RS` to the pruvc binary.
Build output goes under `work/`. Perf is smoke only.

- Cases: 3405 (seed 1) and 20405 (seed 7); rs/rust and rs/llvm: 0 unexplained differences
- Known differences: KD-8 15 (seed 1), 122 (seed 7)
- Mutants killed: 64/64 (13 by the compiler, 51 by cases)
- Structure diff vs hand: 0 (17 public signatures)
- Smoke: PC Linux, K=9: max 1.92x (rs/llvm settle_M; late_M 1.83x, run_work_M 1.81x, settle_L 1.60x), rs/rust max 1.33x (settle_L).
  A/B on PC Linux: without the string map / set the same cells are 0.93-1.10x (rs/llvm) and 0.79-1.00x (rs/rust); a hand
  variant without `collect()` pre-sizing matches rs/rust (1.22x / 1.23x). rs/llvm peak heap up to 1.66x (larger records, 8.0x on 20 marks)
