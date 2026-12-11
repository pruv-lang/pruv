# LMAP-AKQ — Package write count

`write_left(read, written)` computes the remaining bytes in the **current
completed read**. The write loop uses `written` as the buffer offset and
increments it by the acknowledgement. The next read begins at the previous
source position plus the completed read's byte count. A zero acknowledgement
retries at the same offset. The precondition is `written < read <= 1 MiB`;
the output equals the difference and is strictly positive.

Hand Rust and Pruv pass two `usize` scalars by value and return one `usize`.
The operation is one subtraction with no branches, scans, ownership changes,
copies or allocations. Buffer lifetime, directory checks, exclusive open,
nested I/O loops and finally-close belong to the host.

Use Node with `stripTypeScriptTypes`, release `pruvc`, Rust and Clang.

```sh
python3 bench/l3/packagewriteleft/run.py --lair /path/to/lair --show-shape
python3 bench/l3/packagewriteleft/run.py --lair-copy /path/to/oracle --smoke
```

Both modes hash the whole pinned blob. The judge extracts the original caller
and replaces only its count expression for native replay. File handles are
scripted and compare every read and write request, including acknowledgements,
the output bytes even on failure, and the destination close count. The fixtures
include partial reads and writes, retries after zero and I/O rejections. Smoke
uses the same predecoded scalar fixtures and checksum across lanes, with I/O
outside the timer and six alternating rounds. Linux GNU time measures process
peak RSS. The Rust allocation meter reports core allocation count and peak
process Rust heap since predecode.
