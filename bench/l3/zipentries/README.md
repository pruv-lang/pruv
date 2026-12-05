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

## Perf (PC Linux, REMEAS-6, K=5)

Measured 2026-12-06, tree df12298f (main 901fe8c7 plus the lairimport harness line), `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.6-11.8 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | read_entries L | 0.840 (0.810-0.850) | at or under hand |
| rs/rust | read_entries M | 0.910 (0.870-0.940) | at or under hand |
| rs/rust | find_end_record L | 0.700 (0.700-0.730) | at or under hand |
| rs/rust | check_extra M | 0.490 (0.490-0.510) | at or under hand |
| rs/llvm | read_entries L | 0.990 (0.950-1.010) | noise band (under median) |
| rs/llvm | read_entries M | 0.950 (0.890-0.970) | at or under hand |
| rs/llvm | find_end_record L | 0.680 (0.680-0.690) | at or under hand |
| rs/llvm | check_extra M | 0.490 (0.470-0.510) | at or under hand |
