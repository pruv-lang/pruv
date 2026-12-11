# LMAP-AKO — Folder read size

`read_size(total, done)` returns the smaller of the remaining declared bytes
and 1 MiB. It takes two by-value `usize` counts with `done < total`, does
constant work and allocates nothing. The host calls it once per actual read
for nonnegative safe integer counts. All other JS values retain the pinned
expression.

The host owns cancellation, open and stat, reads, hashing, writes, progress
by actual bytes, close order and header replacement. The judge runs the
pinned writer against synthetic handles and compares every read and write,
final archive bytes, digests, errors and close order. It checks successful
archives against independent SHA-256 hashes of the declared prefixes and
tests large seeded cursor positions as virtual extents.

Run `python3 bench/l3/folderreadsize/run.py --show-shape` with a release
Pruv compiler, recent Node, Rust and LLVM. `LAIR_REPO` selects the pinned Git
checkout. On a machine with a source copy, use `--lair-copy PATH`. Both
modes check the complete source blob. Use `--oracle-only` for the pinned JS
and mutant checks, and `--bench 5` for alternating scalar timings after
checking the emitted shape.
