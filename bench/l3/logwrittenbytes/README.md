# LMAP-AKI — persisted host-log byte count

`written_after(previous, appended_utf8_bytes)` returns the exact, nondecreasing
`usize` sum of the prior count and the bytes just persisted. The operation is
one addition, O(1), with no scans, branches, copies or allocations in either
implementation. The proof restricts the sum to the 64-bit `usize` domain.

The host initializes its count from stat, checks the old count before any new
nonempty record, resets it on rotation, tracks line starts and formats timestamps.
It encodes the final text and calls the port after append and chmod succeed.
Those operations retain their original order and error handling. JS addition
handles counts outside the intersection of the safe-integer domain and target
width. A record crossing the cap remains in the current generation until the
next nonempty record. Stderr forwards the original arguments and return value.

Run `python3 bench/l3/logwrittenbytes/run.py --lair-repo /path/to/lair` with
Node 26, a release Pruv compiler, rustc and clang. Alternatively pass
`--lair-copy /path/to/pinned/tree`. The entire pinned source blob is checked
before loading. The judge compares complete filesystem and stderr traces for
the original host and the three native lanes. After reviewing generated shape,
add `--bench 6` for separate core measurements on identical prepared pairs.
