# bench/l3/pngraw — LMAP-CO: PNG raw rows and chunks

Lair source: `/Users/spica4345/Projects/lair` at commit `f5eacd9d`, `src/documents/png.ts` (68 lines). run.py takes the
file from that commit (`git show`, or `--lair-copy DIR` holding `src/documents/png.ts` on lanes without the repo),
checks its sha256, and adds one `export { chunk };` line. `deflateSync`, the PNG signature and the final
`Buffer.concat` stay on the host.

| Lair piece | Pruv (root.pruv) | hand Rust (hand/pngraw.rs) |
|---|---|---|
| `encodePng` null check + `Math.ceil(Math.sqrt(w * h / max))` (l20-24) | `png_step(width, height, kind, max_pixels) -> i64` (0 = null) | same |
| `encodePng` pixel loop + 1-bit inversion (l25-56) | `png_raw(width, height, kind, data: [u8], step) -> [u8] ! alloc` | `-> Vec<u8>` |
| `encodePng` header (l57-61) | `png_ihdr(out_w, out_h, kind) -> [u8] ! alloc` (13 bytes) | `-> Vec<u8>` |
| `chunk` (l8) + node:zlib `crc32` | `png_chunk(tag: str, body: [u8]) -> [u8] ! alloc`, private `crc_table() -> [i64; 256]` | `&str`, `&[u8]`, `[i64; 256]` |
| alpha mix `Math.round(d * alpha + 255 * (1 - alpha))` | private `mix(d, a)` | same |
| `deflateSync(raw, { level: 1 })`, signature, concat (l62-67) | host | host |

## Run

    python3 bench/l3/pngraw/run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]

Output goes to `bench/l3/pngraw/work/` (ignored). Needs Node 26 (imports .ts directly) and pruvc (`PRUVC_RS`). On a PC
lane: `linuxrun.sh -- 'python3 bench/l3/pngraw/run.py --lair-copy <dir>'`.

The judge rebuilds the whole PNG per lane: the harness prints each lane's step, `png_chunk("IHDR", png_ihdr(..))`,
`png_raw(..)` and `png_chunk("IEND", [])`; Node deflates that lane's raw rows (level 1); the same lane's `png_chunk`
makes the IDAT chunk; run.py concatenates signature + 3 chunks and compares with the bytes of Lair's `encodePng`.

Cells: `P` encodePng (sides 1..64 around the 1-bit byte padding, kinds 1..3, `max` = 25M, n, n - 1, n / 4, n / 9, 1,
zero / 255 / random fills, alpha 0 / 255, 1-bit images with exactly half the sampled bits set and one off, null cases:
sizes <= 0, kind 0 / 4 / 7 / -1, thinning below one pixel; random sizes 1..40), `S` big sizes up to 2^24 x 2^24 with
`max` 1 .. 2^48 and no data (IHDR chunk or null), `K` chunk (5 tags x body sizes 0..65536, 300 random tags / bodies),
`R` the integer forms against the TS float forms (Node only).

## Exactness of the integer forms

- Step: `Math.ceil(Math.sqrt(n / m))` (n = w h > m >= 1) -> the smallest s with s s m >= n, found by a binary search
  on [1, 2^24] for s s >= t = ceil(n / m) (s s >= t iff s s m >= n). For n < 2^51 they agree: let s be the smallest,
  so (s-1)^2 < n/m <= s^2. n/m is a rational with denominator m, so if n/m < s^2 it is at most s^2 - 1/m, and if
  n/m > (s-1)^2 it is at least (s-1)^2 + 1/m. The f64 quotient errs by at most (n/m) 2^-53 < 2^-2 / m, so it stays in
  ((s-1)^2, s^2] (an exact s^2 stays exact: n = s^2 m is divided exactly). `sqrt` is correctly rounded and monotone,
  and s, s - 1 are exact, so the f64 root lies in (s-1, s] and `ceil` gives s. Here n <= 2^48.
  `R` step cells: 20766 (boundaries s s m - 1 .. s s m + 1 and (s-1)^2 m .. + 1 for s up to 2^24 - 1, m up to 2^40,
  and 20000 random), 0 differences.
- Alpha: `Math.round(d (a/255) + 255 (1 - a/255))` -> `(2 (d a + 255 (255 - a)) + 255) / 510`. The exact value is
  N / 255 (N = d a + 255 (255 - a)), never a half (255 is odd), so the integer form is its rounding; the f64 form
  could differ only within a tiny error of a half. All 65536 (d, a) pairs judged: 0 differences.
- `white < outW * outH / 2` -> `white * 2 < out_w * out_h` (exact on integers).

## Structure (hand vs Pruv)

- Same functions, same `while` loops (kind branch hoisted outside the pixel loops: three loop nests and one inversion
  nest), same early returns, same names (`step`, `t`, `lo`, `hi`, `mid`, `row_bytes`, `bit_row`, `white`, `sy`, `sx`,
  `at`, `from`, `iy`, `ix`, `to`, `c`, `l3`).
- Allocations: `png_raw` 1 (`alloc` / `vec![0u8; n]`; the zero fill is the filter byte), `png_ihdr` 1, `png_chunk` 1
  (`arr_reserve(n + 12)` + `arr_push` / `arr_append` = `reserve_exact` + `extend_from_slice`, no temporary concat for
  the CRC). The CRC table is a fixed array returned from a fn in both (`[i64; 256]`, no allocation).
- Byte writes: `store_be(_, 0|4, v, 4)` vs `copy_from_slice(&(v as u32).to_be_bytes())`.
- Only generated extras: the contract wrapper / `__pruv_body` split of pub fns with `requires`. The lemmas
  (`sample_in`, `cell_in`) and their calls are proof-only and erased. Structure diff = 0.

## Contracts

- `png_step`: requires w, h <= 2^24, 1 <= max <= 2^48. Ensures 0 for bad sizes / kinds; non-zero results are the
  smallest step (s s max >= w h, and (s-1)^2 max < w h when s > 1) with w / s, h / s >= 1; a 0 for a valid image
  only when w h > max (thinning below one pixel).
- `png_raw`: requires 1 <= w, h <= 2^24, w h <= 2^38, kind 1..3, step >= 1 with w / step, h / step >= 1, and the full
  data length per kind. Ensures the exact row-buffer length per kind; every read of `data` and write of the rows is
  proven in range, every mix proven to be a byte.
- `png_ihdr`: requires 0 <= out_w, out_h <= 2^32 - 1. Ensures 13 bytes, bit depth 8, color 0 / 2 by kind, the three
  trailing zeros.
- `png_chunk`: requires a 4-byte tag and a body below 2^32. Ensures length body + 12 and the 4 big-endian length bytes.

## TS behaviour split

- Intent: null for non-positive sizes, other kinds, or thinning below one pixel; thinning by an integer step so the
  output stays under `maxPixels`; 1-bit MSB first with byte-padded rows; RGBA over white paper; inversion of 1-bit
  images that are mostly black (image masks); PNG gray / RGB 8-bit, deflate level 1.
- Accident (kept, invisible in the outputs): f64 `Math.ceil(Math.sqrt(..))`, `Math.round` of the alpha mix and
  `outW * outH / 2` (exact, above); `>>> 0` on the CRC.
- Bug: none found.
- Known differences (KD, the Pruv domain is narrower where Lair's caller never goes):

| id | TS behaviour | port | caller |
|---|---|---|---|
| KD-1 | `data` shorter than the image: reads `undefined` -> 0 (kind 1, 2) or NaN -> 0 (kind 3). | `png_raw` requires the full length | pdf.js hands full data; `S` cells judge only the IHDR of such images |
| KD-2 | `maxPixels <= 0` or not an integer: step from the f64 formula (Infinity / NaN). | `png_step` requires 1 <= max <= 2^48 | pdf.ts:218 passes `imagePixels` = 25_000_000 |
| KD-3 | A tag that is not 4 latin1 bytes (`head.write` truncates / pads). | `png_chunk` requires `len(tag) == 4` | only `IHDR` / `IDAT` / `IEND` |
| KD-4 | sides above 2^24 or a body of 2^32 bytes and more (`writeUInt32BE` throws). | requires bounds | pdf.js images are far smaller |

## Results (seed 1, default --random 2000)

- rs/rust: 3901 cases (P 3178, S 362, K 361; 671 null), 0 unexplained differences. R: 20766 step cells + 65536 mix
  pairs, 0 differences.
- rs/llvm: 3901 cases, 0 unexplained differences (the `[u8]` results come back as `Vec<u8>`; no gap row).
- Mutants (14, rs/rust, `--random 600`): 8 detected by cases (invert_le 33, bit_lsb_first 353, mix_floor 146, rgb_swap
  311, rgba_alpha_ch2 293, crc_init0 / crc_no_final_xor / crc_skip_last 1913), 6 rejected by the verifier
  (step_gt invariant_preserved, step_floor_t / step_ge_max invariant_entry, kind_upto_4 / ihdr_gray_kind2 ensures,
  crc_from_len verify_unknown). 0 survived.
- Perf: smoke, loaded (PC Linux lane, 20 cores, load ~4, median of 9 rounds, ratio Pruv / hand, allocations equal on
  every row). Every cell below 1.5: smoke only, counted in REMEAS-n.

| cell | rs/rust M 64x64 | rs/rust L 1024x1024 | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| raw kind 1, step 1 | 1.344 | 1.002 | 0.437 | 0.915 |
| raw kind 1, step 3 | 1.016 | 0.959 | 0.724 | 1.004 |
| raw kind 2, step 1 | 0.549 | 0.559 | 0.473 | 0.584 |
| raw kind 2, step 3 | 0.485 | 0.631 | 0.537 | 0.609 |
| raw kind 3, step 1 | 0.953 | 0.925 | 0.945 | 0.921 |
| raw kind 3, step 3 | 0.912 | 0.918 | 0.926 | 0.918 |
| chunk, 1 MiB body | 0.988 (L only) | | 1.020 (L only) | |

  The kind 2 rows are faster in Pruv because the proven indexes are unchecked while hand's `raw[at as usize]` is
  checked. raw kind 1 step 1 M on rs/rust (1.344, 7 us) is the smallest cell; not investigated (smoke).

## Gaps

None new. The `pub const` gap (LMAPAL-G2) is avoided by keeping the CRC table in a fn.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.6-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | raw_k1_s1 n=64 | 1.327 (0.724-1.450) | noise band (over median) |
| rs/rust | raw_k1_s3 n=64 | 1.081 (1.069-1.110) | over hand in every run |
| rs/rust | raw_k2_s1 n=64 | 0.453 (0.452-0.455) | at or under hand |
| rs/rust | raw_k2_s3 n=64 | 0.474 (0.473-0.485) | at or under hand |
| rs/rust | raw_k3_s1 n=64 | 0.948 (0.946-0.948) | at or under hand |
| rs/rust | raw_k3_s3 n=64 | 0.928 (0.910-0.939) | at or under hand |
| rs/rust | raw_k1_s1 n=1024 | 1.008 (0.993-1.030) | noise band (over median) |
| rs/rust | raw_k1_s3 n=1024 | 0.988 (0.962-1.029) | noise band (under median) |
| rs/rust | raw_k2_s1 n=1024 | 0.572 (0.537-0.580) | at or under hand |
| rs/rust | raw_k2_s3 n=1024 | 0.616 (0.591-0.634) | at or under hand |
| rs/rust | raw_k3_s1 n=1024 | 0.936 (0.914-0.952) | at or under hand |
| rs/rust | raw_k3_s3 n=1024 | 0.938 (0.926-0.941) | at or under hand |
| rs/rust | chunk n=1048576 | 1.002 (0.972-1.018) | noise band (over median) |
| rs/llvm | raw_k1_s1 n=64 | 0.765 (0.733-0.841) | at or under hand |
| rs/llvm | raw_k1_s3 n=64 | 0.931 (0.913-0.946) | at or under hand |
| rs/llvm | raw_k2_s1 n=64 | 0.403 (0.393-0.546) | at or under hand |
| rs/llvm | raw_k2_s3 n=64 | 0.532 (0.462-0.561) | at or under hand |
| rs/llvm | raw_k3_s1 n=64 | 0.919 (0.919-0.920) | at or under hand |
| rs/llvm | raw_k3_s3 n=64 | 0.923 (0.918-0.929) | at or under hand |
| rs/llvm | raw_k1_s1 n=1024 | 0.931 (0.925-0.964) | at or under hand |
| rs/llvm | raw_k1_s3 n=1024 | 0.942 (0.924-0.970) | at or under hand |
| rs/llvm | raw_k2_s1 n=1024 | 0.572 (0.547-0.589) | at or under hand |
| rs/llvm | raw_k2_s3 n=1024 | 0.615 (0.543-0.658) | at or under hand |
| rs/llvm | raw_k3_s1 n=1024 | 0.930 (0.896-0.932) | at or under hand |
| rs/llvm | raw_k3_s3 n=1024 | 0.910 (0.906-0.925) | at or under hand |
| rs/llvm | chunk n=1048576 | 0.991 (0.973-1.016) | noise band (under median) |
