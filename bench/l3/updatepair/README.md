# Update pair

Pure update-pair decisions from Lair commit `8bd72631`, implemented in hand
Rust and Pruv. The inputs are already encoded by the caller.

| Lair source | Port |
| --- | --- |
| `update-pair.ts:14-22,25-34,37` | `side_of`, `pair_plan`, `keeps_apply_error` |
| `update-pair.ts:108-114` | `judge_host` |
| `update-pair.ts:81,120-158` | `give_up_ms`, `is_overdue`, `before_state`, `after_state`, `after_status`, `after_apply` |
| `update-pair.ts:338` | `clears_notice` |

The caller supplies truthiness flags, elapsed time, flow identity, and await
results. Unknown phase, connection, notice, and notice-plan codes retain Lair's
default behavior. Side codes are required to be in range when the plan consults
them. The verdict must be in range when a current, on-time flow has a status.

## Run

With the Rust Pruv compiler built and Rust, clang, and Node (with
`stripTypeScriptTypes`) available:

```sh
python3 bench/l3/updatepair/run.py --lair-copy /path/to/pinned-lair
python3 bench/l3/updatepair/run.py --only perf --rounds 5
```

The copy must contain `src/renderer/panels/update-pair.ts` from `8bd72631`.
On the development Mac, omitting `--lair-copy` reads it with `git show`.
Use `PRUVC_RS` to select an existing compiler and `PRUV_CLANG` to select clang.
The runner automatically removes its workspace. Select `--only cases` or
`--only mutants` for isolated checks.

The LMAP-O judge asserts each embedded source line before stripping types.
Fake guest calls, time, scheduling, toast, and local apply expose the order of
effects and the final pending flow. The exhaustive grids compare hand Rust
and both Pruv back ends with the Lair decisions. The mutation
builds deliberately skip proof checking so each mutant must fail the
differential judge.

Perf reports Pruv/hand median time ratios for `pair_plan` and `judge_host`.
It uses only smoke-sized cells and has no ratio threshold.

## Known differences

None. The pinned Lair output is the expected result for every case, so the
spec judge has no overrides.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | pair_plan | 0.905 (0.763-0.921) | at or under hand |
| rs/rust | judge_host | 1.000 (0.980-1.009) | noise band (under median) |
| rs/llvm | pair_plan | 1.006 (0.991-1.025) | noise band (over median) |
| rs/llvm | judge_host | 1.000 (1.000-1.025) | noise band (under median) |
