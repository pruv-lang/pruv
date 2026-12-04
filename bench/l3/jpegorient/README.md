# bench/l3/jpegorient — LMAP-AL: JPEG orientation and box shrink

Lair source: `/Users/spica4345/Projects/lair` at commit `657ef63e`, `src/documents/image-shrink.ts`. run.py extracts the
judged lines from that commit (`git show`, or `--lair-copy DIR` holding `src/documents/image-shrink.ts` on lanes without
the repo) and asserts each block occurs exactly once. The jpeg-js import, `QUALITY` and `shrinkJpeg` are not copied.

| Lair piece | Pruv (root.pruv) | hand Rust (hand/jpegorient.rs) |
|---|---|---|
| `IMAGE_LONG_SIDE` (l4) | `pub const IMAGE_LONG_SIDE` + `image_long_side()` (G2) | same |
| `isJpeg` (l9) | `is_jpeg(bytes: [u8]) -> bool` | same |
| `orientationFromTiff` (l14), its `u16` / `u32` closures | `orientation_from_tiff`, private `u16_at` / `u32_at(bytes, at, little: bool)` | same |
| `readOrientation` (l39) | `read_orientation(bytes: [u8]) -> i64` | same |
| `boxShrink` (l61) | `box_shrink(src: [u8], w, h, ow, oh) -> [u8] ! alloc` | `-> Vec<u8>` |
| `applyOrientation` (l96) | `apply_orientation(take pixels: [u8], w, h, o) -> [u8] ! alloc` + `oriented_width` / `oriented_height` (G1) | same |
| `shrinkJpeg` (l122) | not ported: jpeg-js decode / encode and the f64 scale size (LG-20) | — |

## Run

    python3 bench/l3/jpegorient/run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]

Output goes to `bench/l3/jpegorient/work/` (ignored). Needs Node 26 (imports .ts directly) and pruvc. On a PC lane:
`linuxrun.sh -- 'python3 bench/l3/jpegorient/run.py --lair-copy <dir>'`.

Cells: `C` constant, `J` isJpeg, `O` readOrientation over SOI + segment streams (fill bytes, RST / TEM / SOI markers,
APPn, XMP APP1, APP1 Exif with random TIFF headers, lying APP1 lengths 0..65535, every truncation of one good file, a
flipped byte, SOS / EOI), `T` orientationFromTiff with every `tiff` / `end` around one table and lying IFD offsets /
counts, II / MM / broken byte order, magic != 42, orientation 0..65535, `B` boxShrink (boundary sizes, upscale,
4032x3024 -> 2000x1500, 3000x2001, 2001x1, 1x2001, 65535x3), `A` applyOrientation (0-sized and 1-wide images, all 8
orientations, 2000x1500), `R` the integer forms against the TS float forms (Node only, BigInt).

## Exactness of the integer forms

- `Math.round(r / n)` -> `(2r + n) / (2n)` (i64 division) for integers 0 <= r < 2^52, n >= 1. r/n is either exactly a
  half-integer k + 1/2 or at least 1/(2n) away from every half-integer. k + 1/2 is an f64 (it is below 2^52), and
  correctly rounded division is monotone, so `fl(r/n)` lies on the same side of k + 1/2 as r/n: the error is at most
  (r/n) 2^-53 < 1/(2n). An exact half stays exact and `Math.round` takes it up, as does `(2r + n) / (2n)`. Here
  r <= 255 n and n <= 65535^2, so r < 2^40.
- `Math.floor(a * b / c)` -> `a * b / c` for 0 <= a <= c <= 65535, b <= 65535: a b < 2^32 is exact in f64, and the same
  argument (integer quotient q, the f64 quotient never reaches q + 1) gives the i64 quotient.
- `R` cells check both on boundary operands (k n + n/2 - 1 .. k n + n/2 + 1, n up to 2^32 - 1) and random ones:
  0 differences (4466 cells at the default seed).

## Structure (hand vs Pruv)

- Same functions, same `while` loops, same `if` chains, same early `return`s and `continue`s, same names
  (`e`, `write`, `read`, `to`, `from`). Byte loads: `load_le` / `load_be(_, at, 2|4)` vs `u16/u32::from_le/be_bytes`.
- Allocations: `box_shrink` 2 (`out`, `x_edges`), `apply_orientation` 1 (`out`), 0 for orientation 1, which hands the
  same buffer back (`return move pixels` / `return pixels`), as TS returns the same array. No `vec_reserve` in either
  (LG-29). The `Uint32Array` element move is a 4-byte `copy_range` / `copy_from_slice`.
- Only generated extras: the contract wrapper / `__pruv_body` split of pub fns with `requires`. The lemmas
  (`mul_mono`, `mul_step`, `pixel_in`, `edge`, `avg`) and their calls are proof-only and erased. Structure diff = 0.

## Contracts

- `is_jpeg`: exactly the TS test. `u16_at`: 0..=65535 and the le / be byte formula. `u32_at`: 0..=2^32-1.
- `orientation_from_tiff`: result in 1..=8; 1 when `tiff + 8 > end`; 1 for a byte order other than II / MM.
- `read_orientation`: result in 1..=8; 1 below 6 bytes. All reads are proven inside `bytes` and below the clamped
  segment end.
- `box_shrink`: sizes 1..=65535, `len(src) == w h 4`; result length `ow oh 4`; every read proven inside `src`, every
  average proven to be a byte (so the `Uint8ClampedArray` clamp is never hit).
- `apply_orientation`: sizes 0..=65535, orientation 1..=8, `len(pixels) == w h 4`; result length `w h 4`; every source
  and destination pixel proven inside.

## TS behaviour split

- Intent: the 1..=8 orientation range (anything else is 1); stop at SOS / EOI; skip fill bytes, SOI, TEM, RST; a length
  below 2 ends the scan; the Exif segment end clamps to the file end; reads never pass the segment end; area average
  with at least one source pixel per output pixel; alpha 255.
- Accident (kept, invisible in the outputs): float `Math.round` / `Math.floor` (exact, above); `>>> 0` (an i64 in
  0..2^32); the `Uint8ClampedArray` clamp (never hit, proven); the first 0x0112 tag wins even if its value is out of
  range.
- Bug: none found. The Pruv domain is narrower than the TS one only where TS callers never go: `apply_orientation`
  requires orientation 1..=8 (TS treats 9+ as 8; `readOrientation` never yields it) and `len(pixels) == w h 4`.
- Known differences: none (0 unexplained differences on both back ends), so no spec judge column beyond the `R` cells.

## Results (seed 1, default --random 3000)

- rs/rust: 6819 cases (C 1, J 311, O 3115, T 1696, B 858, A 838), 0 unexplained differences.
- rs/llvm: 5981 cases (all but A), 0 unexplained differences. A waits (G3).
- Mutants (14, rs/rust): 11 detected by cases, 3 rejected by the verifier (`orient_no_clamp` index_oob,
  `shrink_edge_min0` invariant_entry, `apply_swap_ge6` call_requires). 0 survived.
- Perf (PC Linux lane 1, 20 cores, load ~2-7, median of 9 rounds, ratio Pruv / hand, allocations equal on every row):

| cell | M = 300k px | L = 12M px |
|---|---|---|
| shrink (to w/2 x h/2), rs/rust | 0.859 | 0.874 |
| shrink, rs/llvm | 0.860 | 0.846 |
| orient1 (move through) | 0.995 | 1.007 |
| orient2..4 | 0.899 - 0.946 | 0.941 - 0.957 |
| orient5..8 (transpose) | 0.897 - 1.018 | 1.045 - 1.064 |

  orient5..8 at L reran with 15 rounds and with the Pruv lane timed first (`PRUV_FIRST=1`): still 1.03 - 1.07, so the
  lane order does not explain it. The generated loop matches hand line for line (unchecked `copy_from_slice` vs hand's
  checked one); root cause not found in this bundle (PERF-AL-1, carried).

## Gaps

| id | gap | here |
|---|---|---|
| G1 | A `{data, width, height}` result is one `[u8]` entry plus width / height entries (LMAPAH-G1 / LG-11 family). | `oriented_width` / `oriented_height` |
| G2 | A `pub const` is not a host-visible item of the generated Rust (`pruv_const_..._IMAGE_LONG_SIDE`, private). | `image_long_side()` in both |
| G3 | rs/llvm: `codegen/unsupported_type` "crate::apply_orientation has a take array parameter, which needs the Rust backend". The `[u8]` result of `box_shrink` runs on rs/llvm. | run.py checks the exact error, builds root.pruv minus `apply_orientation`, A cells wait |
| LG-20 | `shrinkJpeg`: jpeg-js and the f64 scale size. | not ported |
