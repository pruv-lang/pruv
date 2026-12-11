# LMAP-AGI · Project panel visibility

The benchmark ports the tail-folded and More-hidden decisions in Lair
`src/renderer/project-panel.ts`, pinned to `fc77541762ba81e87b48a98e6652b2d1523e753c`.
The Node oracle verifies the entire blob before extracting lines 144, 146–148,
150 and 153. It executes the original `findIndex` against synthetic tab
identities. The core consumes ordered button widths, an optional active position,
bar width, gap, More width, and total tail reservation. DOM state, measurement
caching, and individual tab selection are outside the port.

```sh
python3 bench/l3/projectoverflow/run.py --show-shape
python3 bench/l3/projectoverflow/run.py --lair-copy "$PINNED_LAIR_ROOT" --show-shape
```

The copy root contains `src/renderer/project-panel.ts`. The runner compares the
two complete booleans for each case and prints the seed, counts, source hash and
case-corpus hash. Default fixtures include 15 fixed witnesses and 20,000 seeded
cases. They cover finite nonnegative geometry, integer button and More widths,
fractional gaps, fractional bars, and negative remaining room. The active
position is either absent or points into the input slice. The fixed binary64
case uses widths `[1, 1, 2]`, gap `0.1` and bar width `4.199999999999999`.
Regrouping the sum yields `4.2`, crossing the strict total threshold.

## Structure

- `decide` uses scalar binary64 arithmetic. Both lanes subtract the tail,
  short-circuit the same two strict comparisons, select available room, then
  apply the inclusive comparison and fold flag. Its two postconditions cover
  exact fit, spare room and folded tail. The public function also checks the
  empty-bar specializations and proves the flags are mutually exclusive.
- `visibility` borrows a numeric slice, traverses it once in input order, and
  reads one additional element only when an active position is present. Both
  cores use `Option<usize>` and return a plain pair of bool fields by value.
  No core allocation, collection copy or element ownership change is needed.
  The runner checks size 2, alignment 1, and field offsets 0 and 1 in all
  compiled lanes.
- Verified Rust emits the same borrowed slice and enumerate sequence, with an
  `i64` loop-counter cast (SPEC R-6q-4). Its host entry checks the slice length
  and its optional range precondition before the scan (SPEC section 7,
  **Length bound at host boundaries** and **Run-time requires and modes**).
  Hand Rust uses a `usize` iterator counter and performs its checked active
  indexing after the scan. Rust code generation elides the proven indexing
  check in the Pruv body.
- LLVM reads the same elements in ascending index order and stores the two
  result fields through the host adapter's out pointer (SPEC R-6z1-7c). Direct
  floating-point host entries with an `Option<usize>` parameter are
  rejected with `codegen/unsupported_type` under R-6z1-7 and its mixed-signature
  extensions, despite R-6p-23 supporting this option internally. GAPFIX-33
  handles scalar f64 positions, so it does not cover this f64 slice. Compile
  `option_abi_probe.pruv` with `--backend llvm --emit ll` to reproduce the
  rejection. The test-only LLVM bridge reconstructs the option before
  entering the unchanged body. The bridge also checks the length and range
  at entry. The direct-signature gap affects every LLVM fixture including
  absent active positions.

Timing is gated on zero structural differences. The entry-to-index check
placement and LLVM test bridge still differ from hand Rust, so this benchmark
reports correctness and layout only.
