# schedgate

`hand/schedgate.rs` and `root.pruv` implement the schedule decisions from
Lair commit `dc75b4738` (LMAP-ZO) with matching types, functions and branches.
`pruv.json` is the Pruv manifest. `judge.mjs` runs the pinned TypeScript in
Node with a fake settle timer. `harness.rs` compares the hand and generated
Rust lanes with that oracle on the rs/rust and rs/llvm backends.

| Lair | Port |
| --- | --- |
| `schedule-limit-gate.ts` 4-8 | `undecided_poll_ms` / `recovery_undecided_ms` (`u64`), `undecided_max_polls` / `recovery_undecided_max` (`usize`) |
| `schedule-limit-gate.ts` 14-21 | `settle_step(SpendState, closing, polls) -> Settle`: `Done(SendVerdict)` or `Poll` |
| `schedule-limit-gate.ts` 26-31 | `recovery_step(SpendState, Option<usize>) -> Option<usize>`: the count to store, `None` to delete it and not wait |
| `action-setup.ts` 26-29 | `action_task(Option<ScheduleFacts>) -> Option<bool>`: `None` is no task, else `enabled` |
| `action-setup.ts` 32-36 | `ingest_task`, same result |
| `action-setup.ts` 39-43 | `connector_task`, same result, and `connector_cwd(cwd, project) -> &str` |

`ScheduleFacts` holds `wake` (`NoScript`, `NoOn`, `Webhook`, `Connector`),
`repeat` (`Once`, `Github`, `Other`), `paused`, `done` and `done_reason_once`.

## Structure (hand Rust vs Pruv)

The runner checks that both files have the same 10 functions in the same order.
Types, parameters, results and branches match. Structure differences: 0.

## Contracts

Every earlier ensures is carried over to the new shape, except those that only
bounded the old encoding: `0 <= result <= 2` on the five code results,
`len(result) == 2`, `0 <= result[0] <= 1` and `result[0] == 0 ==> result[1] == 0`.
`connector_cwd` states the picked length; the judge compares the text.

## Host side

Host code stays in Lair, including `createTaskActions`, `localDay`, result
record strings, timers, and the `recoveryPolls` map. An absent connector cwd
reaches the ports as `""`. A cwd with a lone surrogate has no Rust `str` form
and stays host-side (not generated). The settle oracle replays the loop from
poll zero. Polls beyond the cap use the terminal check at the cap, the last
iteration the host can reach.

## Running

Run `python3 bench/l3/schedgate/run.py` from the repository root with Node
(native TypeScript stripping), rustc, pruvc-rs, and clang available. The runner
reads the pinned source with `git show` under `LAIR_REPO` (default
`~/Projects/lair`). Pass `--lair-copy DIR` to read the two original files under
their Lair-relative paths instead. Set `PRUVC_RS` or `PRUV_CLANG` to select a
local tool binary.

Use `--only cases`, `--only mutants`, or `--only perf` to run a single phase.
`--random` and `--seed` control the generated cases. `--cells M --rounds 11`
times one million calls per function and lane each round. It reports median
nanoseconds, the Pruv/hand ratio, allocation calls per round and peak heap.

## Results

3485 cases (113 fixed), no differences on hand, rs/rust and rs/llvm. All 14
mutants are rejected by the verifier (rs/rust).

Perf smoke (PC Linux, tree aacab17a + LMAP-ZO, 11 alternating rounds, load 3.0,
2026-12-10). Time is Pruv/hand; neither lane allocates. Rows LMAPZO-P1..P6 in
the gap list.

| Cell (1M calls) | rs/rust | rs/llvm |
| --- | ---: | ---: |
| action_task M | 1.003 | 4.302 |
| recovery_step M | 1.037 | 1.050 |
| settle_step M | 1.005 | 1.264 |

The rs/llvm `action_task` cost is the generated binding passing
`Option<ScheduleFacts>` through six words around a body of a few instructions.

## Perf history, 7ef7449c i64 shapes (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 9.1-10.1 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | action_code M | 1.092 (1.021-1.149) | over hand in every run |
| rs/rust | recovery_step M | 0.989 (0.971-1.001) | noise band (under median) |
| rs/llvm | action_code M | 1.189 (1.163-1.250) | over hand in every run |
| rs/llvm | recovery_step M | 0.548 (0.532-0.631) | at or under hand |

## Perf history, 7ef7449c i64 shapes (PC Linux, REMEAS-8, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 7.2-16.0 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | action_code M | 1.438 (1.064-1.775) | over hand in every run |
| rs/rust | recovery_step M | 1.015 (0.805-1.039) | noise band (over median) |
| rs/llvm | action_code M | 1.053 (0.889-2.479) | noise band (over median) |
| rs/llvm | recovery_step M | 0.638 (0.590-0.842) | at or under hand |

## Perf history, 7ef7449c i64 shapes (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 7.7-8.7 at run start (loaded: 3 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | action_code M | 1.128 (1.122-1.160) | over hand in every run |
| rs/rust | recovery_step M | 0.986 (0.977-1.003) | noise band (under median) |
| rs/llvm | action_code M | 1.190 (1.172-1.193) | over hand in every run |
| rs/llvm | recovery_step M | 0.532 (0.523-0.536) | at or under hand |
