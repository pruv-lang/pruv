# Update resume decision: `decideResume` (Lair @ dc75b4738)

The whole of Lair `src/desktop/update/resume.ts` (42 lines): the pure choice of what the next app start does after the
update helper died. It reads no files; the host (`resumeAtStartup`, src/desktop/update-health.ts:610, every app start
with an update job) reads job.json / move-log.json and calls it.

Hand Rust came first (`hand/updresume.rs`). Pruv follows with the same types and fns in the same order (`root.pruv`).
The judge is Node running the Lair lines themselves.

## Pieces

| Lair | what | Port (hand and root.pruv) |
|---|---|---|
| resume.ts 9 | `ResumeDecision` | `enum Decision { Nothing, Hold, Watch, Finish, Handoff }` (`Nothing` is 'none') |
| types.ts 68 | `JobStage` (10 names, not judged) | `enum Stage` in the same order; the param is `Option<Stage>` |
| workdir.ts 149 | `ACTIVE_STAGES` | `is_active(Stage) -> bool` |
| resume.ts 11-23 | `ResumeFacts` | only the fields read: `Facts { result_for_job, steps: MoveSteps, fail_mark, swap_mark_matches }`, `MoveSteps { back_begin, new_moving, new_moved }` |
| resume.ts 25-42 | `decideResume` | `decide(Option<Stage>, from_build: str, to_build: str, app_build: str, Facts) -> Decision` |

`decide` does the two build compares once (`string_eq`) and calls `decide_core(Option<Stage>, is_from, is_to, Facts)`,
whose `ensures` pin every branch. The split is there because `string_eq` is not usable in contracts (LMAPBZ-C1); hand
Rust has the same split. `from_build == to_build` (a reinstall of the same build) is reachable and keeps the TS branch
order (judged). Helpers over an enum take it by value (LMAPPLAN176-G1), the hand too.

Host mapping: the job.json stage string goes to `Some(Stage)`; a string that is not a JobStage goes to `None`, which
gives the TS answer `none` (judged as stage `x`). `moveSteps.has(..)` of the three names read fills `MoveSteps`. Builds
are passed as UTF-8 `str`; JS `===` on valid text equals the byte compare. No known differences, no spec judge.

## Run

```sh
python3 bench/l3/updresume/run.py --only structure  # types, fns and per-fn loop / if / match / == counts vs hand
python3 bench/l3/updresume/run.py --only cases      # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/updresume/run.py --only mutants    # 15 root.pruv mutants; add --no-verify to test the cases alone
python3 bench/l3/updresume/run.py --only perf       # decide M (10,000 calls), L (1,000,000), tiny; skipped on macOS
```

Set `PRUVC_RS` to a release pruvc if the checkout has none. `cases` needs Node 26 and the Lair repository (`LAIR_REPO`,
default `~/Projects/lair`), or `--lair-copy DIR` holding `src/desktop/update/workdir.ts` and
`src/desktop/update/resume.ts` at the pin (`work/gapfix14c7/prep_lair_copy.py bench/l3/updresume`). The judge's
`lair.ts` holds workdir.ts line 149 and resume.ts lines 5-42 (39 lines, 2 ranges), each asserted by line number and
sha256; resume.ts's import lines 2-3 are dropped. Cases: every stage (and `x`) x 8 build relations x all 64 bool
combinations, 24 more relations (prefix, extension, last-byte miss, empty, non-ASCII, 64-byte builds) x 8 bool sets,
4,000 random, then the fixed cases. Outputs go to `work/`, which is ignored.

## Results (2026-12-11, main 2b607d59 + this port)

- cases (Mac): 11814 (11744 generated + 70 fixed), 0 unexplained differences on rs/rust and rs/llvm (the core is also
  compared to hand on the same bools).
- mutants (Mac): 15 of 15 killed on both back ends (13 by the verifier, 2 entry mutants by the cases). With
  `--no-verify`, 14 of 15: `active_add_healthy` changes no output because `Healthy` is matched before `is_active` is
  called, so only the contract on `is_active` rejects it.
- structure: 0 differences (3 fns, 4 types).
- perf smoke (PC Linux, 15 alternating rounds, ratio = Pruv / hand; 0 allocations in every cell):

| cell | rs/rust | rs/llvm |
|---|---|---|
| decide M | 0.971 | 1.229 |
| decide L | 0.990 | 1.132 |
| decide tiny | 1.093 | 1.100 |

Cells over 1.0 have GAPS rows LMAPABV-P1..P5.


## History: results 2026-12-05 (Mac; the i64-code port of the earlier pin)

- cases: 11,744 cases, 0 differences on rs/rust and rs/llvm (the core is also compared to hand on the same bools).
- mutants: 14 of 14 killed (12 refused by the verifier, 2 entry mutants by the judge).
- perf: smoke, loaded (Mac 1-min load 56, 5 rounds), ratio = Pruv / hand, 0 allocations both; smoke only, counted in
  REMEAS-n.

| cell | rs/rust | rs/llvm |
|---|---|---|
| M | 0.692 | 0.754 |
| L | 0.848 | 1.029 |

## History: perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.3-1.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | decide cell=L | 1.001 (0.985-1.011) | noise band (over median) |
| rs/rust | decide cell=M | 0.989 (0.945-0.995) | at or under hand |
| rs/llvm | decide cell=L | 0.974 (0.952-0.979) | at or under hand |
| rs/llvm | decide cell=M | 0.920 (0.900-0.937) | at or under hand |
