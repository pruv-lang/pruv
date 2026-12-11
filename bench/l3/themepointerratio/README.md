# Theme pointer ratio (LMAP-AJC)

The Lair scene pointer handler normalizes each coordinate against its own
viewport side. The pure leaf accepts finite binary64 operands. DOM extents in
the judge are integral, including defensive zero and negative extents. A
nonpositive extent returns positive zero. A positive extent divides once and
bounds the result to [0, 1]. A zero result always has a clear sign bit, matching
the pinned JavaScript even when the coordinate or rounded quotient is negative
zero. The leaf takes constant time and space with no allocation.

The host owns throttling, timestamp state, viewport reads, event registration
and frame messaging. The judge runs the pinned adapter with fake events and a
recording frame, then compares exact result bits for the extracted scalar
function, independent Rust, and verified release Rust and LLVM.

Run from the Pruv repository root:

```sh
python3 -B bench/l3/themepointerratio/run.py --lair /path/to/lair --show-entries
```

Use `--lair-copy` with a source tree containing the exact pinned blob. Both
source modes check SHA-256 before evaluation. The judge requires Node with
TypeScript (`GROK_TS_TRANSPILER` can name an installation), a release Pruv
compiler, rustc and clang. Use `--trust-callers` to inspect the vetted scalar
boundary, and only use `--bench` after reviewing both generated entry shapes.
