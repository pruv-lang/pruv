# SVG viewBox sizing (LMAP-AHP)

`view_box(width, height, side) -> Size` fits a positive finite binary64 box to
a positive finite target side. It returns two binary64 raster dimensions.
`raster_side(value) -> f64` rounds to the nearest even side length, taking ties
upward and enforcing a minimum of 2. Both functions use O(1) time and space
with no allocation. File and Electron I/O, SVG rasterization, PNG encoding and
the 2048-to-1024 retry policy belong to the caller.

The area test evaluates `width * height * scale * scale` from left to right.
The capped branch recomputes `width * height` before dividing the area limit
and taking its square root. For ordinary production calls at 2048 or 1024,
the area limit is already respected in exact arithmetic. At 4096 the direct
sizing helper can reach the cap. Extreme finite inputs can make intermediate
products zero, infinite or NaN. Those IEEE results drive the same branches as
the oracle. A returned side can be infinite even though the inputs were finite.

The hand Rust baseline uses the native `f64::round` of the earlier browser
piece (LG-20). Its rounding agrees on nonnegative values, and the minimum
masks any different negative tie. The `< 2.0` branch passes a NaN through as
JavaScript `Math.max` does. Rust's native `f64::max` is safe for the width and
height selection because the sizing entry takes finite positive dimensions.

## Structure and proof obligations

| Function | Hand Rust | Pruv candidate |
| --- | --- | --- |
| `raster_side` | One `f64` argument and result, divide, native round, multiply, one minimum branch | Same signature and arithmetic order. `f64_round` is the JavaScript primitive specified by R-6z1-14. The contract proves the minimum for finite nonnegative inputs yielding a finite result, and fixes the result at the 1024 witness. |
| `view_box` | Three `f64` arguments, one by-value `Size`, scalar maximum, scale, one area branch and two raster calls in field order | Same source shape, with finite positive preconditions and exact width and height postconditions for a 1 × 1 input at side 1024. The flat `f64` entry result is covered by R-6z1-7c. |

The candidate preserves the hand module-level `f64` area constant. R-6t-3
permits only integer-width and `char` constants, so both full generated lanes
encounter the existing `type/const_type` restriction (LMAPAHH-G1). A minimal
reproducer is `const VIEW_PIXELS: f64 = 4194304.0;` with
`pub fn pixels() -> f64 { return VIEW_PIXELS; }`. The judge attempts both full
lanes, then takes the unchanged `raster_side` declaration into a separate
verified module when that constant restriction blocks the full module.

R-6z1-14 specifies a floor, subtraction, half comparison and signed-zero
handling in the generated rounding operation. This differs from the single
native rounding operation of hand Rust. The full sizing entry and the
rounding helper therefore have no shape-matched performance results here.

## Judge

```sh
LAIR_REPO=/path/to/lair python3 bench/l3/svgviewbox/run.py --oracle-only
python3 bench/l3/svgviewbox/run.py --lair-copy /path/to/pinned/lair/sources
```

The full judge uses release `pruvc-rs` and optimized `rustc`. `PRUVC_RS` can
select the release compiler. It exits 2 when a full generated lane is blocked
and separately reports any successful isolated helper lane. Its temporary
directory is removed on exit. The copy must hold the complete files at their
original `src/desktop/` paths. Both modes verify the complete blob SHA-256
before extracting only the relevant declarations. The originals are loaded
from Lair commit `1f721b8cbb1aa173a92073f4153a8ff3426b502e`.

| Oracle declaration | Full blob SHA-256 |
| --- | --- |
| `src/desktop/file-preview.ts:9–12,23–27` | `dab054e9aa16eaf2c134da914d0de638e8a594d96426ac4bd525d0de4d6348a1` |
| `src/desktop/svg-raster.ts:34–36` | `2694babfa1d0774062e4532a481d122efc39d23e4fc2512d51520f6a977bb8f5` |

The default xorshift32 seed `0x6f2c9a31` drives 20,000 generated cases for each
entry. The 39 fixed cases cover production sides, transposed and thin boxes,
half-rounding neighbors, the direct 4096 area cap and extreme binary64 inputs.
The binary test protocol preserves every input and output bit. JavaScript
compares both returned fields with `Object.is`, which distinguishes signed
zeros and considers NaN equal to NaN. The scalar helper has its own NaN and
infinity witnesses. The judge prints ordinary, direct-area and extreme result
counts, including how many have a nonfinite output.

| Oracle mutation | Fixed witness | Mutant → original `(width, height)` |
| --- | --- | --- |
| Swap output fields | `landscape-swap` | `(1152, 2048)` → `(2048, 1152)` |
| Omit the area cap | `direct-area-4096` | `(4096, 4096)` → `(2048, 2048)` |
| Floor the half-side | `half-tie` | `(2, 1024)` → `(4, 1024)` |
| Omit the minimum | `thin-minimum` | `(0, 1024)` → `(2, 1024)` |
