# Right panel width clamp (LMAP-AHB)

The Lair source is `src/renderer/right-split.ts` at
`bdec96293d22c7dbe69f647d5186e995d2643cc8`. Both Git and `--lair-copy` require
SHA-256 `190f5af8d32282d328bfda87f9883cd5f5c877d32e3196cd6faaa25a37e9eef2`
of the entire source before extracting the three constants and original
`clampWidth` declaration.

## Boundary and contracts

The Pruv function ports lines 72–73. Lines 69–71 depend on the DOM, cached
ResizeObserver measurements and current window width. The host already owns
those values and resolves the workspace area before calling the port. Drag
events, ARIA updates, setting the width and persistence likewise remain host
operations. The judge gives the original function a stub workspace rectangle,
cached width and fallback window width with the same fixture area. It runs both
the cached and live layout branches.

The independent Rust function and Pruv take two scalar binary64 arguments
and return one binary64. The domain is finite requested width, including
negative widths, and finite nonnegative workspace area. The value
`Number.MAX_SAFE_INTEGER` used by `panelWidthBounds` is within this domain.
There are no intentional differences inside the domain. The proof establishes
a lower bound of 320, the upper bound from the two ceilings, and equality to
320 for requests below 320.

Each function computes `floor(area * 0.7)`, subtracts the 360px center
reserve, selects the lower ceiling, and raises that ceiling to 320 when
necessary. It rounds the request, caps it and applies the lower bound. The
center-reserve ceiling can be fractional. The private hand rounding helper
uses floor, a half-or-higher test and a signed-zero fixup. This matches the
operations behind the Pruv JS rounding builtin (SPEC R-6z1-14). The finite
domain and final positive lower bound make signed-zero selection by min/max
unobservable in the result. The LLVM backend uses the specified compare and
select lowering of min/max, including their NaN rules (R-6z1-5).

Neither function traverses data, owns a buffer, copies a slice, or allocates.
The entries take scalar values with constant time and constant auxiliary
storage.

## Judge

Use a release Pruv compiler with verification on and a Node and LLVM
toolchain. Run from the Pruv root:

```sh
python3 bench/l3/rightpanelclamp/run.py
python3 bench/l3/rightpanelclamp/run.py --lair-copy /path/to/pinned/lair
```

Git mode uses `LAIR_REPO` or `~/Projects/lair`. Copy mode expects the source
at its repository-relative path. Set `PRUVC_RS` to override the release
compiler's path. `--oracle-only` runs the pinned JS comparison fixtures
without building the port.

The runner compares exact bit patterns across original JS, independent Rust,
verified generated Rust and verified LLVM. Hex transport is confined to the
judge and harness. There are 19 fixed witnesses and 20,000 xorshift32 pairs
with default seed `0x6b17ca4d`, covering ordinary CSS fractions, numbers
adjacent to ties and ceilings, maximum safe integers, and arbitrary finite
binary64 inputs. The three mutations use diagnostic builds with proofs
disabled to establish incorrect runtime results. Their directed witnesses
are `floor-ratio-cap`, `fractional-center-cap`, and `positive-half`.

## PC Linux smoke

After confirming matching shape in the emitted bodies, run with
`--bench 8 --shape-checked` on a quiet PC Linux slot. The LLVM link uses
`tests/llvm_lto.bench_link_args`. The smoke checks exact results from
verified `--trust-callers` builds before using them. Every lane's decoder
checks the finite geometry precondition before the timed region. The
measured batches reuse 2048 predecoded pairs each from the CSS mix,
half-tie and upper-cap-transition strata.

The runner alternates the order of the three numeric lanes and a separately
measured entry control. Control takes the same two arguments and returns one
scalar without applying the policy. Each lane uses a function pointer and
consumes every result. The runner reports elapsed time, allocations and
peak heap in the timed region, process max RSS, and individual samples.
