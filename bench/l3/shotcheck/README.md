# Shotcheck

A port of the PNG byte processing and capture input checks of Lair commit `8bd72631` to hand-written Rust and Pruv.

| Lair source | Port |
| --- | --- |
| `board-png.ts`: strip pixel budget; in-worker CRC, chunk, filter and PNG assembly | `strip_pixels`, `crc32`, `png_chunk`, `filter_strip`, `png_ihdr`, `png_file` |
| `board-png.ts`: DIP row count, bitmap check, final row count checks of the worker and the feed | `dip_rows`, `bitmap_rows`, `rows_complete` |
| `capture-overlay.ts`: PNG signature, accelerator, capture result and recording region | `png_signature`, `valid_accelerator`, `parse_shot`, `parse_region` |
| `contracts.ts`: original byte, side and pixel limits and the thumbnail byte limit | `board_image_max_bytes`, `board_image_max_side`, `board_image_max_pixels`, `board_thumb_max_bytes` |

Not ported: deflate, the worker and Electron.

## Running

Needs Node.js 22.13 or later, Python 3, Rust, Clang, and Z3 for Pruv verification. Set `PRUVC_RS` to a built compiler; otherwise `pruvc-rs` is built offline in release mode. The default run checks both `rs/rust` and `rs/llvm`.

```sh
python3 bench/l3/shotcheck/run.py
python3 bench/l3/shotcheck/run.py --lair-copy /path/to/pinned/lair --seed 1 --random 600 --bench 2
```

`--lair-copy` must hold `src/desktop/board-png.ts`, `src/desktop/capture-overlay.ts` and `src/shared/contracts.ts`. Without it, the pinned commit is read from `LAIR_REPO` or `~/Projects/lair`. The judge compares each source line it relies on, then runs the extracted code. CRC results are also checked against Node's `zlib.crc32`. Large original and thumbnail inputs are passed as prefix bytes plus a length. The integers next to the pixel limit of 40,000,000 are not products of two allowed sides, so the nearest products, 39,999,997 and 40,000,005, are checked.

`--bench` measures a 4 MiB CRC, a one-million-pixel strip, a medium-length accelerator and a capture result with a thumbnail, alternating the order of Rust and Pruv.

## Host boundary

- The host handles Electron and worker calls, delivery of capture strips, and `deflateSync`. `png_file` takes compressed IDAT bytes. `dip_rows` is capped at one billion and treats NaN as 1. The host cuts strips to the remaining height.
- The host checks the object, string, byte and number types of the inputs and whether sizes are integers. Large integers saturate to the i64 range. `parse_shot` returns 0 (rejected), 1 (original only) or 2 (original and thumbnail).
- `filter_strip` and `bitmap_rows` take widths 1 to 16,384; the filter input is at most 2^32-1 bytes. `png_ihdr` and `png_file` take sides in the u32 range. The `png_chunk` name is 4 UTF-8 bytes and is written as Node's Latin-1 write would write it.

## Known differences

- **KD-1.** Lair accepts some regions that start on the far edge and then clips the width or height to 0 or less. Both ports reject `x >= 1` or `y >= 1`. For these cases the judge first confirms that the original accepts them, then uses a separate expected value from this rule.

## Implementation notes

Both implementations walk `u8` bytes with `usize` indexes. CRC uses a fixed `i64` table and a shared partial CRC. Pruv bit operators work on i64 only, so the chunk name arithmetic has explicit conversions.

A Pruv host entry cannot return a fixed array, so the public signature and IHDR functions return owned byte buffers on both sides. PNG assembly uses fixed arrays internally and reserves one output buffer. A fixed string array cannot be returned from a Pruv function, so both implementations keep each name table inside its comparison function and compare by index.

A postcondition for the general rounding and clamping result of `dip_rows` was left out because the verifier answered `verify_unknown`. The range, NaN handling and the minimum-width correction at scale 1 are proved; the other floating-point cases are covered by the judge.

Compiler diagnostics met while porting:

- Fixed-array public return: `crate::png_signature has a fixed-length array in its signature, which a host entry or trusted rust fn cannot have`
- Fixed string array return: `a fixed str array is a by-value parameter or immutable local`
- Returning an element of a fixed string array: `a str value here must come from a string literal, copy(), substr() or a function call`
- Bit operators on small integers: ``operator `&` is unsupported on integer types other than i64``
- Float-to-integer conversion in a contract: `i64(f) of an f64 is unsupported in contracts`
- General `dip_rows` postcondition: `solver gave up proving postcondition (line 241) in crate::dip_rows (canceled); a contract over f64 arithmetic of two variables was not proved by the P18b facts or the exact query (RUST_PARITY 18): require f64_is_finite and ranges of the operands, clamp the result or branch on f64_is_finite`

## Perf (PC Linux, REMEAS-7, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 0.9-33.8 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | crc32-L | 1.001 (0.994-1.346) | noise band (over median) |
| rs/rust | filter_strip-L | 0.427 (0.346-0.456) | at or under hand |
| rs/rust | valid_accelerator-M | 0.996 (0.973-1.040) | noise band (under median) |
| rs/rust | parse_shot-M | 1.071 (1.067-1.154) | over hand in every run |
| rs/llvm | crc32-L | 0.999 (0.987-1.019) | noise band (under median) |
| rs/llvm | filter_strip-L | 0.451 (0.423-0.465) | at or under hand |
| rs/llvm | valid_accelerator-M | 1.009 (0.996-1.011) | noise band (over median) |
| rs/llvm | parse_shot-M | 1.634 (1.380-1.635) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 12.1-35.3 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | crc32-L | 1.006 (0.994-1.123) | noise band (over median) |
| rs/rust | filter_strip-L | 0.404 (0.397-0.453) | at or under hand |
| rs/rust | valid_accelerator-M | 0.998 (0.918-1.159) | noise band (under median) |
| rs/rust | parse_shot-M | 0.993 (0.909-1.095) | noise band (under median) |
| rs/llvm | crc32-L | 1.003 (0.995-1.012) | noise band (over median) |
| rs/llvm | filter_strip-L | 0.438 (0.394-0.453) | at or under hand |
| rs/llvm | valid_accelerator-M | 1.001 (0.975-1.038) | noise band (over median) |
| rs/llvm | parse_shot-M | 1.482 (1.295-1.563) | over hand in every run |
