# LMAP-CT: update resume decision: `decideResume` (Lair @ 17101ad5)

The whole of Lair `src/desktop/update/resume.ts` (42 lines): the pure choice of what the next app start does after the
update helper died. It reads no files; the host (`resumeAtStartup`, src/desktop/update-health.ts:605, every app start
with an update job) reads job.json / move-log.json and calls it.

Hand Rust came first (`hand/updresume.rs`). Pruv follows with the same 15 fns in the same order (`root.pruv`). The judge
is Node running the Lair lines themselves.

## Pieces (Lair commit 17101ad5)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| resume.ts 9 | `ResumeDecision` `'none' \| 'hold' \| 'watch' \| 'finish' \| 'handoff'` | i64 code 0..4; `resume_none()` .. `resume_handoff()` code fns (LMAPAL-G2) |
| types.ts 68 | `JobStage` (10 names) | i64 stage code 0 downloaded .. 9 failed; private code fns for the stages compared |
| workdir.ts 149 | `ACTIVE_STAGES` (helper-started, waiting-exit, swapped, launched) | `active_stage_at(i)` table fn, `is_active_stage` compares its 4 entries directly (workdir.ts is not ported) |
| resume.ts 11-23 | `ResumeFacts` record | only the fields read, as params; `moveSteps.has(..)` of the three names read become three bools |
| resume.ts 25-42 | `decideResume` | `decide_resume(stage, from_build: str, to_build: str, app_build: str, result_for_job, back_begin, new_moving, new_moved, fail_mark, swap_mark_matches) -> i64` |

`decide_resume` does the two build compares once (`is_from`, `is_to`, `string_eq`) and calls the pure core
`decide_resume_core(stage, is_from, is_to, ..bools) -> i64`, whose `ensures` pin every branch (13 implications plus the
0..4 range). The split is there because `string_eq` is not usable in contracts (LMAPBZ-C1); hand Rust has the same split.
`from_build == to_build` (a reinstall of the same build) is reachable and keeps the TS branch order (judged).

Host mapping: the job.json stage string goes to its code; a string that is not a JobStage goes to 0, which gives the
TS answer (every non-active, non-terminal stage ends in `none`; judged as stage `x`). Builds are passed as UTF-8 `str`;
JS `===` on valid text equals the byte compare. No known differences, no spec judge.

## Run

```
python3 bench/l3/updresume/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/updresume/run.py --only mutants   # 14 root.pruv mutants
python3 bench/l3/updresume/run.py --only perf      # M (10,000 calls) and L (1,000,000 calls) vs hand
```

Set `PRUVC_RS` to a release pruvc if the checkout has none. `cases` needs Node 26 and the Lair checkout
(`git show 17101ad5:<file>`), or `--lair-copy DIR` holding `src/desktop/update/workdir.ts` and
`src/desktop/update/resume.ts` at that commit. The judge's `lair.ts` holds workdir.ts line 149 and resume.ts lines 5-42
(39 lines, 2 ranges), each range asserted by line number, first line and sha256 prefix; resume.ts's import lines 2-3
are dropped. Cases: every stage (and `x`) x 8 build relations x all 64 bool combinations, 24 more relations (prefix,
extension, last-byte miss, empty, non-ASCII, 64-byte builds) x 8 bool sets, plus 4,000 random. Outputs go to `work/`,
which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

## Results (2026-12-05, Mac; the PC Linux lane was over its cap)

- cases: 11,744 cases, 0 differences on rs/rust and rs/llvm (the core is also compared to hand on the same bools).
- mutants: 14 of 14 killed (12 refused by the verifier, 2 entry mutants by the judge).
- perf: smoke, loaded (Mac 1-min load 56, 5 rounds), ratio = Pruv / hand, 0 allocations both; smoke only, counted in
  REMEAS-n.

| cell | rs/rust | rs/llvm |
|---|---|---|
| M | 0.692 | 0.754 |
| L | 0.848 | 1.029 |

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.3-1.4 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | decide cell=L | 1.001 (0.985-1.011) | noise band (over median) |
| rs/rust | decide cell=M | 0.989 (0.945-0.995) | at or under hand |
| rs/llvm | decide cell=L | 0.974 (0.952-0.979) | at or under hand |
| rs/llvm | decide cell=M | 0.920 (0.900-0.937) | at or under hand |
