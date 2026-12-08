# Git pull and stage gates benchmark (LMAP-UZ)

The Pruv and hand Rust ports implement the pure decisions of Lair `src/backend/git-changes.ts` at `eaaf5fab3`:
`pull` (blockers, `rev-list --count` parse, `merge-base --is-ancestor` verdict, ff-only merge stderr classes, pulled head),
the `pushTarget` gates, the `writeIndex` gates and `hash-object` check, the `stageAll` stale pick, `stageFile` / `unstageFile` path lists
and the `revertFile` gate. The host runs every git command and passes its exit code and output text; the port is one decision function
per step, and the harness calls them in Lair order.
`has_ci` (ASCII `/i` substring) and the JS trim byte table (`space_at` / `space_before` / `trimmed`) are copied unchanged from `bench/l3/gitfail`.
Not ported: git process calls, `stripUserInfo` (host; ported in UH), `readWork` / `fileVersion`, `lstat`, the i18n wire texts.

Entry shapes: `Option<PullFail>` gates, `Option<u64>` count (`Result<u64, E>` is still rejected, LMAPPLAN107-G2), `Vec<Entry>` in,
`Vec<String>` path lists out, `Option<usize>` stale index, borrowed `&str` pulled head. `Option<String>` params stand in for
`Option<&str>` (K07, GAPFIX-14a stage 4).

Known differences (tagged rows, compared against the spec lane, not Lair):

- KD-N: `Number(text.trim())` accepts every JS number form; the port accepts ASCII digits with a value below 10^15
  (empty is 0, as `Number('')`). `+5`, `1e3`, `0x1f`, `3.0` and larger values are a problem in the port, a count in Lair.

Judge rows are `spec<TAB>lair<TAB>packet`; the judge tags a row exactly when spec and Lair differ. Fixed boundary rows come before the random rows.
The Lair methods are run from exact line cuts (asserted by line) with fake host results.
Run from this directory with Node 22.13+:

```sh
node judge.mjs
python3 run.py --only structure
python3 run.py --only cases --seed 1 --random 3000
python3 run.py --only mutants
python3 run.py --only perf --rounds 9 [--cells pull_M,merge_L]
```

Set `LAIR_REPO` for the pinned Git source or pass `--lair-copy DIR` (a directory containing `src/backend/git-changes.ts`); set `PRUVC_RS` to the pruvc binary.
Build output goes under `work/`. Perf is smoke only.

- Cases: 3140 (seed 1) and 20140 (seed 7); rs/rust and rs/llvm: 0 unexplained differences
- Known differences: KD-N 44 (seed 1), 278 (seed 7)
- Mutants killed: 64/64 (21 by the compiler, 43 by cases)
- Structure diff vs hand: 0 (13 public signatures)
- Smoke: PC Linux, K=9: max 1.35x (rs/llvm ancestor_tiny; push_tiny 1.20x, pull_L 1.11x, stage_M 1.10x); rs/rust max 1.07x (pull_L). rs/llvm keeps one 3-byte allocation per process in the pull / push cells; other allocations equal
