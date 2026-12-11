# SVG bitmap paint scan (LMAP-AHA)

The pinned Lair function is `painted(bitmap)` in `src/desktop/svg-raster.ts:42–49`,
from `bdec96293d22c7dbe69f647d5186e995d2643cc8`. Both source modes require the
complete source file SHA-256
`2694babfa1d0774062e4532a481d122efc39d23e4fc2512d51520f6a977bb8f5`
before extracting the function. The judge only removes its TypeScript type
annotations and supplies real Node Buffers.

## Host boundary and contract

Electron owns native image capture, bitmap conversion and subsequent frame
construction. This port is the pure check applied between those operations. It
takes the original immutable bytes and returns a boolean. There are no
intentional differences. Bytes in an incomplete final pixel are ignored. A
change in any channel of a complete pixel counts, including alpha and hidden
RGB. Fewer than two complete pixels always return false. A uniform image with
at least two complete pixels counts exactly when its alpha is nonzero and its
pixel is not opaque white.

The independent Rust baseline and Pruv both implement one function with a
borrowed byte slice, a boolean result, four scalar reference channels, and a
usize offset. Each checks the short input first, compares corresponding
channels in the same short-circuit order, returns immediately on a difference,
and only then evaluates the uniform-color result. Each advances by four
through complete pixels. There is no allocation, copy or retained borrow. The
worst case is linear in the number of complete pixels and uses constant
auxiliary storage. The proof supplies the bounds and progress invariant and
guarantees the short-input result and the positive second-pixel witness. The
Pruv byte loads use the §6b conversion to the u8 comparison width; Rust reads
u8 directly.

## Judge

Run from the Pruv root with an existing release `pruvc` and LLVM tools. Set
`PRUVC_RS` if the compiler is outside `pruvc-rs/target/release`.

```sh
python3 bench/l3/svgpaintscan/run.py
python3 bench/l3/svgpaintscan/run.py --lair-copy /path/to/pinned/lair
```

Git mode uses `LAIR_REPO` or `~/Projects/lair`. Copy mode expects the same
repository-relative file path. The harness alone handles the hex transport.
The judge compares the complete boolean for 24 directed cases and 20,000
xorshift32 cases with default seed `0x5a1a208b`. The seeded generator mixes
arbitrary byte noise, uniform images, changed RGB/alpha channels at several
complete-pixel positions and all tail lengths. No byte values are excluded.
Each mutant has a required directed witness: `second-alpha-only`,
`nonmatching-tail` and `opaque-black`. A mutant that the verifier rejects is
compiled separately without proofs only to exercise that witness. Unmodified
Rust and LLVM always compile with verification on.

`--oracle-only` checks the complete source pin and all directed JS witnesses
without building. `--backend rust` or `--backend llvm` narrows a diagnostic run.
The runner prints the toolchain, source and compiler pins, and actual lane
counts.

## Linux smoke

The public host entries have the mandatory `2^40` slice-length check from
SPEC §7. The hand function begins at the short-pixel test. This extra entry
branch prevents a structure-matched smoke comparison (LMAPAHA-G1).

Once the host entry shape matches, run with `--bench 6 --shape-checked` on a
quiet PC Linux slot. The LLVM harness uses
`tests/llvm_lto.bench_link_args`. It reports whether ThinLTO is available. The
smoke crosses three lengths with second-pixel, last-pixel and uniform cases,
plus a short call. Every lane receives the same predecoded bytes and consumes
each boolean. The runner alternates lane order and reports individual samples,
paired time ratios, scan allocations and peak heap, and process max RSS.
