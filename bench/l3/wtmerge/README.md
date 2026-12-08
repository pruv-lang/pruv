# Worktree merge benchmark (LMAP-UX)

The Pruv and hand Rust ports implement the pure parts of Lair `src/backend/worktrees.ts` at `8abc683d7`:
the `merge` entry gates (trimmed commit message check, head / unresolved / nothing-to-merge), the merge result decision
(recovery / conflict / failed / no change / merged), the merged-list cut (`slice(-100)`), the step `planned` cut (`<= 500`),
the `recoveryNeeded` text cut (`slice(0, 1900)`), the `oid.slice(0, 7)` cut, the `reconcile` stage table, `settleMerging` and `recheck`.
Lengths are UTF-16 units counted from UTF-8 bytes once (a lead byte of 240 or more adds 2, a continuation byte adds 0, else 1).
`trim_start` / `trim_end` / `js_space` are copied unchanged from `bench/l3/gitstatus` (ASCII white space only, KD-4).
Not ported: every git process call, `undoSource`, `squashLanded`, `statusSummary`, record persistence (`update` / `settle`), the i18n wire texts.
The host passes the facts it read (head moved, unresolved, dirty count, registered, folder present, leftover merge) as params.

Entry shapes: `Gate{Go(message: String), ...}` (ux1c), `Finish` with a `usize` payload plus `oid7` (ux2d / ux2e), `Vec<Merged>` in and out,
`reconcile_step(ref Rec) -> Next` (ux3); see `work/lmapplan106/repro/results.txt` in the Pruv work folder.

Known differences (tagged rows, compared against the spec lane, not Lair):

- KD-4: only ASCII white space is trimmed (Lair `trim` also trims Unicode spaces and U+FEFF).
- KD-8: an astral character that would straddle a UTF-16 cut (`slice(0, 7)`, `slice(0, 1900)`) is dropped in the port; Lair keeps a lone surrogate.

Judge rows are `spec<TAB>lair<TAB>packet`; the judge tags a row exactly when spec and Lair differ. The reconcile, settle and recheck tables are run
exhaustively (every fact combination) before the random rows. The Lair functions are run from exact line cuts (asserted by line) with fake host results.
Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 5 [--cells gate_M,merged_M]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` (a directory containing `src/backend/worktrees.ts`); set `PRUVC_RS` to the pruvc binary.
Build output goes under `work/`. Perf is smoke only.

- Cases: 3556 (seed 1) and 20556 (seed 7); rs/rust and rs/llvm: 0 unexplained differences
- Known differences (seed 7): KD-4 1063, KD-8 440
- Mutants killed: 63/63 (1 by the compiler, 62 by cases)
- Structure diff vs hand: 0 (9 public signatures)
- Smoke (PC Linux, K=9): max 1.40x (rs/llvm settle_tiny), rs/rust max 1.10x (finish_M); allocations equal in every cell
