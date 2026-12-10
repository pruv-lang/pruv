# LMAP-CL / LMAP-XY: guest event route

Port of Lair `src/desktop/guest-events.ts` (commit `dc75b4738`, the whole file, 41 lines):

| Lair source | Port (`root.pruv`, same items in the same order in `hand/guestroute.rs`) |
|---|---|
| the handler's branches (l25-39) | `enum Route`, one variant per dep call, in handler order |
| `FORWARD_TO_WINDOW` (l5, 9 names) | `forward_to_window_count() -> usize`, `forward_to_window_at(i)` |
| `REMOTE_LIBRARY_EVENTS` (l7) = `REMOTE_LIBRARY_EVENT_CHANNELS` (`src/shared/ipc-channels.ts:397`, 4 names) | `remote_library_event_count() -> usize`, `remote_library_event_at(i)` |
| `createGuestEventHandler` (l23), the routing decision | `guest_event_route(channel) -> Option<Route>`, `guest_event_permission_first(channel) -> bool` |

`None` means no dep is called. `RemoteEvent` is `remote:hello`, `remote:permission`, `remote:devices-changed` and
`remote:restarting`; `ThemeChanged` is `remote:theme-changed`. `guest_event_permission_first` is true only for
`remote:permission` (the host calls `permissionChanged()` before handing the remote event on).

Only the decision is ported. The closure over host callbacks stays on the host: the host calls the deps from the route,
and the `args[0]` cast (`AttentionEvent`, app command call) and `Number(args[0]) || 0` stay there (no f64 in the port).
Caller for context: `src/desktop/remote-connect.ts:415` (every event a connected host sends).

## Shape

| item | hand | Pruv | difference |
|---|---|---|---|
| route | `enum Route` (8 variants), `Option<Route>` | same | 0 |
| single-name branches | `channel == ".."` in handler order | `string_eq`, same order | 0 |
| name sets | one `[&str; N]` local, one `while` with a `usize` index | same | 0 |
| counts | `-> usize` | same | 0 |
| `_at(i: usize)` | `-> String` (`String::from(table[i])`) | `-> String ! alloc requires i < N` | 0 |

Constants are fns (`pub const` is not exported, LMAPAL-G2). No `HashSet` (LMAPBB-G1), no per-element text fn
(STRCOPY-F1). One workaround is in both hand and Pruv: a `str` result taken from a table element (Rust
`-> &'static str`) is refused (GAPS LMAPPLAN136-G2), so the `_at` fns return an owned `String`. On rs/llvm that result
type is `PruvText` (K14G2-S1; the harness calls `.as_str().to_string()`).

Contracts: both counts, the `_at` index bounds and result lengths, the name length of each lookup set, the channel
length of each single-name route (`result == Some(Route::Attention) ==> len(channel) == 14`, and so on for the other
four), `len(channel) < 10 ==> result == None`, and permission-first `=> len == 17`. Which name gives which route is not
stated (`string_eq` is not usable in contracts, LMAPBZ-C1); the judge covers it.

Known differences: none. The TS compares whole strings, the port compares UTF-8 bytes; the case texts are valid Unicode.

## Judge (LMAP-O form)

`run.py` builds `work/lair/` from the Lair checkout (`$LAIR_REPO`, or `--lair-copy DIR`):

- `src/desktop/guest-events.ts`: the whole file asserted line by line (sha256 prefix of each line) and as a whole. One
  rewrite: line 3's import specifier `'../shared/ipc-channels'` gets the `.ts` extension Node ESM needs (the line is
  asserted before the rewrite). One appended line exports the two sets.
- `src/shared/ipc-channels.ts`: line 397 only, asserted by line number and sha256 prefix (the whole file imports
  modules the judge does not need).

`judge.mjs` drives the Lair closure and a rebuilt host (the deps calls of l25-39 driven by the hand and the Pruv route)
with fake deps that log their calls, on the same channel and argument list, and `run.py` compares the logs; the
permission flag is compared with whether the Lair closure called `permissionChanged`. The tables from the count / at fns
are compared with `[...FORWARD_TO_WINDOW]` / `[...REMOTE_LIBRARY_EVENTS]` in order.

Cases: every routed name (22) and 30 other channels (prefix-only `remote:` / `lair:`, empty, cross-prefix names, NUL,
non-ASCII) with all 14 argument lists, 6 near misses per routed name, and `--random` (default 4000) random names.
Fixed cases: every routed name with each of U+0000-U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF appended and
prepended, those characters alone and the empty channel (a lone surrogate cannot be a Rust `str`: host side).

Mutants: an order change between branches is not one of them, because the branch name sets are disjoint and every
order gives the same output.

## Run

```
python3 bench/l3/guestroute/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf smoke
python3 bench/l3/guestroute/run.py --only cases    # or mutants / perf
python3 bench/l3/guestroute/run.py --lair-copy DIR # DIR holds src/desktop/guest-events.ts and
                                                   # src/shared/ipc-channels.ts at dc75b4738
```

Node 22.6+ (type stripping) runs the judge.

## Perf smoke (PC Linux, compiler of main 83fa3ba)

`run.py --only perf --rounds 15`, 3 runs; ratio = Pruv / hand, median (min-max) of the per-run ratios.
`guest_event_route` over M = 100 channels (2000 passes a round) and L = 100,000 channels. No lane allocates in a timed
round and peak heap is equal in every cell.

| back end | M | L |
|---|---|---|
| rs/rust | 0.714 (0.706-0.719) | 0.956 (0.950-0.959) |
| rs/llvm | 0.738 (0.727-0.745) | 1.028 (1.024-1.035) |
