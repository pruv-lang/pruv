# LMAP-DU engblock: engine-blocked verdict and engine run count

Lair commit **74dc1179** (read only). Hand Rust written first (`hand/engblock.rs`), then `root.pruv` with the same
functions in the same order (`run.py` checks the fn names: 4 and 4, same order).

## Pieces

| Lair source (74dc1179) | entry | notes |
|---|---|---|
| src/logic/engines.ts 7-9 `isAcpEngine` (+ contracts.ts 473 `ACP_ENGINE_IDS`) | `is_acp_engine(engine) -> bool` | copied unchanged from bench/l3/dqpreds (LMAP-CY) |
| src/backend/engine-blocked.ts 10-13 `terminalLoginCommand` | `login_command_source(engine, has_reported) -> i64` | returns the source of the command; the host owns the strings |
| src/backend/engine-blocked.ts 24-39 `engineBlockedError` (verdict half) | `engine_block(engine, install_only, explicit_unusable, state, app_login) -> i64` | returns the verdict; the host builds the error |
| src/backend/engine-active-count.ts 21-35 `engineRunCount` | `engine_run_count(engine, run_turn_id, run_has_turn, run_turn_start, run_turn_end, turn_ids, turn_engine, run_default_engine, deleg_found, deleg_engine, attempt_start, attempt_end, attempt_status, attempt_engine) -> i64` | host flattens sessions / runs / delegations |

Not ported (host): `detailNotSentError`, `WireError` / `wire` / `wireLocal` / `withJosa` / `ENGINE_LABELS` texts,
`engineInstallOnlyJob` / `installingError` (module state in engine-children.ts), `AGENTS[id].loginCommand` strings
(agents.ts 146, 199, 218, 246, 262, 272), the `delegations.find(entry => entry.id === id)` lookup.

## Codes

- engine: ENGINE_IDS position (codex 0, claude 1, agy 2, grok 3, opencode 4, kiro 5, qwen 6, gemini 7, copilot 8,
  cursor 9), numbering from bench/l3/mcpusable (LMAP-CB); -1 no engine.
- EngineState: checking 0, ready 1, missing 2, unsupported-version 3, login-required 4, usage-limit 5, unknown 6.
- attempt status: DelegationStatus as dqpreds (running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5,
  unknown 6) plus preparing 7.
- deleg_found: 0 not found (or no session / no delegations), 1 found without `write`, 2 found with `write`.
- login source: 0 reported (`info.loginCommand`, not undefined / null; `''` is kept as `??` keeps it), 1 the agent's,
  2 `codex login`, 3 `claude`, 4 the id.
- block verdict: 0 installing, 1 detail (detailNotSentError), 2 missing, 3 login grok, 4 login in-app, 5 login terminal.

Host flags: `has_reported = loginCommand !== undefined && !== null`; `install_only = Boolean(engineInstallOnlyJob(id))`;
`explicit_unusable = Boolean(info.locate?.explicitUnusable)`; `run_has_turn = Boolean(run.turnId)`;
`run_default_engine = session ? engineOf(session) ?? -1 : -1`; a run's turns are its session's region
`[run_turn_start, run_turn_end)` of the flat `turn_ids` / `turn_engine` (-1 = no `execution.engine`).

## Contracts

- `is_acp_engine`: `result == (4 <= engine <= 9)`.
- `login_command_source`, `engine_block`: every branch pinned by an exact `ensures` (5 and 7 lines).
- `engine_run_count`: requires equal lengths and in-bounds ranges; ensures `0 <= result <= runs + delegations`; 0 when the
  engine appears in no default, turn, delegation or attempt; `runs + delegations` when every run has no turn and
  defaults to it and every delegation is found without write on it. The turn id compare is not pinned (`Vec<String>`
  elements are not readable in a contract, LMAPDK-C1): its mutants are killed by cases.

Intent / bug / accident split: no difference found against Lair, so no KD rows. The `deleg_found != 0` test is kept
as the source has `if (!item) continue` though the host passes -1 as the engine of a missing delegation.

## Results

- Cases: 10,900 (L 50 all engines x 5 reported forms; B 6,720 = 10 engines x 2 install x 4 locate x 7 states x 2 appLogin
  x 3 reported x 2 detailI18n; R 4,130 = pins (empty, no-turn defaults, missing session, duplicate turn ids first match,
  every attempt status, two live attempts counted once) + 4,000 random), judged by Node on the exact source lines:
  **rs/rust 0 and rs/llvm 0 unexplained differences** (hand and Pruv both).
- Mutants (14): 9 rejected by the verifier (acp_table, reported_first, codex_claude, install_first, missing_login,
  grok_verdict, default_engine, has_turn, write_found), 5 detected by cases (turn_eq 321, turn_fallback 139,
  first_match 76, preparing 64, running 134). None survived.
- Structure: 4 fns in root.pruv and hand, same names, same order.

Perf (smoke, loaded: Mac load ~23, 7 rounds, hand and Pruv alternating; n turns in sessions of 100, n / 100 runs whose
turn is the session's last, n / 100 delegations, half with 4 write attempts; ratio = Pruv / hand):

| backend | cell | Pruv ns/call | hand ns/call | ratio | allocs |
|---|---|---|---|---|---|
| rs/rust | M 1,000 | 2,465 | 2,451 | 1.006 | 0/0 |
| rs/rust | L 100,000 | 314,334 | 247,042 | 1.272 | 0/0 |
| rs/llvm | M 1,000 | 2,476 | 3,111 | 0.796 | 0/0 |
| rs/llvm | L 100,000 | 252,750 | 253,167 | 0.998 | 0/0 |

No cell at 1.5x or more: smoke only, counted in REMEAS-n. The rs/llvm string compare did not show LMAPDD-P1 here
(turn ids are short); it stays off the gate in any case.

## How to run

```
PRUVC_RS=<release pruvc> python3 bench/l3/engblock/run.py --only cases     # judged cases, both backends
python3 bench/l3/engblock/run.py --only mutants
python3 bench/l3/engblock/run.py --only perf --rounds 7
```

Without the Lair repo (PC lanes), pass `--lair-copy DIR` holding src/shared/contracts.ts, src/logic/engines.ts,
src/backend/engine-blocked.ts and src/backend/engine-active-count.ts at 74dc1179. Output goes to `work/` (not committed).

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 7.2-8.4 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | run_count n=1000 | 0.926 (0.921-0.978) | at or under hand |
| rs/rust | run_count n=100000 | 0.930 (0.838-0.981) | at or under hand |
| rs/llvm | run_count n=1000 | 1.117 (1.103-1.139) | over hand in every run |
| rs/llvm | run_count n=100000 | 1.087 (1.009-1.160) | over hand in every run |
