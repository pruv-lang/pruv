# LMAP-AJM — Page wheel units

The pure leaf accepts the DOM unsigned long as a Rust `u32` and the wheel
delta as a binary64 scalar. Mode 1 scales by 40, mode 2 by 800, and every
other mode by 1. The judged range is finite with magnitude at most 1,000,000.
The leaf takes constant time and owns no buffers. The listener still admits
events, suppresses the default action, reads the clock, accumulates with
idle and direction resets, and sends the complete notifications.

Run `python3 bench/l3/wheelunits/run.py --show-shape` with the Pruv release
compiler built and Node and LLVM available. `LAIR_REPO` selects the Lair
Git checkout. `--lair-copy PATH` accepts a tree containing the exact pinned
blob. Either mode checks the whole file before extracting the listener.
The judge compares every binary64 result by bits and substitutes each
implementation at the normalization site in an isolated synthetic realm.
`--bench 5` runs the alternating scalar smoke after shape review.
