# Waveform column coverage (LMAP-AHI)

The renderer owns decoding, height preparation, canvas access, blending and
encoding. The coverage caller establishes 1–32 channels and heights in
0..=300. It lends one contiguous column of native `u16` values and the same
300-byte scratch buffer on every call. The entry resets the scratch and updates
the half-open centered band of each channel in encounter order. Work is
O(300 + channels + sum of heights), with constant storage.

`python3 bench/l3/wavecover/run.py --lair /path/to/lair` checks the full pinned
blob before extracting the original loop. Use `--lair-copy` for a directory
containing the same pinned source path. The runner checks the complete outputs
against an independent row-first specification and hand Rust. It also attempts
both verified release back ends and reports unavailable lanes with exit 2.

On PC Linux, the 20,012 pinned columns agreed with the independent specification
and hand Rust. All four reset, indexing, centering and end-boundary mutants were
killed. Both verified compilers rejected the exact `cover.fill(0)` operation
with `type/unknown_method`. The hand entry and intended port keep the fill,
borrow, traversal and mutation shape. Timing is gated on both generated bodies
being available for structure comparison.
