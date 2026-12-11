# Lock-screen frame size (LMAP-AIN)

Lair oracle: `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`,
`src/desktop/mac-lock-screen.ts:64–66`. SHA-256 of the complete file:
`716c88dec547dea4685daafc7d1f1aa38309556792648aea5584537574bac63b`.
The capture call at line 131 consumes both dimensions as `thumbnailSize`.
Display selection and Electron capture remain in the host.

The input domain is four nonnegative integer pixel counts up to
`i32::MAX`, all passed as `i64`. Clamp the two source dimensions to at
least two. A single binary64 scale, bounded by one and constrained by
both caps, fits the display proportionally. On each axis, multiply by
the scale, divide by two, floor, double, and clamp to at least two before
the integer conversion. The order matters: for a 44-pixel axis limited
to 30, binary64 multiplication lands below 30 and the result is 28.
The minimum takes precedence over a smaller cap.

The hand function uses two divisions, one shared scale and a named
two-field result within constant work and space. The release judge
compares both fields on fixed and generated data and checks evenness
and bounds against the original expression. The runner tests three
hand mutants for rounding, the unit scale cap, and independent scaling.

Run `python3 bench/l3/lockframesize/run.py --lair-copy /path/to/pinned/tree --show-entries`
with the release compiler available. Omit `--lair-copy` to use the Git
blob (`LAIR_REPO` or `~/Projects/lair`).

The range lemma and local assertions discharge the cast bounds and both
integer lower bounds without emitting proof code. The generated Rust body
uses the same float operations and by-value result as hand Rust. The
ordinary public entries retain the four judged-range checks. The LLVM
binding also marshals the named pair through a two-word output buffer, and
its raw float min/max emits comparisons and selects for NaN handling. These
shape differences gate timing.
