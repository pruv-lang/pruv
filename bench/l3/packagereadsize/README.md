# Package read request length (LMAP-AJE)

`request_length(length, done)` takes nonnegative byte counts as `usize` with
`done <= length`. It returns the smaller of the remaining bytes and the
1 MiB cap. Completion returns zero, while each active request is positive.
The scalar kernel is O(1), owns no buffers, and allocates nothing. File
positions, the output buffer, progress after short reads, and `bad-zip`
on zero progress belong to the host. The loop does O(k) request work for k
successful reads and at most one final failed read.

The oracle pins the complete package and catalog files at Lair
`a72d4253d93aaa32c1b320870041bf4ed9f6e91c`. The fixture runs the extracted
`readRange` with a scripted reader and compares all read arguments, actual
counts, and the complete output bytes or error. Independent scalar cases
use the original request argument directly, including safe JS integer
limits without allocating large files. Seed 28301 generates 20,000 pairs.
The runner challenges the remainder, cap, and progress rules with mutations.

Run `python3 bench/l3/packagereadsize/run.py --lair /path/to/lair` for Git
mode, or use `--lair-copy` with a directory holding the complete pinned
files under their relative paths. The runner needs Node with
`node:module.stripTypeScriptTypes`, a Pruv release compiler, Rust and
Clang. `--pin-only` checks the blobs alone. `--smoke` adds six rotating
Linux runs per lane, measuring the prepared scalar loop and reporting
allocator and process metrics. The harness supplies only inputs satisfying
the proven entry contract and uses `--trust-callers` for the compiled
lanes so both backends and hand Rust measure the same caller boundary.
