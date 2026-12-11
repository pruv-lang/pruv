# Theme revision ordering (LMAP-AIU)

The port starts with the revision numbers already materialized by
`historyList`. The adapter owns directory reads, filename validation,
numeric conversion and read error handling. The retention caller takes the
newest prefix. The numeric entry sorts a mutable borrowed slice in place,
descending, with a stable Rust comparator and one sort. It preserves length
and all duplicates. Native stable comparison sorting has worst-case
O(n log n) time and O(n) auxiliary space.

`python3 bench/l3/revisionorder/run.py --lair /path/to/lair` uses the pinned
Lair Git blob. Alternatively pass `--lair-copy /path/to/tree` with the blob
under its original relative path. Both modes check the full SHA-256 before
extracting the JS. Only synthetic values reach the adapter. The case stream
uses a fixed xorshift32 seed, with independent length, permutation and order
checks on the entire result. It also checks the pinned adapter and
`fitHistory` retention prefix.

The Pruv entry is a reproducer for SPEC R-6z2-3 and R-6z2-5. Comparator
sorts require `Vec<T>`, while this entry takes a mutable slice. The
standalone runner checks that both release backends reject the exact sort
and shows the mandatory public slice length guard separately. The runner
reports a change in the rejection so the native path can be reevaluated
when slice comparator sorting becomes available.
