# LMAP-AIW — Copy a decompressed font table intersection

The leaf intersects two half-open intervals by absolute byte position. A nonempty
intersection produces a single bulk copy into the existing table. It uses no heap
allocation and runs in O(1 + copied bytes) time with O(1) auxiliary space.

The caller owns Brotli streaming, output-buffer allocation, repeated calls,
completion, and short-stream rejection. Its table size limit is 8 MiB and the last
requested table end is at most 128 MiB. The last chunk may extend past that end.
The hand entry expects representable interval ends and disjoint Rust borrows.
The Pruv contract proves preservation of slice length, equality with the source
inside the intersection, and preservation of entry bytes outside it.

Run with recent Node (including `stripTypeScriptTypes`), release pruvc, rustc,
and clang:

    python3 bench/l3/fonttablecopy/run.py --lair /path/to/lair --show-entries
    python3 bench/l3/fonttablecopy/run.py --lair-copy /path/to/copied/source/tree --show-entries

Both source modes hash the full pinned file before extracting the loop. The
runner uses synthetic inputs, begins with nonuniform table bytes, and compares
the full output of every table. Its caller fixtures cover early completion and
short decompressed output. Both verified lanes use the judged bounds with
`--trust-callers`. The remaining public slice-length checks in both lanes gate
performance measurement.
