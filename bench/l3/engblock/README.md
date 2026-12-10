# LMAP-AAO engblock: engine-blocked verdict and engine run count

Lair commit **dc75b4738** (read only). Hand Rust written first (`hand/engblock.rs`), then `root.pruv` with the same
types and functions in the same order. `run.py` compares the whole text after a few spelling rules, plus the loop and
allocation counts per function.

## Entries

| Lair source | entry | notes |
|---|---|---|
| src/logic/engines.ts `isAcpEngine` (+ `ACP_ENGINE_IDS`) | `is_acp_engine(Engine) -> bool` | exhaustive match |
| src/backend/engine-blocked.ts `terminalLoginCommand` | `login_command_source(Engine, has_reported: bool) -> LoginSource` | where the command comes from; the host owns the strings |
| src/backend/engine-blocked.ts `engineBlockedError` (verdict half) | `engine_block(Engine, install_only, explicit_unusable, EngineState, app_login) -> Block` | the host builds the error |
| src/backend/engine-active-count.ts `engineRunCount` | `engine_run_count(Engine, Vec<Run>, Vec<Turn>, Vec<Delegation>, Vec<Attempt>) -> usize` | host maps sessions / runs / delegations to records |

Not ported (host): `detailNotSentError`, the error and label texts, `engineInstallOnlyJob` / `installingError`, the
`AGENTS[id].loginCommand` strings (agents.ts), the delegation lookup by id.

## Host side

- `Engine` is in `ENGINE_IDS` order; "no engine" is `None`.
- `has_reported` is `loginCommand` neither undefined nor null (an empty string counts, as `??` keeps it).
- `Run.has_turn` is `Boolean(run.turnId)`; `Run.turn_start..turn_end` is its session's region of `turns`;
  `Run.default_engine` is `engineOf(session)`, `None` without a session.
- `Delegation.found`: `Missing` (no session, no list or no match), `Plain` (no `write`), `Write`;
  `attempt_start..attempt_end` is its region of `attempts`.

## Contracts

- `is_acp_engine`, `login_command_source`, `engine_block`: every branch pinned by an exact `ensures`.
- `engine_run_count`: `result <= runs + delegations`; 0 when the engine appears in no default, turn, delegation or
  attempt; `runs + delegations` when every run has no turn and defaults to it and every delegation is plain on it.
  The turn id compare is not pinned: its mutants are killed by cases.
- The region bounds are not a `requires`: the Rust backend cannot yet read a record element field in a runtime-checked
  `requires` (gap LMAPAAO-G1), so both hand and Pruv also test `< len` in the two region loops.

No known difference from Lair.

## Results (2026-12-10, LMAP-AAO)

Checks (main e74c5b16, Lair dc75b4738):

- Structure: 0 differences between hand Rust and Pruv (4 fns, 10 types).
- Cases, seed 1 `--random 4000`: 11228 (L 82, B 6752, R 4394; 7228 fixed, 328 of them new), 0 unexplained differences on
  rs/rust and rs/llvm.
- Mutants (rs/rust): 14 of 14 killed; 9 rejected by the verifier, 5 killed by cases (turn_eq 321, turn_fallback 139,
  first_match 76, preparing 74, running 144).

Perf smoke (PC Linux, main e74c5b16, 11 alternating rounds, Pruv / hand):

| cell | back end | time | allocs, peak heap | max RSS KB |
|---|---|---|---|---|
| run_count n=1000 | rs/rust | 1.045x | 0 / 0 on both | 11628 / 11628 |
| run_count n=100000 | rs/rust | 1.187x | 0 / 0 on both | 14596 / 14592 |
| run_count n=1000 | rs/llvm | 1.395x | 400 vs 0, 41520 vs 0 B | 11628 / 11628 |
| run_count n=100000 | rs/llvm | 1.737x | 4 vs 0, 4152000 vs 0 B | 18592 / 14544 |

All four are over 1.0x (gap rows LMAPAAO-P1..P4). The rs/llvm entry rebuilds the four record Vecs on every call.

## How to run

```sh
python3 bench/l3/engblock/run.py --only cases      # judged cases, both backends
python3 bench/l3/engblock/run.py --only mutants
python3 bench/l3/engblock/run.py --only perf --rounds 11
```

`LAIR_REPO` names the Lair checkout (default `~/Projects/lair`). Without it, pass `--lair-copy DIR` holding the four
`src/` files at the pinned commit. Output goes to `work/` (not committed).

## History: results at Lair 74dc1179 (LMAP-DU, integer codes)

### Results (LMAP-DU)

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

### Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 7.2-8.4 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | run_count n=1000 | 0.926 (0.921-0.978) | at or under hand |
| rs/rust | run_count n=100000 | 0.930 (0.838-0.981) | at or under hand |
| rs/llvm | run_count n=1000 | 1.117 (1.103-1.139) | over hand in every run |
| rs/llvm | run_count n=100000 | 1.087 (1.009-1.160) | over hand in every run |
