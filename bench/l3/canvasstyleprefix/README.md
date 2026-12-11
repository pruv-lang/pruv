# Canvas stylesheet prefix extent (LMAP-AJZ)

Lair oracle `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`,
`src/desktop/canvas.ts:174–215,216–235`. Full SHA-256:
`81b377b99537552b04e6aca773188ca65942c0400445cf47469bb11acaf3b9ef`.

`scan_len(size)` takes a native `usize` and selects the size up to 1024 bytes.
The two postconditions give the exact result on either side of the cap.
It performs one comparison with no traversal, allocation or copying.
The host converts the stat size to a JavaScript Number, keeps its original
calculation outside the safe-integer range, and selects the eligible
nonempty, nonpartial responses. Allocation, repeat or short reads, markup
inspection, content length, and file ownership stay in the pinned host.
HEAD still scans to calculate the corresponding response length.

Run `python3 -B bench/l3/canvasstyleprefix/run.py` with Node.js 26, the
release compiler, Rust and Clang. Use `--lair-copy <pinned-tree>` for an
exported Lair source tree. `--pin-only` verifies the full blob.
`--shape-only` displays both generated entries and the linked scalar
instructions for comparison with hand Rust. After zero structure
differences, run `--smoke` on PC Linux. It compares the pinned original
and all three scalar lanes first, then measures the scalar on prepared sizes
in six rotated rounds and records allocation count, heap and max RSS. All
three host binaries use the same ThinLTO options when available.

The judge exports the pinned `serve` for tests. It compares status,
headers, all response bytes, read offsets and lengths, and close/stream
ownership. Its real and recording files cover exact-size and capped reads,
both sides of the stylesheet insertion boundary, incomplete markup, HEAD,
partial and rejected ranges, positive short reads and premature EOF. Seed
29302 gives 20,000 generated requests. The cap+1, unconditional-cap and
skip-HEAD mutants must each change a fixed response or trace.
