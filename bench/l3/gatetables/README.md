# LMAP-CH / LMAP-XX: remote gate tables

Port of the remote gate tables in Lair (commit `dc75b4738`):

| Lair source | Port (`root.pruv`, same items in `hand/gatetables.rs`) |
|---|---|
| `src/shared/remote-channels.ts:6` `REMOTE_APP_COMMAND_REPLY` | `remote_app_command_reply()` |
| `REMOTE_REQUEST_CHANNELS` (:9-49, 39 names) | `remote_request_channel_count() -> usize`, `remote_request_channel_at(i)`, `is_remote_request_channel(name)` (= `includes`) |
| `DOOR_ACTIONS` (:54-62, 7 names) | `door_action_count() -> usize`, `door_action_at(i)`, `is_door_action(name)` (= `includes`) |
| `src/shared/host-admin.ts:3-28` `HOST_ADMIN_ACTIONS` (22 keys) | `host_admin_level(action) -> Option<AdminLevel>`: `None` not an own key, else `View` / `Change` |

Constants are fns (`pub const` is not exported, LMAPAL-G2). Each table is one fixed `[str; N]` local and the lookups
compare the name against the entries directly in one loop (STRCOPY-F1): no HashSet / HashMap, no per-element text fn.
`host_admin_level` returns `None` for inherited Object keys (`toString`, `__proto__`, `constructor`, `hasOwnProperty`,
...), as the callers use `hasOwnProperty` / `Object.hasOwn` (`src/host/request-gate.ts:203`,
`src/host/remote-channels/host-admin.ts:64`, `src/desktop/guest-mode.ts:1214`).

Not ported: the other changes of `request-gate.ts` since the earlier pin (the two theme channels in
`REMOTE_CHANNEL_GROUPS`, the full-permission kind list) are host gate tables / host refusals. `OidcSetInput`
(`host-admin.ts:31-38`) is a type only.

## Shape

| item | hand | Pruv | difference |
|---|---|---|---|
| level | `enum AdminLevel { View, Change }`, `Option<AdminLevel>` | same | 0 |
| level tables | `views: [&str; 5]` loop, then `changes: [&str; 17]` loop | `[str; 5]` / `[str; 17]`, same loops | 0 |
| name lists | one `[&str; N]` local, one `while` with a `usize` index | same | 0 |
| counts | `-> usize` | same | 0 |
| `_at(i: usize)` | `-> String` (`String::from(table[i])`) | `-> String ! alloc requires i < N` | 0 |

Two workarounds are in both hand and Pruv:

- A fixed array of a unit enum (`[AdminLevel; 22]`) is refused (GAPS LMAPPLAN136-G1), so there is one key table per level.
- A `str` result taken from a table element (Rust `-> &'static str`) is refused (GAPS LMAPPLAN136-G2), so the `_at`
  fns return an owned `String`. On rs/llvm the result type is `PruvText` (K14G2-S1; the harness calls
  `.as_str().to_string()`).

Contracts: the reply length, both counts and the index bounds of the `_at` fns. The level range needs no contract (the
enum is the range). Table membership is not stated in a contract (`string_eq` is not usable in contracts, LMAPBZ-C1);
the judge covers it.

## Pieces the judge runs

`run.py` builds `work/lair/` from the Lair checkout (`$LAIR_REPO`, or `--lair-copy DIR`) and asserts each piece:

- `remote-channels.ts`: `src/shared/remote-channels.ts` whole (64 lines, sha256 `0cee26a236ac97f1`)
- `host-admin.ts`: `src/shared/host-admin.ts` whole (39 lines, sha256 `559942c883d36735`)
- `gate.ts`: `src/host/request-gate.ts` line 98 (`kindOfAction`) and line 203 (the `remote:host-admin` entry), read
  from the pinned file and asserted by line number and sha256 prefix, inside a one-entry table, with an import of
  `host-admin.ts`

`judge.mjs` answers each case from those files (`includes` for the lists; `hasOwnProperty` and `Object.hasOwn` must
agree, the gate line must say `view` exactly for a view action, and the port's two key tables must be exactly the own
keys of `HOST_ADMIN_ACTIONS` with their levels).

## Run

```
python3 bench/l3/gatetables/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 bench/l3/gatetables/run.py --only cases    # or mutants / perf
python3 bench/l3/gatetables/run.py --lair-copy DIR # DIR holds src/shared/remote-channels.ts, src/shared/host-admin.ts,
                                                   # src/host/request-gate.ts at dc75b4738 (lanes without the Lair repo)
```

Cases: every table entry against all three lookups, one-byte-off near misses (changed, dropped, added), prefix-only,
case changes, trailing space / NUL, empty, inherited Object keys, cross-table names, and `--random` (default 4000)
random names. Fixed cases: every table name with each of U+0000-U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF
appended and prepended, those characters alone, the empty name, and near misses of the two theme channels added at
this pin (a lone surrogate cannot be a Rust `str`: host side). Perf cells: `is_remote_request_channel` and `host_admin_level` over M = 100 names (1000 passes a round)
and L = 100,000 names, hand and Pruv timed in alternating rounds. Node 22.6+ (type stripping) runs the judge.


## Perf smoke (PC Linux, compiler of main 83fa3ba)

`run.py --only perf --rounds 15`, 3 runs; ratio = Pruv / hand, median (min-max) of the per-run ratios. No lane
allocates in a timed round and peak heap is equal in every cell.

| back end | cell | ratio |
|---|---|---|
| rs/rust | chan M | 1.384 (1.249-1.415) |
| rs/rust | admin M | 0.582 (0.581-0.618) |
| rs/rust | chan L | 1.117 (1.096-1.167) |
| rs/rust | admin L | 0.932 (0.918-0.963) |
| rs/llvm | chan M | 1.072 (1.036-1.140) |
| rs/llvm | admin M | 2.137 (2.105-2.138) |
| rs/llvm | chan L | 1.013 (1.000-1.042) |
| rs/llvm | admin L | 1.128 (1.127-1.147) |

`admin M` on rs/llvm: rustc folds the string compares over both key tables into one length jump table with constant
operands; the LLVM back end keeps one compare-chain length dispatch per loop and loads the literal bytes from memory.
