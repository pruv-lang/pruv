# ZIP entry benchmark

Hand Rust and Pruv port the ZIP entry reader, extra-field checks, EOCD scan, and
inflated-link validation from Lair commit `8bd72631`,
`src/desktop/update/zip-entries.ts`. The Node judge checks the complete pinned
source by SHA-256 and supplies a fake file handle and real raw DEFLATE.

`read_entries` returns `[code, error_name_start, error_name_end, n, ...columns]`.
The nine columns are name start, name end, kind (file 0, directory 1, link 2),
method, compressed size, original size, CRC, local header offset, and data start.
Name ranges are half-open, refer to the input, and skip one leading BOM. Error
codes 1–7 are unreadable, unsupported, extra field, encrypted, kind, header
difference, and link target. Codes 0–2 have zero error-name offsets. On error,
the host checks earlier deferred links before reporting the core error.

Run `python3 bench/l3/zipentries/run.py` with Node 22.13+ and Rust/Clang available.
Set `PRUVC_RS` to the prebuilt compiler and `RUSTC` if rustc is off PATH.
`--lair-copy DIR` accepts an exported tree containing the pinned source path.
`--perf --rounds 3` runs alternating hand/Pruv smoke timings with no threshold.

The host supplies file I/O and raw DEFLATE. Both ports call the byte validator
`valid_utf8` because Pruv reserves `utf8_valid`. Constant fns and parallel
columns follow LMAPAL-G2, LMAPGM-G1, LMAPGN-G1, and LMAPEZ-C2. Hand byte walks
use u8 and usize (LMAPHE-S1).
