# LMAP-CL: guest event route

Port of Lair `src/desktop/guest-events.ts` (commit `cabeafa5`, the whole file, 37 lines):

| Lair source | Port (`root.pruv`, same fns in the same order in `hand/guestroute.rs`) |
|---|---|
| `FORWARD_TO_WINDOW` (l4, 9 names) | `forward_to_window_count()`, `forward_to_window_at(i)` |
| `REMOTE_LIBRARY_EVENTS` (l6, 3 names) | `remote_library_event_count()`, `remote_library_event_at(i)` |
| `createGuestEventHandler` (l20), the routing decision | `guest_event_route(channel) -> i64`, `guest_event_permission_first(channel) -> bool` |

Route codes: 0 drop, 1 attention, 2 attention count, 3 speech status, 4 app command, 5 remote event (`remote:hello`,
`remote:permission`, `remote:devices-changed`, `remote:restarting`), 6 remote library event, 7 forward to window.
`guest_event_permission_first` is true only for `remote:permission` (the host calls `permissionChanged()` before handing
the remote event on).

Only the decision is ported. The closure over host callbacks stays on the host: the host calls the deps from the route
code, and the `args[0]` cast (`AttentionEvent`, app command call) and `Number(args[0]) || 0` stay there (no f64 in the
port). Caller for context: `src/desktop/remote-connect.ts:401` (every event a connected host sends).

Each constant name set is one fixed `[str; N]` table whose entries are compared directly against the channel
(STRCOPY-F1), the same in hand and Pruv: no `HashSet` (LMAPBB-G1), no per-element text fn. Constants are fns
(`pub const` is not exported, LMAPAL-G2).

Contracts: both counts, the `_at` index bounds and result lengths, the route range 0..7, the channel length of each
single-name code (1 = 14, 2 = 22, 3 = 20, 4 = 16 bytes), `len < 10 => 0`, and permission-first `=> len == 17`. Which name
gives which code is not stated (`string_eq` is not usable in contracts, LMAPBZ-C1); the judge covers it. Four of the
fourteen mutants are refused by these contracts.

Known differences: none. The TS compares whole strings, the port compares UTF-8 bytes; the case texts are valid Unicode.

## Judge (LMAP-O form)

`run.py` builds `work/lair/lair.ts` from the Lair checkout (or `--lair-copy DIR`): the whole file asserted line by line
(sha256 prefix of each line) and as a whole, plus one appended line exporting the two sets. Its only import is
`import type`, which type stripping drops. `judge.mjs` drives the Lair closure and a rebuilt host (the deps calls of
l22-35 driven by the hand and the Pruv route code) with fake deps that log their calls, on the same channel and
argument list, and `run.py` compares the logs; the permission flag is compared with whether the Lair closure called
`permissionChanged`. The tables from the count / at fns are compared with `[...FORWARD_TO_WINDOW]` /
`[...REMOTE_LIBRARY_EVENTS]` in order.

Cases: every routed name and 25 other channels (prefix-only `remote:` / `lair:`, empty, cross-prefix names, NUL,
non-ASCII) with all 14 argument lists, 6 near misses per routed name (byte changed / dropped / added, case, space,
prefix, suffix), and `--random` (default 4000) random names: 4750 cases.

## Run

```
python3 bench/l3/guestroute/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf smoke
python3 bench/l3/guestroute/run.py --only cases    # or mutants / perf
python3 bench/l3/guestroute/run.py --lair-copy DIR # DIR holds src/desktop/guest-events.ts at cabeafa5
```

Node 22.6+ (type stripping) runs the judge.

## Results (2026-12-04)

Mac and PC Linux lane (linuxrun.sh, pruvc-rs built from this tree): 4750 cases on rs/rust and rs/llvm, 0 unexplained
differences, tables same; 14 mutants: 10 detected, 4 refused by contracts (ensures), 0 survived.

Perf is a smoke run only, counted in REMEAS-2. `guest_event_route` over M = 100 channels (2000 passes a round) and
L = 100,000 channels, hand and Pruv in alternating rounds, 7 rounds, PC Linux lane, 0 allocations in both lanes:

| back end | M | L |
|---|---|---|
| rs/rust | 0.660 | 0.939 |
| rs/llvm | 1.129 | 1.016 |

No cell is at 1.5x or more, so no cause was chased: smoke only, counted in REMEAS-2.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | route cell=L | 0.984 (0.964-1.052) | noise band (under median) |
| rs/rust | route cell=M | 0.676 (0.665-0.681) | at or under hand |
| rs/llvm | route cell=L | 0.991 (0.988-1.014) | noise band (under median) |
| rs/llvm | route cell=M | 0.669 (0.665-0.679) | at or under hand |
