# LMAP-FC sessmodel: session engine / model / account / effort / speed changes (decision half)

Lair commit **dc75b4738** (read only; re-pinned and re-shaped by LMAP-AAS, no output change). Hand Rust written first
(`hand/sessmodel.rs`), then `root.pruv` with the same types and fns in the same order (`run.py --only structure`:
16 types and 17 fns, 0 differences).

## Pieces

| Lair source (dc75b4738) | entry | result |
|---|---|---|
| src/logic/engines.ts 7-9 `isAcpEngine` (+ src/shared/contracts.ts 466-467) | `is_acp_engine(Engine)` | bool; `Engine` as in bench/l3/threadslot, the fn as in bench/l3/dqpreds |
| src/backend/requests/session-model.ts 41-44 `speedsOf` | `account_list(&Option<String>)`, `speeds_of(&[ModelSpeeds], &str)` | which list; `Option<usize>` first model |
| session-model.ts 47-49 `keepSpeed`, 52-56 `explicitSpeed` | `keep_speed`, `explicit_speed`, `speed_pick` | `SpeedPick` Refused / Null / Kept(index) |
| session-model.ts 59-62 `assertTemporaryEngine` | `temporary_engine` | `Option<TempRefusal>` |
| session-model.ts 65-107 `setSessionModel` | `model_plan(&ModelRequest, &SessionView)`, `model_change(.., &DepAnswers, &[ModelSpeeds])` | `ModelPlan`; `ModelOutcome` Refused(why) / Same / Changed(..) |
| session-model.ts 110-122 `setSessionEffort` | `effort_change` | `EffortChange` |
| session-model.ts 125-137 `setSessionSpeed` | `speed_change` | `SpeedChange` Refused / Same / Delete / Set(index) |

Inputs that are `string | null | undefined` are the enum `Given`; the effort dep's answer is `EffortAnswer`; a model list
is `Vec<ModelSpeeds>`. `absent` (`value === undefined`) exists because `==` / `is_some` cannot be used on an
`Option<String>` in code (GAPS LMAPAAS-L1). The integer codes of the case lines live only in `harness.rs`.

Not ported (host): the deps (`keepEffort`, `explicitEffort`, `assertPickable`, `accountEngine`, `assertEngineLogin`,
`assertEngineOn` / `engineEnabled`, `engineOf`, `assistantMode`), the model lists themselves, the session writes
(`structuredClone`, save / saveHead / forgetRecovery / invalidatePlanning / cancelRecoveryIn / changed), `snapshot`,
`wire` / `WireError` texts. The host calls `model_plan`, asks the deps with that account, picks the list with
`account_list` and calls `model_change` with the answers.

## Contracts

- `is_acp_engine`, `eng_or_codex`, `absent`, `account_source`, `model_plan`, `temporary_engine`: branches pinned.
- `truthy`, `account_list`, `account_truthy`, `same_account`: the absent / null rows pinned.
- `speeds_of`, `keep_speed`, `explicit_speed`, `speed_pick`: index range and the null / refused rows. Which element
  matches is not readable in a contract (LMAPDK-C1): cases and mutants pin it.
- `model_change`: requires the effort-throw rule; ensures each refusal against its cause. A value `match` cannot sit in
  `ensures`, so the `Changed` fields are pinned by cases and mutants.
- `effort_change`, `speed_change`: refusals and the null / absent request rows.

No difference found against Lair, so no known-difference rows. Intent: the host maps `session.effort === null` to
absent as `?? null` does, and a kept speed index points into the host's list.

## Results

- Cases: 14,671 = 13,220 generated (T 20, K 1,313, E 1,137, S 1,256, M 9,494; seed 1, 6,000 random) + 1,451 fixed
  (control characters U+0000-U+001F in ids and session fields, empty ids, empty / one-item lists, first / last / absent
  speed, every refusal, temporary sessions on each ACP engine and grok). Judged by Node on the exact source lines:
  **rs/rust 0 and rs/llvm 0 unexplained differences** (hand and Pruv).
- Mutants (rs/rust): 17/17 killed. 9 rejected by `ensures` (acp_table, temp_grok, refusal_order, account_null,
  switch_keeps_account, same_account_kept, speed_null_no_engine, keep_empty_speed, explicit_null); 8 detected by cases
  (engine_on_default, empty_account, login_null, speed_region, same_speed, effort_empty_set, mode_engine,
  effort_refuse_empty).
- Structure: 0 differences over 16 types and 17 fns (loop / if / match / push per fn).

## Perf

Smoke only: PC Linux WSL, main f07ff331 + LMAP-AAR + LMAP-AAS, 2026-12-10, one run of 9 alternating rounds, ratio =
Pruv / hand. All checksums matched; max RSS equal in every cell.

| cell | back end | time | allocs Pruv / hand | peak heap Pruv / hand | GAPS |
|---|---|---|---|---|---|
| speed_pick L | rs/rust | 1.163 | 0 / 0 | 0 / 0 | LMAPAAS-P1 |
| model_change M | rs/rust | 2.052 | 0 / 0 | 0 / 0 | LMAPAAS-P2 |
| speed_pick L | rs/llvm | 4.200 | 200000 / 0 | 384 / 0 B | LMAPAAS-P3 |
| model_change M | rs/llvm | 11.507 | 29760 / 0 | 6432 / 0 B | LMAPAAS-P4 |

Causes: on rs/rust the public entry walks every model and speed string to check lengths; on rs/llvm the
`Vec<ModelSpeeds>` parameter is rebuilt as a view per call (one Vec per model read).

## How to run

```
python3 bench/l3/sessmodel/run.py --only cases       # judged cases, both back ends
python3 bench/l3/sessmodel/run.py --only mutants     # or --mutants name,name
python3 bench/l3/sessmodel/run.py --only structure
python3 bench/l3/sessmodel/run.py --only perf --rounds 9
```

The Lair repo is read from `LAIR_REPO` (default `~/Projects/lair`). Without it (PC lanes), pass `--lair-copy DIR` made
by `prep_lair_copy.py`, holding src/shared/contracts.ts, src/logic/engines.ts and
src/backend/requests/session-model.ts at dc75b4738. Output goes to `work/` (not committed).

## Perf (PC Linux, REMEAS-4, K=2) — superseded by REMEAS-5 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 6.2-9.0 at run start (loaded: 1 of 2 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | speed_pick L | 1.019 (1.017-1.022) | over hand in every run |
| rs/rust | model_change M | 1.022 (1.015-1.030) | over hand in every run |
| rs/llvm | speed_pick L | 1.148 (1.141-1.156) | over hand in every run |
| rs/llvm | model_change M | 1.158 (1.145-1.171) | over hand in every run |

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.0-19.6 at run start (loaded: 2 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | speed_pick L | 1.026 (1.024-1.131) | over hand in every run |
| rs/rust | model_change M | 1.022 (1.018-1.028) | over hand in every run |
| rs/llvm | speed_pick L | 1.148 (1.114-1.206) | over hand in every run |
| rs/llvm | model_change M | 1.149 (1.131-1.240) | over hand in every run |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 0.0-13.4 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | speed_pick L | 1.013 (1.007-1.045) | over hand in every run |
| rs/rust | model_change M | 1.028 (1.025-1.043) | over hand in every run |
| rs/llvm | speed_pick L | 1.133 (1.121-3.518) | over hand in every run |
| rs/llvm | model_change M | 1.138 (1.130-1.181) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 2.7-21.1 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. Measured before the LMAP-AAS re-shape.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | speed_pick L | 1.019 (0.959-1.063) | noise band (over median) |
| rs/rust | model_change M | 1.035 (1.027-1.043) | over hand in every run |
| rs/llvm | speed_pick L | 1.279 (1.134-1.490) | over hand in every run |
| rs/llvm | model_change M | 1.119 (1.071-1.152) | over hand in every run |
