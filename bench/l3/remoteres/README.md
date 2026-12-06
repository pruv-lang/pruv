# remoteres (LMAP-OW): remote result filters

Port of the filter decisions of Lair commit **ebf521df** `src/backend/remote-result.ts`. The Node judge compares line 1
and lines 4-68 of the original with the excerpt in `run.py` line by line before it runs them. The imports on lines 2-3
are replaced by a fixed `ENGINE_IDS` prelude and Node strips the types. The engine order was checked against
`src/shared/contracts.ts` of the same commit.

| entry | Lair lines | decision |
|---|---|---|
| `strip_sandbox` | 6-19 | A sandbox that has a `commands` key loses it. |
| `phone_engine_keep` | 25-28 | An engine is kept when enabled or installing. |
| `row_keep` | 39-43, 55-57 | Indexes (input order) of rows whose temporary flag is 0. A resource row is flagged only when its string session id is temporary. |
| `first_request_hidden` | 44-45 | With a first request and a temporary session the host sets the link to `null`. |
| `gate_code` | 46-54 | 0 skip both, 1 list only, 2 selection only, 3 both. |
| `attention_keep` | 55, 58 | Indexes of attention items that do not belong to a hidden session. |
| `temp_only_paths` | 60-63 | When the list hides sessions, indexes of temporary session paths missing from the shared path set. |
| `status_keep` | 64 | When temp-only paths exist, indexes of the status keys that are not in that set. |

The host owns the `AppRequestResult` and `EngineInfo` objects, the string / truthiness checks, `deps.isTemporary`,
`deps.sessions()`, object copies and key deletion. The shared paths are the workspace, the project, non-empty folder
paths and the paths of kept conversation rows. Hand Rust walks bytes as `u8` and positions as `usize` and never widens
bytes to `i64` (LMAPHE-S1); `i64` is used for flags and returned indexes only. The string sets are built inside each
entry as `HashSet<ref str>` (no set in a public signature, R-6e-27).

## Behaviour classification

- Intent: a remote result hides temporary sessions and Codex isolation recovery commands, and shows the shared path
  state and cancellable engine installs.
- Bug: none found, and the port changes no decision.
- Accident: duplicate paths are decided per input position. A missing workspace path puts an empty string in the shared
  set, and an empty folder path is not a shared-path candidate. Paths must match exactly (no normalisation). Object key
  order is the JS enumeration order.

## How to run

Needs Node with TypeScript type stripping, the Pruv Rust compiler and LLVM tools. Without a Lair checkout pass a
directory that holds `src/backend/remote-result.ts` of `ebf521df`.

```sh
python3 bench/l3/remoteres/run.py --lair-copy DIR
python3 bench/l3/remoteres/run.py --only cases --seed 1 --random 4000 --lair-copy DIR
python3 bench/l3/remoteres/run.py --only mutants --lair-copy DIR
python3 bench/l3/remoteres/run.py --only perf --rounds 5 --cells M,L,tiny
```

`run.py` checks the function names and order and compares both results with the Node output on rs/rust and rs/llvm.
A case line carries the row and attention ids, the status keys, the resource rows, the first-request and selection
state, the phone engine keys and the sandbox command keys. Perf smoke: 1,000 rows (M), 100,000 paths (L), phone
engine decision loop (tiny). Generated files go to `work/`. On rs/llvm an `[i64]` result is a `PruvOwned<i64>`, so
`run.py` fills the `@OUTIMPL@` slot of the harness.
