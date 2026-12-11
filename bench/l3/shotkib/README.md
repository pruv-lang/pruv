# LMAP-AIR: reported task-tab screenshot size

The oracle is Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`.
The judge verifies the complete `src/desktop/browser/task-tab-view.ts`
(SHA-256 `b5952e6734b9c01342ade651a09fed6ff83447f06a444c0677346ec29cc22e7b`)
and `src/desktop/browser/read-limits.ts`
(SHA-256 `bbd5cb139dd39c918a09fa2b3e99768081b2803d11d6f7dd35fd83c0bfd4df6c`)
in Git and copy modes. It extracts the successful reply operand from line
65 and the byte cap from line 48 respectively.

## Boundary and shape

- Accept one `usize` byte count in 0..=409600 and return one `usize`.
  Native integer ceiling division is constant cost with no allocations,
  input copies, floating-point conversion or traversal.
- Write the input as `1024q + r` with `0 <= r < 1024`. The result is `q`
  for zero remainder and `q + 1` otherwise. It is zero for empty input.
  For a positive input this is the first positive count whose units cover
  all bytes. The JS division by a power of two is exact throughout the
  judged range. The Pruv contract states the cover and minimality bounds.
- Capture, resize, JPEG encoding, quality retries, localization and
  transmission stay with the host. Synthetic encoder lengths drive the
  extracted retry and refusal code. The first fitting quality wins, exact
  cap succeeds and an oversized final attempt refuses without a size.

## Judge

Run `python3 bench/l3/shotkib/run.py [--lair-copy PATH] [--show-entries]`
with the release compiler. The judge covers all 409,601 reachable byte
counts, 20,000 generated samples (seed 27602), 14 named-by-length fixed
witnesses, and all three successful host-boundary witnesses. It separately
asserts the quality order and the entire refusal result. The harness
compiles and kills floor, decimal-kilobyte and unconditional-add-one mutants
by comparing complete scalar outputs to the original JS.

## PC Linux release result

Hand Rust matched all 429,618 size outputs. The floor mutant differed on
427,199 inputs (first at 1 byte), the decimal-unit mutant on 407,336
(first at 1,001), and unconditional add-one on 2,419 (first at zero).
The four host-boundary assertions passed, including final refusal.
The hand body lowers to a right shift, remainder mask and carry arithmetic
without a divide instruction, branch or call.

Both release backends reject `usize.div_ceil` at `root.pruv:8:16` with
`type/unknown_method` (LMAPAIR-G1, SPEC R-6p-5). The exact Pruv entry and
its proof are blocked, so the shape gate withholds timing and measured
memory. When the method is supported, inspect the linked LLVM host call
alongside its lowered arithmetic. Existing tiny-entry smoke such as
LMAPAIJ-P2 can reflect the call and link path even with a matching leaf.
