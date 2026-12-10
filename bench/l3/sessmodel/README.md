# LMAP-FC sessmodel: session engine / model / account / effort / speed changes (decision half)

Lair commit **67a8cfa4** (read only; session-model.ts there is the same as HEAD 836be5d6). Hand Rust written first
(`hand/sessmodel.rs`), then `root.pruv` with the same functions in the same order (`run.py` checks the fn names: 16
and 16, same order).

## Pieces

| Lair source (67a8cfa4) | entry | notes |
|---|---|---|
| src/logic/engines.ts 7-9 `isAcpEngine` (+ contracts.ts 473) | `is_acp_engine(engine) -> bool` | the i64-code version engblock had at its 74dc1179 pin (engblock now takes threadslot's `Engine` enum, LMAP-AAO) |
| src/backend/requests/session-model.ts 41-44 `speedsOf` | `account_list(present, account) -> bool`, `speeds_of(models, model) -> i64` | which list (account's own or the engine's), then the first model index |
| session-model.ts 47-49 `keepSpeed`, 52-56 `explicitSpeed` | `speed_pick(explicit, kind, speeds, speed) -> i64` (inner `keep_speed` / `explicit_speed` over a model's region) | -2 refused, -1 null, k the kept index |
| session-model.ts 59-62 `assertTemporaryEngine` | `temporary_engine(temporary, engine) -> i64` | 0 ok, 2 temporaryAcp, 3 temporaryGrok |
| session-model.ts 65-107 `setSessionModel` | `model_plan(..) -> Vec<i64>`, `model_change(..) -> Vec<i64>` | plan: which account the deps get and which effort dep runs; change: refusal and the field codes |
| session-model.ts 110-122 `setSessionEffort` | `effort_change(..) -> i64` | 0 no change, 1 set, 2 delete, 3 refused |
| session-model.ts 125-137 `setSessionSpeed` | `speed_change(..) -> i64` | -3 refused, -2 no change, -1 delete, k set |

Not ported (host): the deps (`keepEffort`, `explicitEffort`, `assertPickable`, `accountEngine`, `assertEngineLogin`,
`assertEngineOn` / `engineEnabled`, `engineOf`, `assistantMode`), the model lists themselves, the session writes
(`structuredClone`, save / saveHead / forgetRecovery / invalidatePlanning / cancelRecoveryIn / changed), `snapshot`,
`wire` / `WireError` texts. The host calls `model_plan`, asks the deps with that account, picks the list with
`account_list`, flattens it and calls `model_change` with the answers.

## Codes

- engine: ENGINE_IDS position (codex 0 .. cursor 9), -1 undefined.
- optional text kind: 0 undefined, 1 null, 2 string; session fields pass `has` (not undefined and not null; `Session.effort`
  may be null, which `?? null` treats as absent) + the text.
- effort dep answer kind: 0 null, 1 string, 2 refused (the dep threw; only `explicitEffort` throws, so
  `requires eff_kind != 2 || req_effort_kind != 0`).
- model list: `models` ids, `mstart` / `mend` each model's region of the flat `speed_ids` (no `speeds` field = empty
  region; no list = empty columns).
- `model_plan`: [account source (0 undefined, 1 the request's text, 2 the session's account), effort dep (0 keepEffort,
  1 explicitEffort)].
- `model_change`: [refusal (0 none, 1 engine off, 2 temporary ACP, 3 temporary grok, 4 not pickable, 5 account not
  found, 6 engine login removed, 7 effort refused), changed, effort set (1) / delete (0), speed index / -1 delete,
  engine set / -1, assistant-mode engine / -1, account source written (0 delete)]. Refused and unchanged rows are
  `[r, 0, 0, -1, -1, -1, 0]`.

## Contracts

- `is_acp_engine`, `eng_or_codex`, `truthy`, `account_list`, `account_source`, `account_truthy`, `model_plan`,
  `temporary_engine`: every branch pinned exactly.
- `speeds_of`, `keep_speed`, `explicit_speed`, `speed_pick`: result range inside the list / region, and the null /
  refused results pinned for non-text kinds, the empty text and empty regions. Which element matches is not pinned
  (`Vec<String>` elements are not readable in a contract, LMAPDK-C1): its mutants are killed by cases.
- `model_change`: requires equal column lengths, engine codes in -1..9 and the effort-throw rule; ensures length 7,
  ranges, refused / unchanged rows, each refusal code against its cause (engine off pinned when the engine changes
  from the defaulted one and is off), engine written = resolved engine, mode only for the assistant, kept speed only
  with a session speed, effort set only for a non-empty answer, refusal 0 when every answer is good and no account is
  resolved.
- `effort_change`, `speed_change`: ranges, refusals pinned (non-empty request without a usable answer; non-null speed
  without an engine; empty speed text), the null / undefined request rows pinned against the session flag.

Intent / bug / accident split: no difference found against Lair, so no KD rows (no spec judge needed). Two shapes are
recorded as intent: the host maps `session.effort === null` to absent as `?? null` does, and the speed index points
into the host's list, whose text equals the request / session text by the compare.

## Results

- Cases: 13,220 (T 20 = both temporary flags x 10 engines; K 1,313, E 1,137, S 1,256, M 9,494: pinned grids
  (every speed kind x model x list shape; effort / speed request x answer x session forms incl. null session effort;
  setSessionModel 5 request engines x 3 session engines x 4 account forms x 3 session accounts x 3 account engines x
  12 tweaks for each refusal, assistant, null effort) + 6,000 random), judged by Node on the exact source lines:
  **rs/rust 0 and rs/llvm 0 unexplained differences** (hand and Pruv both). Every outcome is reached (M: change 4,547,
  no change 597, refusals 1-7 219-1,838 each; E, S, K: change / no change / refused / kept).
- Mutants (rs/rust, Mac): 17/17 killed. 3 detected by the cases (engine_on_default 59, login_null 75, same_speed 94);
  14 rejected by the contracts: 10 `ensures` (refusal_order, account_null, empty_account, same_account_kept,
  effort_empty_set, mode_engine, effort_refuse_empty, speed_null_no_engine, keep_empty_speed, explicit_null),
  1 `invariant_preserved` (acp_table), 3 solver `timeout` on the broken obligation (temp_grok, switch_keeps_account,
  speed_region; the unmutated root verifies on the same loaded Mac). `--mutants a,b` runs a subset (lanes split the
  list).
- Structure: 16 fns in root.pruv and hand, same names, same order.

## Perf

Smoke, loaded (Mac, load average 17-51 while mutants built; PC lane refused with rc 91). Smoke only, counted in REMEAS-2.
Median ns per call over 7 rounds, hand and Pruv alternating, ratio = Pruv / hand. Every ratio is under 1.5;
allocations equal in every cell (model_change: 1 per call on both sides, the result Vec).

| cell | back end | Pruv ns | hand ns | ratio | allocs / round |
|---|---|---|---|---|---|
| L speed_pick (8 speeds, 100,000 picks) | rs/rust | 11.37 | 18.06 | 0.630 | 0 / 0 |
| M model_change (50 models, 1,000 requests) | rs/rust | 155.08 | 140.29 | 1.105 | 1000 / 1000 |
| L speed_pick | rs/llvm | 13.05 | 11.06 | 1.181 | 0 / 0 |
| M model_change | rs/llvm | 98.42 | 92.29 | 1.066 | 1000 / 1000 |

## How to run

```
python3 bench/l3/sessmodel/run.py --only cases     # judged cases, both backends
python3 bench/l3/sessmodel/run.py --only mutants   # or --mutants name,name
python3 bench/l3/sessmodel/run.py --only perf --rounds 7
```

Without the Lair repo (PC lanes), pass `--lair-copy DIR` holding src/shared/contracts.ts, src/logic/engines.ts and
src/backend/requests/session-model.ts at 67a8cfa4. Output goes to `work/` (not committed).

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
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | speed_pick L | 1.019 (0.959-1.063) | noise band (over median) |
| rs/rust | model_change M | 1.035 (1.027-1.043) | over hand in every run |
| rs/llvm | speed_pick L | 1.279 (1.134-1.490) | over hand in every run |
| rs/llvm | model_change M | 1.119 (1.071-1.152) | over hand in every run |
