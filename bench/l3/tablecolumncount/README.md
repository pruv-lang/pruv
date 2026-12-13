# L3 table column count

The pinned Lair declaration is `visibleColumns` in
`351386e5da2f1772219758259002f02ea099e1b4:src/renderer/md-table.ts`,
lines 26–32. The full blob SHA-256 is
`a532d2ef4e71055cd9759544988e236bd78dd530486b365fd7e84e58f595f544`.

The renderer owns DOM measurement, pairs each cell's edges, caches layout,
formats the hint and updates the classes. The core borrows `&[Column]`,
scans each record once, compares right then left using two inclusive
two-pixel margins and returns a `usize`. It allocates and copies no inputs.

Run `python3 bench/l3/tablecolumncount/run.py` from the repository root.
Set `LAIR_REPO` for a Git checkout at a different path, or pass
`--lair-copy PATH` for a directory containing the pinned file. Node must
resolve TypeScript through `GROK_TS_TRANSPILER` or its module path. The
runner uses the release `pruvc-rs` binary and optimized hand Rust.

The judge reconstructs the original parallel arrays solely for the JS
call. It compares the complete counts, tests the count bound and every
singleton, and kills four mutations of the pinned JS declaration.
The seed is `0x41474d01` with 14 fixed and 20,000 seeded cases.

The Pruv source and `repro_record_slice.pruv` retain the borrowed-record
shape (LANG-49). Both backends must verify both files. The runner links
each generated port and compares every count with the same JS cases.
The singleton invariant records the exact visibility test after visiting
the one column. The endpoint casts use the signed field ranges of the
borrowed record.
