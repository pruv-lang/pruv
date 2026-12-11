# LMAP-AFE · Board capture crop

The benchmark pins Lair `fc7754176`, `src/renderer/board-lair-capture.ts`.
The Node judge checks the complete blob hash before extracting line 12
(the side cap), 137–141 (region clamp), 187–192 (viewport and area),
385–386 (canvas dimensions) and 391–392 (source scale and draw call).
It records the canvas writes, verifies that the draw receives the decoded
image, and compares the area, output size and all eight draw arguments by
their binary64 bits. Invalid viewports must raise `lair-capture-size` before
canvas writes or draws.

Inputs model finite browser measurements. Viewport dimensions and decoded
natural width are nonnegative integer pixels, DPR is finite and nonnegative,
and selection coordinates and extents can be fractional or outside the
viewport. A missing region takes the full viewport. DOM cloning, raster
decoding and canvas rendering remain host operations.

| Function | Hand Rust and Pruv shape |
| --- | --- |
| `clamp_region` | Region value in and out. Clamp origins first, then use the remaining width and height. Preserve positive zero at the origin. |
| `output_side` | Scalar multiply, nearest integer with upward half ties on nonnegative operands, one-pixel minimum. |
| `capture_geometry` | Native optional region and result. Reject invalid viewport, select scale and area, compute canvas size and then source scale. |
| `observe` | Scalar host entry, same optional region construction and result branch, flat observation by value. |

All four functions use stack values and perform no allocation. The floating
point rounding operations agree throughout the finite, nonnegative output
domain. For clamping, Pruv's min/max intrinsics have Rust semantics and the
origin tests preserve JavaScript's positive zero on signed-zero inputs.

```sh
python3 bench/l3/capturecrop/run.py
python3 bench/l3/capturecrop/run.py --lair-copy /path/to/oracle
python3 bench/l3/capturecrop/run.py --lair-copy /path/to/oracle --perf --rounds 9
```

The copy must contain `src/renderer/board-lair-capture.ts`. Without a copy,
the runner reads the pinned blob from `LAIR_REPO` (default `~/Projects/lair`).
Use Node with `stripTypeScriptTypes`, Rust, Clang and the release Pruv compiler
(`PRUVC_RS` can override its path). Proofs are enabled in both compiled lanes.
Performance runs alternate hand/Pruv processes after comparison, measure
timings and one-call allocation deltas separately, and report process RSS.
