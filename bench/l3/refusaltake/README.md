# Theme refusal detail count (LMAP-AJS)

`initial_take` caps the detail count at 30. `retry_take` halves a positive
count of at most 30 with floor division. Each operation is constant time and
allocates nothing. The host still builds the payload and measures the serialized
UTF-8 size, stopping before measurement at zero details. The longest attempt
sequence is 30, 15, 7, 3, 1, 0.

Run `python3 bench/l3/refusaltake/run.py --lair /path/to/lair --show-shape`
with a release Pruv compiler, Node with TypeScript stripping, Rust and Clang.
`--lair-copy` accepts an exported copy of the pinned source files.
After reviewing emitted shape, pass `--smoke` for a six-run rotating
measurement of both native functions on prepared fixtures.
