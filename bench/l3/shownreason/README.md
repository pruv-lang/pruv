# Shown reason port

This benchmark compares hand Rust and proof-checked Pruv against Lair
`fc7754176`. It executes the wait constants and ranges 61–67 and 81–126
of `src/desktop/browser/shown-text.ts`, and the query/title/URL redaction
dependencies from lines 5–6, 23–43 and 58 of
`src/desktop/browser/net-redact.ts`. The judge checks the SHA-256 of each
whole Git blob before extracting its ranges.

The host keeps tab identity and per-tab membership, handles `noteSeen`, and
renders each returned label with its leading line feed. The compiled
transition decides whether to emit a label and what membership to retain.
Remote and local visibility clear membership. Replacement suppresses marking
after the first hidden notice, so a subsequent call can still emit.

The host resolves four separate display fields: redacted URL, title,
permission origin and blocked origin. The judge supplies raw synthetic
values to the original factory and separate scripted field results to the
compiled formatter. It runs the original query handling with deterministic
provider registry and diagnostics functions. The mask runs before these
functions. The formatter chooses URL/title fallbacks after redaction, uses
trusted IDs, kinds and labels, and appends both optional suffixes in order.
Provider registry lookup, diagnostics rules and query parsing are host
dependencies outside the measured formatter.

## Run from the repository root

Use Python 3.9+, Node 22.13+ (with `node:module.stripTypeScriptTypes`), rustc,
Clang and a release Rust Pruv compiler. Put the two pinned source files at
their Git paths under an external `--lair-copy` directory.

```sh
export PRUVC_RS=/path/to/pruvc  # optional when pruvc-rs/target holds a build
python3 bench/l3/shownreason/run.py --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only judge --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only cases --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only mutants --lair-copy /path/to/lair-copy
python3 bench/l3/shownreason/run.py --only perf --rounds 5
```

The default runs fixed fixtures, 20,000 seeded fixtures and named mutants on
hand Rust, rs/rust and rs/llvm. `--seed` and `--random` control reproducibility.
Each seeded fixture emits five comparisons, including a multi-event notice
trace. Byte comparisons include empty notices, leading line feeds, Unicode,
trailing fragments, and both suffixes. Legacy wait, reason, short-label,
ownership, string and i64 edges remain covered. The oracle uses bigint for
blocked IDs outside the JavaScript safe integer range, exercising the same
template interpolation.

## Result shapes and contracts

| Function | Hand Rust and Pruv shape |
|---|---|
| Four wait constants, `remote_seen` | Private scalar functions with no loop or allocation. |
| `open_wait_ms` | Five borrowed boolean slices, one equal-length contract, two scans with a usize cursor and early returns. |
| `shown_notice` | Scalar inputs and a surface enum. Returns a record with an optional label enum and the next membership. |
| `hidden_why` | Two borrowed boolean slices, one equal-length contract and one scan with a usize cursor. An index at or beyond the length excludes no tab. |
| `shown_short_code` | The same borrowed inputs and usize index; calls `hidden_why` once and selects a short code. |
| `tab_list_line` | Borrowed UTF-8 inputs, one owned output builder and in-place i64 formatting. Both reserve the same byte upper bound. |

Wait values are 6000 for a fresh remote request, 2500 for an eligible same
project tab, 800 if any tab is shown and 0 otherwise. Hidden-reason codes 0–3
mean none, closed, other and minimized. Short codes 5–12 mean panel hidden
closed, panel hidden other, window hidden minimized, remote shown, window
shown, window hidden, panel shown and panel hidden.

Structure verification normalizes proof clauses, corresponding hand
assertions, Rust metadata on the surface enum, and builtin syntax.
`shown_notice` proves the exact optional label and next membership.
String capacity is usize in both implementations; the Pruv entry proves
the capacity builtin's byte limit. The existing short-code contract uses
the tab search predicate directly because contracts cannot call loop
functions (LGCF-E1). The existing integer formatter contract proves byte
length bounds; exact digits are compared by the judge (LG-25 digit model).

## Performance smoke

The standalone perf step alternates the two lane orders for each backend
over at least five rounds. It checks checksums and reports median wall time,
allocations per invocation, incremental peak heap, and per-process max RSS.
The wait cell scans 64 or 8192 tabs to a final local match, the reason cell
scans 64 tabs to a final other-tab match, the transition cell measures five
notice paths per invocation, and the formatter cell uses both suffixes.
Each lane runs in a separate process for the max RSS sample.
