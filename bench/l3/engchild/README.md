# LMAP-UB — engine children (Lair `src/backend/engine-children.ts`)

Lair commit `5144fa1c7`. The file's lines 16 to the end: per-engine child counts, install / update locks, update reservations,
generations, terminal holds (`holdEngineTerminal` / `releaseEngineTerminal`), `trackEngineProcess`, `spawnEngine`'s win32
launcher test, `START_FAILURE_CODES` / `engineStartFailure` and the control flow of `startEngine`.

## Entries (`hand/engchild.rs`, `root.pruv`, same functions in the same order)

The host keeps one `EngState { count, generation, install_job, update_job, reserved }` per engine and the hold list; each call gets
the state it reads and returns the next one. Engines are the `Engine` enum in Lair's `counts` order.

| Entry | Lair | Result |
|---|---|---|
| `child_counts(&EngState, &[Hold], Engine)` | `engineChildCounts` (terminals = run-set sizes of that engine's holds, requests = count - terminals, floored at 0) | `Counts` |
| `locked`, `install_only_job` | `engineLocked`, `engineInstallOnlyJob` | `bool`, `Option<String>` |
| `free_gate(state, leftover, in_check)`, `openable_gate(...)` | `assertEngineFree`, `assertEngineOpenable` (the throw as a `Gate` verdict: `Free`, `Installing`, `Updating`) | `Gate` |
| `reserve`, `release_update` | `reserveEngineUpdate`, `releaseEngineUpdate` | `Next { state, ok }`, `EngState` |
| `begin_install`, `end_install`, `begin_update_if_idle` | `beginEngineInstall`, `endEngineInstall` (only the matching job id), `beginEngineUpdateIfIdle` | `EngState`, `Next` |
| `track_start`, `track_finish(state, done)` | `trackEngineProcess` up / down (the host keeps the per-child `done` flag; `ok` = notify) | `EngState`, `Next` |
| `hold_terminal(state, leftover, in_check, &[Hold], session, engine, run)` | `holdEngineTerminal` after the host took the run number | `HoldOut { holds, delta, gate }` |
| `release_terminal(&[Hold], session, has_run, run)` | `releaseEngineTerminal` | `HoldOut` (`Delta { engine, up, down }` rows, applied and notified in row order) |
| `start_code`, `start_failure(is_wire, Option<&str>)` | `START_FAILURE_CODES`, `engineStartFailure` | `StartCode`, `bool` |
| `first_attempt`, `after_wait`, `second_attempt` | the step table of `startEngine` (retry once after two seconds) | `Retry`, `Again`, `Last` |
| `needs_node(win32, acp, command)`, `node_pick(&[bool])` | `spawnEngine`'s `/\.[cm]?js$/i` test, the first folder whose `node.exe` exists | `bool`, `Option<usize>` |

Not ported (host): `AsyncLocalStorage` (`allowInstallCheck`), the listener list, `spawn`, timers and `AbortSignal`, `WireError` /
`wire` / `engineText` message building, `recordEngineRoot`, `existsSync`, and the folder list of `node_pick` (command dir, `PATH`
split on `;`, four dirs up: it uses win32 `path.dirname`). Plain field reads (`engineUpdateReserved`, `engineGeneration`, …) are
not entries. A hold is one session, one engine and its run numbers (unique, host guarantee); a re-held session with the same
engine keeps its slot, with another engine it is released first (a `Delta` with `down`) and a new hold goes to the end.
Records are rebuilt in order (a record Vec cannot be edited in place, MAIN-RI1 / LMAPRQ-G1). Hand Rust walks `for held in holds`,
`usize`, `Option<&str>`.

## Known differences

* KD-1 — job ids are non-empty (the host makes uuids); Lair treats `''` as no job. Not judged.
* KD-2 — Pruv caps counts, run lists and the delta list at 1099511627775 (2^40-1) so the usize additions are proved; hand has no cap.
  Not reachable and not judged (as in relocblock).
* `runs` hold unique numbers; the judge issues each run number once.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/engine-children.ts` at the pin; the copy is never committed). `run.py` builds
`blocks_ts.ts` = a stub preamble (the imports) + the file's lines 16 to the end verbatim, and `judge.mjs` runs every case on a fresh
module instance in Node. Each case is one of: `S` an op script (install / update / reserve / track / hold / release / query),
`T` a `startEngine` scenario (real two-second wait), `F` / `C` the failure verdict and table index, `N` the win32 node pick.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9]
```

Smoke cells: `child_counts` M / L (2000 / 20000 holds x 4 runs), a hold / release stream M / S (2000 events over 200 sessions /
400 over 40; each call rebuilds the Vec), `start_code` x 100000, `node_pick` (200 folders); allocation count and peak heap come from a
counting allocator in `harness.rs`.
