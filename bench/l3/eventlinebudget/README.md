# Browser event line budget

`projected_bytes(used: usize, line_bytes: usize) -> usize` adds one
separator byte and the rendered line's UTF-8 byte count. Both operations
are scalar, constant-time and allocation-free. The host compares the
projection with the original byte budget and updates the running size
only after acceptance. It retains localization, byte measurement, queue
ownership, filtering and drain order. The host uses the original grouped
JavaScript addition when either operand or the projected result falls
outside the exact safe-integer domain.

Run `python3 run.py --lair-repo /path/to/lair` or
`python3 run.py --lair-copy /path/to/pinned/tree`. Node 26, release Pruv,
Rust and a compatible clang are required. The judge pins all source blobs,
drives the pinned caller, and replays every scalar result from each native
lane through the same sequence of drains. The seed and fixed cases are
reported by the runner. `--oracle-only` exercises the pinned host without
building the lanes. `--bench 6` checks generated scalar shape and measures
the verified trusted entries on prepared pairs after caller comparison.
