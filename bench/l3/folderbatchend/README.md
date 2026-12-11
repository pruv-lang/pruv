# Host folder batch advance

Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`,
`src/desktop/host-folder-browser.ts:14–84` and the limits in
`src/host/remote-channels/files.ts:18`. The hand and Pruv leaves each
return `index + 64` as `usize`, with a precondition that the exact
result fits `usize`. They take constant time and space.

The judge substitutes the leaf at the raw slice end and loop increment.
The host caps listing at 20,000, filters before batching, clips the
final slice and waits for the whole group's stats or the deadline.
The original break executes before the next increment on timeout. The
fake clock and controlled filesystem compare complete entries, requested
names in each batch, reverse completion, rejected stats and late results.
The same prepared fixture pool is used for each seeded host replay.

Run with a release Pruv compiler, Node.js 22.13+, Python 3, Rust and
Clang. The judge reads and hashes both entire pinned blobs from
`LAIR_REPO` (default `~/Projects/lair`) or the indicated pinned copy.

```sh
python3 bench/l3/folderbatchend/run.py --lair-copy /path/to/pinned/tree --show-shape
python3 bench/l3/folderbatchend/run.py --lair-copy /path/to/pinned/tree --bench 5
```

The build verifies the contract. `--trust-callers` omits the repeated
entry check because the cap bounds the index in the host loop. Use
the smoke command after comparing the generated functions with hand
Rust. Timing uses prepared indices and consumes every result, with
filesystem work and fixture parsing outside the timed interval.
The allocator measures the timed core and RSS is the process high-water
mark.
