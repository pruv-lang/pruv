# LMAP-AJO: Remote log tail byte counts

The leaf splits at the original open call. The host resolves the input using
JavaScript's non-coercing safe-integer check and defaults to 262,144 bytes.
`tail_want` clamps a signed request to 1–1,048,576 and converts it to a native
byte count. After open, `tail_length` limits the count to the stat size.
A zero request becomes one byte and an empty file allocates zero bytes.
Both functions take constant time and have no heap allocation.

The host retains file selection, existence and stat checks, open, allocation,
positional read, UTF-8 decoding and close. It computes the read position and
truncation flag from the original stat size. The judge runs the pinned
`remote:logs` handler with recording file operations, replacing only its two
count-selection lines for the Rust lanes. It compares bytes as decoded text,
size, truncation, errors and ordered operations, including a zero-filled
remainder when a short read follows stat. It does not access real logs.

Run `python3 -B bench/l3/logtailwindow/run.py --show-entries` with the release
Pruv compiler, Rust, Clang and Node. Git mode uses `LAIR_REPO` or
`~/Projects/lair`. Use `--lair-copy <tree>` with the pinned file at
`src/desktop/remote-pc.ts`. Both modes hash the complete source blob.
Use `--oracle-only` to exercise the JavaScript oracle and mutation witnesses
without building the Rust and LLVM lanes.

The checked length entry retains input range guards. The independently written
hand Rust leaf starts at the minimum comparison, so this checked-entry
structure difference gates timing.
