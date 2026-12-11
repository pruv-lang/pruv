# Remaining bytes in partial video I/O

The host retains each file handle, buffer, promise, absolute read position,
implicit write cursor, and chunked hash, sync and close sequence. The loop
runs only while `done < total`; each fulfilled transfer advances by at most
the requested count. The native leaf subtracts one `usize` from another.
It does not traverse or allocate and is shared by reads and writes.

Run `python3 -B bench/l3/videopartremaining/run.py --lair <lair-repo> --show-shape`
with a release Pruv compiler, Node 26, rustc and clang. Use
`--lair-copy <directory>` on a machine with the pinned full source tree
layout. The adapter loads only the relevant functions after validating the
whole blob. The judge records the original JS transfers and feeds the native
answers back through identical scripted handles to compare complete traces.
The checked native entry retains the host-established bound, so timing is
gated on matching the hand Rust entry shape.
