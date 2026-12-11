# LMAP-AKJ — minimum populated rows for a chart series

`minimum_filled(rows)` returns the least `usize` whose fivefold value is
at least `4 * rows`, for tables with 2–20 body rows. If `rows = 5q + r`
and `0 <= r < 5`, the result `4q + r` has fivefold value `4 * rows + r`.
Dropping one goes below `4 * rows`, including when `r = 0`.
Both kernels use one unsigned division and one subtraction. Time and space
are O(1) with no branches, traversal, copies or allocations.

The host retains DOM traversal, row bounds, number parsing, the count of
non-null values, unit grouping and chart eligibility. Replace only the
threshold operand after the column's unit set has size one. Zero is populated.

Run `python3 bench/l3/chartminrows/run.py --lair-repo /path/to/lair` with
Node 26, a release Pruv compiler, rustc and clang. Alternatively pass
`--lair-copy /path/to/pinned/tree`. The judge hashes the entire oracle and
its three imports, executes the pinned parsing, chart and translation code
with synthetic HTML fixtures, and compares every field of the chart results.
Add `--bench 6` to measure the proven scalar lanes after the host row gate.
