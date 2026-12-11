# Registry epoch advancement

`advance_epoch(current: usize, stale: usize) -> usize` increments the stale
generation and returns the greater of that result and the current generation.
Hand Rust and Pruv have the same scalar types, addition and comparison.
The decision does constant work and allocates nothing.

The JS adapter admits safe, nonnegative whole numbers that fit `usize` and
requires the stale value to be below both the JS safe-integer limit and the
native maximum. All other inputs retain the original JS computation. Within
this judged domain, the native entry uses `--trust-callers` so the checked
body takes the same admission as the hand Rust leaf.

The pinned door callback still owns asynchronous device operations, state
identity checks, completion keys and barrier lifetime. The judge substitutes
only the successful epoch assignment, captures the registered callback
using synthetic dependencies, and compares full traces and scalar results.

Run `python3 bench/l3/registryepochadvance/run.py --lair /path/to/lair` with
the release compiler. `--lair-copy` accepts the original oracle file at its
repository path beneath the provided directory. Inspect the generated shape
before using `--smoke 7` on a quiet PC to time predecoded scalar pairs.
