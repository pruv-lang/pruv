# Area picker label and release

The two scalar entries select the label's vertical position and reject an
undersized final rectangle. They preserve binary64 arithmetic, the inclusive
label boundary at 22 CSS pixels, and the strict size boundary at 4 CSS pixels.
The host owns pointer capture, clipping, drag state, DOM updates and queue
delivery.

Run `python3 bench/l3/areapickrelease/run.py --lair /path/to/lair --show-entries`
with the release compiler, Rust, LLVM and Node 22.15 or later. A source-only
tree at the pinned commit can be supplied with `--lair-copy`. Both modes check
the entire file before running the original area script. The judge compares
result bits, decisions and ordered event traces. It exercises 20,000 seeded
input pairs per entry plus fixed boundaries and verifies four mutants.
`--smoke-after-shape` runs a Linux scalar smoke after the caller has checked
the generated functions for structural parity.
