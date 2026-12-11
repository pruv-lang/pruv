# LMAP-AJP: Pane set keyboard target

The host returns for an empty row list. For a nonempty JavaScript array the
native leaf subtracts one from its `usize` length, compares the requested
signed index to zero and the last index, and returns a native `usize`.
The contract covers every row count from 1 through 2^32−1 and all three
clamp cases. The scalar leaf takes constant time and allocates no heap.

DOM queries, selection scans, the mutation loop, keyboard dispatch, focus
and scrolling remain in the host. Every nonempty selection visits the whole
row list to update tab order and selection style. Focus is optional and
scrolling still runs when focus is disabled. The judge checks the ordered
effects and every row's state after each step using the pinned declarations.
Large boundary lengths are exercised as scalar pairs without allocating rows.

Run `python3 -B bench/l3/panesetroving/run.py --show-entries` with the
release Pruv compiler, Rust, Clang and Node. Git mode uses `LAIR_REPO` or
`~/Projects/lair`. Use `--lair-copy <tree>` with the pinned file at
`src/renderer/pane-sets-overview.ts`. Both modes hash the whole source.
`--oracle-only` runs the original JavaScript and mutation witnesses.

The checked public entry adds a count range guard beyond the hand Rust
leaf. The structure gate precludes smoke timing of this checked entry.
