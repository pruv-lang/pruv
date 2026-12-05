# LMAP-CH: remote gate tables

Port of the remote gate tables in Lair (commit `cabeafa5`):

| Lair source | Port (`root.pruv`, same fns in `hand/gatetables.rs`) |
|---|---|
| `src/shared/remote-channels.ts` `REMOTE_APP_COMMAND_REPLY` | `remote_app_command_reply()` |
| `REMOTE_REQUEST_CHANNELS` (37 names) | `remote_request_channel_count()`, `remote_request_channel_at(i)`, `is_remote_request_channel(name)` (= `includes`) |
| `DOOR_ACTIONS` (7 names) | `door_action_count()`, `door_action_at(i)`, `is_door_action(name)` (= `includes`) |
| `src/shared/host-admin.ts` `HOST_ADMIN_ACTIONS` (22 keys) | `host_admin_level(action)`: 0 not an own key, 1 `view`, 2 `change` |

Constants are fns (`pub const` is not exported, LMAPAL-G2). Each table is one fixed `[str; N]` local and the lookups
compare the name against the entries directly in one loop (STRCOPY-F1): no HashSet / HashMap, no per-element text fn.
`host_admin_level` returns 0 for inherited Object keys (`toString`, `__proto__`, `constructor`, `hasOwnProperty`, ...),
as the callers use `hasOwnProperty` / `Object.hasOwn` (request-gate.ts:203, remote-channels/host-admin.ts:64,
guest-mode.ts:1212).

Contracts: the reply length, both counts, the index bounds of the `_at` fns, the level range 0..2. Table membership is
not stated in a contract (`string_eq` is not usable in contracts, LMAPBZ-C1); the judge covers it.

## Pieces the judge runs

`run.py` builds `work/lair/` from the Lair checkout (or `--lair-copy DIR`) and asserts each piece:

- `remote-channels.ts`: `src/shared/remote-channels.ts` whole (62 lines, sha256 `50e649442c6933c4`)
- `host-admin.ts`: `src/shared/host-admin.ts` whole (30 lines, sha256 `2b5154f5fbb397a9`)
- `gate.ts`: `src/host/request-gate.ts` line 98 (`kindOfAction`) and line 203 (the `remote:host-admin` entry) as
  written, inside a one-entry table, with an import of `host-admin.ts`

`judge.mjs` answers each case from those files (`includes` for the lists; `hasOwnProperty` and `Object.hasOwn` must
agree, and the gate line must say `view` exactly for level 1).

## Run

```
python3 bench/l3/gatetables/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 bench/l3/gatetables/run.py --only cases    # or mutants / perf
python3 bench/l3/gatetables/run.py --lair-copy DIR # DIR holds src/shared/remote-channels.ts, src/shared/host-admin.ts,
                                                   # src/host/request-gate.ts at cabeafa5 (lanes without the Lair repo)
```

Cases: every table entry against all three lookups, one-byte-off near misses (changed, dropped, added), prefix-only,
case changes, trailing space / NUL, empty, inherited Object keys, cross-table names, and `--random` (default 4000)
random names. Perf cells: `is_remote_request_channel` and `host_admin_level` over M = 100 names (1000 passes a round)
and L = 100,000 names, hand and Pruv timed in alternating rounds. Node 22.6+ (type stripping) runs the judge.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | chan M | 0.992 (0.955-1.012) | noise band (under median) |
| rs/rust | admin M | 0.769 (0.414-0.834) | at or under hand |
| rs/rust | chan L | 1.030 (0.961-1.046) | noise band (over median) |
| rs/rust | admin L | 0.998 (0.957-1.017) | noise band (under median) |
| rs/llvm | chan M | 0.837 (0.706-0.839) | at or under hand |
| rs/llvm | admin M | 2.355 (2.003-2.441) | over hand in every run |
| rs/llvm | chan L | 0.904 (0.836-0.921) | at or under hand |
| rs/llvm | admin L | 1.115 (1.034-1.206) | over hand in every run |
