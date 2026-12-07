# LMAP-TS — write-delegation attempt state decisions (Lair `delegation-write.ts`)

Lair commit `6abd85a4d`, `src/backend/delegation-write.ts` (sha256 `e70ae152…cbba5`). The decision half only; the host keeps the
records, `new Date()`, every text, the `delete` of record fields and the path joins (`join`, `placeDir`).

Hand Rust walks bytes as `u8` / `usize` (LMAPHE-S1): `worker_tail` splits on byte `/`, and `clip_text` counts UTF-16 units from the
UTF-8 lead bytes (a 4-byte lead is 2 units). The Pruv port does the same walk on `text[i]` bytes with `i64` indices (`len()` of a
`str` is `i64`) and checks `is_char_boundary` before every `subview`.

| Piece | Lair file:line | Here |
|---|---|---|
| `workerDirectory` | `:79-81` | `pub fn worker_tail(scope_rel, start_rel) -> String` (the host joins it to `place.dir`: tail = the non-empty `/` parts joined with `/`) |
| `attemptLive` | `:905-906` | `pub fn attempt_live(status)` (copied from `delrestore`) |
| `applicableCandidate` | `:911-913` | private `applicable` |
| `applyProblem` | `:916-926` | `pub fn apply_problem(item_running, outcome, ops, attempts, pick) -> Option<Refusal>` |
| `writeWaitingPick` | `:928-930` | `pub fn write_waiting_pick(...) -> bool` |
| `writeApplyWaiting` | `:935-939` | `pub fn write_apply_waiting(...) -> usize` |
| `liveAttempts` | `:941` | `pub fn live_attempts(attempts) -> usize` |
| `aggregateStatus` | `:944-952` | `pub fn aggregate_status(attempts, map_interrupted) -> DStatus` |
| `.slice(0, 4000)` / `.slice(0, 70_000)` + `length > 70_000` | `:967`, `:1000-1001` | `pub fn clip_text(text, units) -> UnitCut { end, over }` (byte end + truncated flag) |
| `settleAttempt` picks | `:958-980` | `pub fn settle_attempt(got, reap_failed, has_place) -> Settled` |
| `settleWriteRecord` picks | `:986-1004` | `pub fn settle_pick(attempts, policy_on, recovered) -> AutoPick` |
| `cutPaths` | `:1007-1008` | `pub fn cut_paths(n) -> Cut { kept, rest }` (the host formats `… 외 N개`) |
| `placeSweepSets` | `:1042-1063` | `pub fn sweep_sets(delegs, dropped) -> Sweep` (insertion-ordered sets as `Vec<String>`; `placed` is the host-joined `placeDir(dataDir, id, attemptId)`; only write delegations are passed) |

Not ported (host): `join` / `placeDir` (path joins), `CHANGE_REFUSED` texts, `writeResultBody`, `engineText`, the `new Date()` stamps
and the record `delete`s.

Files: `hand/delstate.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (packets, metering
allocator, the three lanes hand / rs/rust / rs/llvm), `judge.mjs` (Node judge on the exact Lair lines), `run.py`, `pruv.json`.

## Shapes

`Att` is one attempt row of the fields the decisions read (`files` = changed-file count, `None` = no list). The sweep sets keep
their insertion order with a borrowed-key `HashSet<ref str>` for roots / known and owned-key `HashSet<String>` for live / released
(the `place.dir` match binding cannot be borrowed past its arm; owned-key copy = LMAPTL-G1 / LMAPTP). Every `vec_push` is guarded by
`len < 1e9`, every set insert by `len < 2^40` (the catalog requires), which only matters past a billion rows.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `error.slice(0, 4000)` (and `body.slice(0, 70_000)`) cuts UTF-16 units, so a surrogate pair at the cut leaves a lone high surrogate | `clip_text` drops the whole pair; the judge compares with a spec clip that never splits a pair | accident (an unpaired surrogate is not valid text) |

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/delstate/run.py                       # structure, cases, mutants, smoke (needs the Lair repo at 6abd85a4d)
PRUVC_RS=<pruvc> python3 bench/l3/delstate/run.py --only cases          # or mutants / structure / perf
python3 bench/l3/delstate/run.py --lair-copy DIR                         # DIR holds src/backend/delegation-write.ts (untracked; PC runs)
```
