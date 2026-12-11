# LMAP-AJN — Upload chunk size

The leaf takes a signed integer byte count and returns 1 MiB for zero.
Every other input is clamped between 64 KiB and 8 MiB. It takes constant
time and allocates no memory. The JS adapter handles numeric conversion
and sends missing or NaN values as zero. Fractional, infinite and
out-of-i64 values retain the pinned JS calculation. The host also owns
file slicing, network requests, the server's acknowledged offset,
progress, cleanup and commit.

Run `python3 bench/l3/uploadchunksize/run.py --show-shape` with the Pruv
release compiler built and Node with TypeScript stripping and LLVM
available. `LAIR_REPO` selects the Lair Git checkout. `--lair-copy PATH`
accepts a tree containing the exact pinned file. Either mode verifies the
whole-file hash. The recording fetch and synthetic file extents exercise
the pinned function without allocating upload-sized buffers or opening a
network connection. `--bench 5` runs the alternating scalar smoke after
shape review.
