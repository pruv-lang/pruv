# Bridge page start

`page_start(offset: usize, count: usize) -> usize` selects the lower position.
The hand Rust and Pruv leaves use the same unsigned comparison and scalar
return. They do constant work and allocate nothing.

The pinned Lair bridge validates each caller before selecting a position.
Activity admits nonnegative safe integers, snapshot defaults invalid offsets to
zero, and share listing admits positive safe integers. At the JS adapter,
negative zero and values outside the native width use the original `Math.min`.
The host still owns lookup, slicing, item sizing, key removal and continuation.
The backend share response limiter alone adds a continuation to a shortened
share page.

Run `python3 bench/l3/bridgepagestart/run.py --lair /path/to/lair` with the release
compiler. `--lair-copy` takes a directory with the pinned unmodified source files
at their repository paths. The judge verifies all three file hashes, runs the
pinned bridge and the share limiter on synthetic data, then reruns the complete
caller traces with each native leaf. After inspecting the generated shape, run
with `--smoke 7` on a quiet machine to measure predecoded scalar pairs.
