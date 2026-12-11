# LMAP-AFJ Pointer overlay projection

The judge pins Lair `fc7754176:src/renderer/browser-agent-pointer.ts` and hashes the entire source before extracting the timing constants, types and factory. The original factory runs with recording elements and a deterministic clock. The recording adapter observes the closed-over last sample and unrounded shown point. The default call at `browser-chrome-view.ts:66` uses the box option's default. The judge also calls the factory with `box: true`.

Place and resize consume measured dimensions and page-space samples by value. Each returns either no update or the retained sample, unrounded cursor point, rounded cursor projection, optional motion start and a typed box update. Cursor coordinates clamp to the displayed dimensions. Box coordinates scale independently and can fall outside the display. Box extents round and have a 2 px minimum. The host owns CSS formatting, element writes, animation and timers.

```sh
python3 bench/l3/pointeroverlay/run.py
python3 bench/l3/pointeroverlay/run.py --lair-copy /path/to/pinned/lair
```

Use a release compiler with proofs enabled. The runner checks CSS, writes and visibility after each action and compares retained samples and raw shown points by their binary64 bits. The clock can fire the box timeout once between place and resize. It does not measure animations or timer scheduling. Input geometry is measured and finite, including each zero dimension and absent size. The 17 fixed and 20,000 seeded sequences include motion from a previous placement and stale-box behavior after a type sample without a box. Fixed witnesses kill all four named projection mutants in both JavaScript and release Rust.

The LLVM entry rejects a record containing an optional floating-point record (R-6z1-7d). The runner checks that diagnostic and compares the hand and compiled Rust signatures without replacing the optional records. The LLVM lane has no runnable sequences and the runner has no timing mode while that gap remains.
