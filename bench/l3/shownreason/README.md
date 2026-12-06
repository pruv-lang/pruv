# Shown reason port

This ports the pure parts of `src/desktop/browser/shown-text.ts` at Lair commit
`8bd72631`: `openWaitMs` (58–64), `remoteSeen` (81), `shownText` (83–85),
`hiddenWhy` (87–97), `shownShortText` (98–103) and `tabListLine` (105–112).
The wait constants come from lines 22, 24, 47 and 49.

The host supplies elapsed time, surface, visibility, remote state, tab snapshots,
minimization status (including an exception flag), translated labels and already
joined permission kinds. Host polling, clocks, translation and state mutation
stay in Lair.

## Run from the repository root

Use Python 3.9+, Node 22.13+ (with `node:module.stripTypeScriptTypes`), rustc,
Clang and a proof-capable Rust Pruv compiler. Place the pinned file at
`/path/to/lair-copy/src/desktop/browser/shown-text.ts`. The copy can be a plain
directory. The judge compares each selected line to its pinned text and
executes the resulting TypeScript fragment with injected host functions.
Build outputs and caches use temporary directories under this benchmark.

```sh
export PRUVC_RS=/path/to/pruvc  # optional when pruvc-rs/target holds a build
python3 bench/l3/shownreason/run.py --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only judge --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only cases --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only mutants --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only perf --rounds 3
```

The default runs the judge and mutants on hand Rust, rs/rust and rs/llvm.
`--seed` and `--random` control the reproducible random cases. The judge
uses tab object identity for the source and the corresponding index for
the port. It injects synthetic display labels. For blocked IDs beyond
JavaScript's safe range, the fixture supplies a bigint to exercise the same
template interpolation over the full i64 domain. Cases compare UTF-8 bytes
for the entire rendered line. Mutants change the freshness boundary, closed
tab filtering, self exclusion and the permission separator.

## Result codes

| Entry | Value | Meaning |
|---|---:|---|
| `open_wait_ms` | 6000 | Remote request with elapsed time at most 7000 ms |
| | 2500 | Same-project tab is open and remotely shown or leased |
| | 800 | A tab is marked shown, including a closed tab |
| | 0 | No wait |
| `shown_code` | 0 | remoteShown |
| | 1 | windowShown |
| | 2 | windowHidden |
| | 3 | panelShown |
| | 4 | panelHidden |
| `hidden_why` | 0 | null |
| | 1 | closed |
| | 2 | other |
| | 3 | minimized |
| `shown_short_code` | 5 | panelHiddenClosed |
| | 6 | panelHiddenOther |
| | 7 | windowHiddenMinimized |
| | 8 | remoteShownShort |
| | 9 | windowShownShort |
| | 10 | windowHiddenShort |
| | 11 | panelShownShort |
| | 12 | panelHiddenShort |

## Structure and contracts

| Function | Hand Rust and Pruv shape |
|---|---|
| Four wait constants, `remote_seen` | Private functions over scalar values. No loops or allocation. |
| `open_wait_ms` | Five borrowed boolean slices, one equal-length check, two scans with a usize cursor and early returns. No copy or allocation. |
| `shown_code` | Scalar tests and calls to `remote_seen`. No loop or allocation. |
| `hidden_why` | Two borrowed boolean slices, one equal-length check, one scan with a usize cursor and self index. An index at or beyond the length excludes no tab. No copy or allocation. |
| `shown_short_code` | Same borrowed inputs and usize index as `hidden_why`, called once, followed by scalar code selection. |
| `tab_list_line` | Borrowed UTF-8 inputs and one owned output builder. Both reserve the same byte upper bound and append in place, including i64 formatting with no temporary String. |

The source structure comparison normalizes proof clauses, the corresponding
hand assertions and builtin syntax. The reserved byte count is usize in both
implementations. Pruv converts it to i64 at the capacity builtin and checks
the language's byte bound at the public entry. The bound covers alternative
fallback labels and optional suffixes.

| Gap | Effect |
|---|---|
| LGCF-E1 | Contracts cannot call loop functions. The short-code contract inlines the tab search predicate and pins all eight codes. The wait and reason contracts quantify the same scans as their bodies. |
| LG-25 digit model | `string_push_int` models digit count and class, without exact digit values. The line contract proves a nonempty minimum byte length and exact lengths for the specified absent-suffix cases. The judge compares the full text, including label selection, separators and formatted digits. |

## Performance smoke

The standalone perf step runs paired hand/Pruv lanes for each backend and
alternates lane order. It checks checksums and reports median wall time and
allocator calls per invocation. Open-wait inputs scan 64 tabs (M) or 8192
tabs (L) for a final local match. The reason input scans 64 tabs for a final
other-tab match. The line cell uses both suffixes and a negative blocked ID.
The timings are smoke measurements. They do not measure peak RSS or establish
a performance threshold.
