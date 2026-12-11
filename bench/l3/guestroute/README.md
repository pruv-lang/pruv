# LMAP-CL / XY / ADT: guest event route

Port of Lair `src/desktop/guest-events.ts` (commit `fc7754176`, the whole file, 44 lines):

| Lair source | Port (`root.pruv`, same items in the same order in `hand/guestroute.rs`) |
|---|---|
| the handler's branches (l28-42) | `enum Route`, one variant per dep call, in handler order |
| `FORWARD_TO_WINDOW` (l6, 9 names) | `forward_to_window() -> Vec<String>` |
| `REMOTE_LIBRARY_EVENTS` (l8) = `REMOTE_LIBRARY_EVENT_CHANNELS` (`src/shared/ipc-channels.ts:410`, 4 names) | `remote_library_events() -> Vec<String>` |
| `CHROME_EVENTS` (l10) = the values of `CHROME_EVENT_CHANNELS` (`src/shared/browser-chrome.ts:23-29`, 5 names) | `chrome_events() -> Vec<String>` |
| `createGuestEventHandler` (l26), the routing decision | `guest_event_route(channel) -> Option<Route>`, `guest_event_permission_first(channel) -> bool` |

Output change since `dc75b4738` (Lair 3906938c4): the five chrome tab view events are handed on as remote events, the
same way as the remote library events (`RemoteLibraryEvent`, one branch, l41).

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
| table fns | `-> Vec<String>`, one push per name | `-> Vec<String> ! alloc` | 0 |

Constants are fns (`pub const` is not exported, LMAPAL-G2). No `HashSet` (LMAPBB-G1), no per-element text fn
(STRCOPY-F1). The table fns return owned `String`s (a `&'static str` from a table element is refused, GAPS
LMAPPLAN136-G2).

Contracts: the table lengths (9 / 4 / 5), the name length of each lookup set (chrome: 25..29), the channel length of
each single-name route (`result == Some(Route::Attention) ==> len(channel) == 14`, and so on for the other four),
`len(channel) < 10 ==> result == None`, and permission-first `=> len == 17`. Which name gives which route is not stated
(`string_eq` is not usable in contracts, LMAPBZ-C1); the judge covers it.

Known differences: none. The TS compares whole strings, the port compares UTF-8 bytes; the case texts are valid Unicode.

## Judge (LMAP-O form)

`run.py` builds `work/lair/` from the Lair checkout (`$LAIR_REPO`, or `--lair-copy DIR`):

- `src/desktop/guest-events.ts`: the whole file asserted by sha256. Two rewrites: the import specifiers on lines 3 and
  4 (`browser-chrome`, `ipc-channels`) get the `.ts` extension Node ESM needs. One appended line exports the three sets.
- `src/shared/ipc-channels.ts` line 410 and `src/shared/browser-chrome.ts` lines 23-29 only, each asserted by line
  number and sha256 (the rest of those files is not needed by the judge).

`judge.mjs` drives the Lair closure and a rebuilt host (the deps calls of l28-42 driven by the hand and the Pruv route)
with fake deps that log their calls, on the same channel and argument list, and `run.py` compares the logs; the
permission flag is compared with whether the Lair closure called `permissionChanged`. The three table fns are compared with `[...FORWARD_TO_WINDOW]`,
`[...REMOTE_LIBRARY_EVENTS]` and `[...CHROME_EVENTS]` in order.

Cases: every routed name (27) and 30 other channels (prefix-only `remote:` / `lair:`, empty, cross-prefix names, NUL,
non-ASCII) with all 14 argument lists, 6 near misses per routed name, and `--random` (default 4000) random names.
Fixed cases: every routed name with each of U+0000-U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF appended and
prepended, those characters alone and the empty channel (a lone surrogate cannot be a Rust `str`: host side); the five
chrome names alone and with a space after / before, `lair:browser-chrome-` and `lair:browser-chrome`, and the older
routed names alone. 7035 cases at seed 1 (4960 generated, 2075 fixed), 0 differences on rs/rust and rs/llvm.

Mutants: an order change between branches is not one of them, because the branch name sets are disjoint and every
order gives the same output.

## Run

```
python3 bench/l3/guestroute/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf smoke
python3 bench/l3/guestroute/run.py --only cases    # or mutants / perf
python3 bench/l3/guestroute/run.py --lair-copy DIR # DIR holds src/desktop/guest-events.ts and
                                                   # src/shared/ipc-channels.ts and browser-chrome.ts at fc7754176
```

Node 22.6+ (type stripping) runs the judge.

## Perf smoke (PC Linux, main cb39044a, 2026-12-11)

`run.py --only perf --rounds 11`, ratio = Pruv / hand, two runs after the re-pin; "before" is the `dc75b4738` port on the
same lane. `guest_event_route` over M = 100 channels (2000 passes a round) and L = 100,000 channels. No lane allocates in
a timed round; peak heap and max RSS are equal in every cell.

| cell | rs/rust | rs/llvm | before rs/rust / rs/llvm |
|---|---|---|---|
| M | 0.707 / 0.702 | 0.830 / 0.854 | 0.638 / 1.048 |
| L | 0.964 / 0.957 | 1.022 / 1.048 | 0.953 / 1.039 |

One cell is over 1.0: rs/llvm L (GAPS LMAPADT-P1, not profiled).
