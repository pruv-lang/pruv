# Firefox profiles INI benchmark

Ports `parseIni` (85–101) and the pure profile selection and ordering (106–121)
from `src/desktop/browser/import/detect.ts` at Lair commit `8bd72631`. The host
supplies the decoded text. Reading files, joining paths, and checking for
`logins.json` or `cookies.sqlite` are host responsibilities.

`firefox_profiles` returns a flat vector in groups of five: the start and end
of the path, the start and end of the display name, and the relative flag.
Offsets are UTF-8 bytes. Missing or empty names reuse the exact path span.
The scanner keeps four spans for the current section and flushes on a new
header and at EOF. It ranks each entry against the collected defaults once,
then emits stable buckets in ascending rank. Both implementations reuse the
ECMAScript `space_len` classifier from [resultfacts](../resultfacts/README.md)
([Pruv](../resultfacts/root.pruv), [Rust](../resultfacts/hand/resultfacts.rs)).
Trim walks inward from the two ends.

## Running

Use Python 3.9+, Node 20+, Rust, and an existing Rust Pruv compiler. Put Clang
from LLVM 22 on PATH for the LLVM lane, or set `CLANG`.

```sh
export PRUVC_RS=/path/to/pruvc
python3 bench/l3/firefoxini/run.py
python3 bench/l3/firefoxini/run.py --only hand
python3 bench/l3/firefoxini/run.py --only cases --smoke --lair-copy /path/to/lair
python3 bench/l3/firefoxini/run.py --only perf
```

The default run checks structure, compares hand and both compiler backends
with Node, and tests five mutants per lane. Other modes are `--only judge`
(pins and case generation) and `--only mutants` (baseline and mutants).
`--smoke` limits random cases to 100 and explicit timing to one round.
The judge reads the pinned commit from `~/Projects/lair` by default. A supplied
checkout must match all pinned lines. The harness validates every span and
prints the sliced strings as UTF-8 hex, with empty fields and input encoded
explicitly. Timing reports the median nanoseconds and allocations per call,
plus a checksum, for M (3 profiles, 1 install) and L (200 profiles, 5 installs).
It alternates hand-first and Pruv-first rounds.

## Representation and proof scope

Rust reads `u8` through a borrowed byte slice. Pruv keeps borrowed `str`, uses
`usize` cursors, and converts indexing expressions to `i64` for the string and
vector primitives. Individual Pruv string byte reads have type `i64`. Pruv
requires input below 400,000,000 UTF-8 bytes to establish vector growth bounds.
The Rust emission is checked for `Vec::with_capacity` at both reserve sites.
The LLVM bindings return `PruvOwned<i64>`; the harness borrows its slice
directly.
The verified contracts cover bounds and flags in the entry result, trimmed
edges, byte equality, profile name recognition, the first matching default
rank, and the exact values appended by a flush. The full parser equivalence
and stable output order are checked end to end by the Node oracle. The
harness checks UTF-8 character boundaries for the spans in every case.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 5.5-30.6 at run start (loaded: 3 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | M | 0.650 (0.645-0.834) | at or under hand |
| rs/rust | L | 0.595 (0.590-0.890) | at or under hand |
| rs/llvm | M | 0.627 (0.619-0.707) | at or under hand |
| rs/llvm | L | 0.588 (0.582-0.693) | at or under hand |
