# LMAP-AKP — Engine import row steps

`down(index, count)` advances one visible row and stops at the last row.
`up(index)` goes back one row and stops at zero. They use by-value `usize`
positions, constant work and no allocation. The down caller guarantees
`index < count`.

The host owns event filtering, the empty-list early return, default
prevention, direction dispatch, selected thread lookup, the initial
selection on a miss, row repaint and focus. A miss selects the first
visible row for either arrow. Thread lookup and repaint each stay linear
in the visible row count.

The judge drives the pinned dialog with synthetic list responses and
bubbling events. It compares event consumption, focus identity, selected
classes, every row's ARIA state and the open button after each event. It
also checks that arrows never request an open. The fixed cases cover
filtering, loading a second list, click-to-select, both endpoints and
ignored keys. Seeded dialog actions and virtual scalar positions
exercise both entries.

Run `python3 bench/l3/importrowstep/run.py --show-shape` with a release
Pruv compiler, recent Node, Rust and LLVM. `LAIR_REPO` selects the pinned
Git checkout. `--lair-copy PATH` uses a source copy. Both modes verify the
whole file. Use `--oracle-only` for the pinned JS and mutant checks, and
`--bench 5` for alternating down and up scalar timings after shape review.
