# Schedule marks

This piece ports the selection, mark kind, and grouping logic of
`src/logic/schedule-marks.ts` at Lair commit `2572645e`.
`hand/schedmarks.rs` and `root.pruv` use the same passes, allocations,
borrowed lookups, and owned key copies. Both group entries share the
first-seen numbering and stable counting sort. The linked pass uses one
additional map to retain the first occurrence of each group/schedule pair.

- `pick` returns `[source, runIndex]`. Sources 0–3 mean none, same, last,
  and run. Only source 3 supplies a run index. Run flags equal 1 exactly
  for live runs with nonempty session IDs.
- `mark_kind` returns 0 for same and 1 for new.
- The group result starts with one group number per schedule, or -1 for a
  skipped schedule. The suffix contains member indices in ascending group
  order and input order within each group. Read a group's key from its
  first member and identify the group of any member from the header.
  Linked duplicates retain their group number in the header.
- The host evaluates liveness, supplies local/script exclusions, copies
  mark fields, and builds menu entries. Done schedules remain eligible
  for linked membership.

Run from the repository root with Python 3, Node with
`stripTypeScriptTypes`, rustc, clang, and the repository's pruvc-rs.
The driver accepts `--only cases|mutants|perf`, `--random`, `--seed`,
`--rounds`, and `--lair-copy`.

```sh
python3 bench/l3/schedmarks/run.py
python3 bench/l3/schedmarks/run.py --lair-copy /path/to/lair-source-tree
```

On Linux, supply the pinned file as
`src/logic/schedule-marks.ts` inside the source tree passed to
`--lair-copy`. A local `lair-copy/` inside this piece is also accepted.
Keep that copy untracked. The judge checks all source bytes against the
pinned Git blob, then runs the real TypeScript function. It compares both
packed layouts and the reconstructed maps and menu entries.

KD-1: mismatched column lengths return an empty vector under the host
contract. The TypeScript function takes schedule objects with no parallel
columns. Pruv's vector limit requires at most 2^39 schedules for matching
columns, allowing room for a header and an equally long suffix. Text
crosses the host boundary as UTF-8.

The build is checked on both back ends. The group entries pin the result
length to the header plus the number of grouped rows (header values `>= 0`;
`group_linked` has at most that many members), the skip rows to -1, and the
member indices to `0..n`. The counting sort is proved with counts of the rows
below each group number (two erased `lemma fn`s), because a `sum` over the
per-group counters would need induction facts. Mutants that the contracts do
not cover (duplicate removal) are killed by the judge.

Smoke cells measure one call per round for each grouping operation
(100,000 schedules, 5,000 conversation IDs, repeated schedule IDs in the
linked cell) and 100,000 calls per round for pick (50 runs each).
The driver alternates lane order and reports medians in milliseconds.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | group_marks | 1.090 (1.070-1.164) | over hand in every run |
| rs/rust | group_linked | 1.035 (1.024-1.044) | over hand in every run |
| rs/rust | pick | 1.017 (0.998-1.034) | noise band (over median) |
| rs/llvm | group_marks | 1.036 (0.945-1.140) | noise band (over median) |
| rs/llvm | group_linked | 1.066 (1.025-1.094) | over hand in every run |
| rs/llvm | pick | 0.827 (0.792-0.840) | at or under hand |
