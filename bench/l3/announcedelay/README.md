# Pending announcement delay (LMAP-AJF)

`announcement_delay(now, first_at, wrote_at)` takes signed integer
milliseconds in ±10^15. It picks the earlier quiet or burst deadline,
then applies the latest write's minimum gap. The result is the positive
part of the chosen deadline minus now. Each arithmetic operation is
proved in range, including when the clock moves backwards. The kernel
is O(1), with scalar inputs and no allocation.

The host owns the announcement state, clock, timers, and DOM. The judge
loads the pinned Lair `announce` function with a fake clock, recording timer
adapter, and synthetic screen-reader element. It records the full trace
including delays, cancellations, text changes, and write times. Each
compiled lane's scalar results are replayed through that same host.
The separate seed 28302 corpus covers 20,000 triples, alongside fixed
tests at deadline crossovers, rollback, and the signed time limits.
The tests challenge the inner min, prior-write floor, and first-change
retention rules with mutations.

Run `python3 bench/l3/announcedelay/run.py --lair /path/to/lair` for Git
mode, or use `--lair-copy` with the complete pinned `src/renderer/panes.ts`
at its relative path. The runner needs Node with
`node:module.stripTypeScriptTypes`, a Pruv release compiler, Rust and
Clang. `--pin-only` checks the blob alone, and `--show-shape` prints the generated kernels.
The harness supplies inputs satisfying the proven time bounds. Its
verified lanes use `--trust-callers` for the same caller boundary as hand Rust.
The LLVM linked leaf applies the zero floor before subtraction on PC Linux,
while Rust applies the floor using the subtraction's flags. Timing is gated
on resolving this difference (LMAPAJF-G2).
