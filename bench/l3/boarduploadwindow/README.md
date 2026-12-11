# LMAP-AKR — Board upload window

`chunk_bytes(requested)` takes a positive safe integer, passed by value as
`usize`, and clamps it to [64 KiB, 8 MiB]. `slice_end(offset, chunk)` returns
the exact representable `usize` sum. `Blob.slice` truncates the end at the
blob size. The next PUT starts at the server's acknowledged byte count.

The bridge owns Number conversion and the falsy 1 MiB default. It uses
the original JS operations outside the safe integer domains, including
fractional values and sums exceeding the safe integer range. It owns the
Blob, network requests, CSRF, upload IDs, cancellation and commit sequencing.
The independent Rust and Pruv kernels use the same two comparisons and
three return arms for the clamp and one sum for the end. Both are scalar,
with no traversal, copy or allocation.

Use Node with `stripTypeScriptTypes`, release `pruvc`, Rust and Clang.

```sh
python3 bench/l3/boarduploadwindow/run.py --lair /path/to/lair --show-shape
python3 bench/l3/boarduploadwindow/run.py --lair-copy /path/to/oracle --smoke
```

Both modes hash the whole pinned source files. The judge calls the original
upload through a deterministic fetch and CSRF double. Replays replace only
the two scalar expressions. Traces include exact slice arguments and bytes,
server acknowledgements, starts, commits and cleanup. Synthetic virtual
blobs represent the complete byte sequence as a half-open interval in a
deterministic backing sequence. Real Blob and Uint8Array fixtures record
the full byte string. Smoke measures each function on its own predecoded
inputs with a complete wrapping checksum and six alternating rounds. GNU
time measures process peak RSS, and the Rust allocator measures the
allocation count and peak live heap during the prepared core loop.
