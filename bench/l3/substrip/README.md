# Sub-session strip

Port of the pure decisions in Lair commit `8bd72631`, from
`src/renderer/sub-session-strip.ts` lines 25–37, 40–52, 60–67, 75–77, 80–83,
and 86–109. `lair-lines.ts` holds those exact excerpts. The runner extracts
the same numbered lines from the pinned source and the Node judge asserts
each line before loading the excerpt with stub host dependencies.

| Entry | Boundary |
| --- | --- |
| `child_rows` | Stable list indexes for a non-empty parent, excluding temporary sessions. Missing parents become empty strings. A parallel-array length mismatch returns an empty vector. |
| `attention_mask` | The four recognized kinds map to bits 1, 2, 4, 8. Empty session IDs, unrecognized kinds, and missing session IDs contribute no bits. A parallel-array length mismatch returns zero. |
| `worktree_pick` | The last matching record wins, including matches on empty IDs. Missing records return −1. |
| `sub_running` | Running, stopping, or compacting. |
| `mergeable` | Existing worktree record in the root and at the ready stage. |
| `chip_state` | Six boolean arguments in order: asking, open question, compacting, summarizing, attention list present, worktree list present. The mask is ignored when attention is missing. A positive merged length counts only when worktrees are present. Counts are zero for absent values and use nonzero numeric truthiness. |

The code tables in `root.pruv` and `hand/substrip.rs` define the status,
kind, stage, attention bits, dot, and text codes. The host decodes
`dot * 100 + text_key` and supplies the original delegating count to
`delegPlain`. The host owns WeakMap caches, snapshots, localization, DOM,
menus, `hasBrowserWait`, and `worktreeRecord`, including its
`summary.worktreeId &&` guard. It also handles a missing mergeable record.
Both implementations compare UTF-8 strings directly. The judge uses
Unicode scalar text representable by Rust strings.

## Running

Use Node 22.15+ or a newer Node with `stripTypeScriptTypes`, Python 3,
Rust, and the repo's normal Pruv toolchain. Use a clang compatible with
the installed Pruv LLVM toolchain for the LLVM lane.

```sh
python3 bench/l3/substrip/run.py --lair-copy /path/to/pinned-source
python3 bench/l3/substrip/run.py --only cases --lair-copy /path/to/pinned-source
python3 bench/l3/substrip/run.py --only mutants --lair-copy /path/to/pinned-source
python3 bench/l3/substrip/run.py --only perf --rounds 5
```

The copy must contain the full file at
`src/renderer/sub-session-strip.ts`. With no copy, the runner reads the
commit using `git show` from the local Lair checkout. `--hand-only`
compares Node and hand Rust without a Pruv compiler. Set `PRUVC_RS` to
select a compiler. The runner also detects a build in
`bench/l3/substrip/work/target/release/pruvc`. It puts all generated files
under `work/`.

Cases exercise the chip precedence grid and mixed counters, missing and
empty IDs, Unicode equality, duplicates, guards, and seeded random data.
`--seed` and `--random` control random generation. Mutants count as killed
by a verifier rejection or a result difference against Node. Perf reports
median time per 12,000 calls with hand and Pruv alternating order each
round. The chip cell uses mixed flags and the two collection cells use
200 input rows. The runner reports an incomplete backend as a nonzero
exit.

## Contracts and backend bindings

The child result contract checks index range, strict order, matching parent,
temporary exclusion, and completeness. The worktree contract covers both a
miss and the last matching row. The attention contract covers the mask
range and the exact presence of each recognized bit. Chip results have an
exact postcondition for every branch with its precedence guard.
`sub_running` and `mergeable` use boolean equality for both directions.
There are no caller preconditions.

Hand Rust borrows string and scalar slices and indexes them with `usize`.
Pruv uses borrowed `Vec<String>` parameters, borrowed scalar slices, and
`i64` indexes. The Rust backend binds a Pruv `Vec<String>` parameter as
`&Vec<String>`. The LLVM host binding carries collection arguments through
the typed ABI and returns an owned buffer for child rows. The harness
consumes that buffer through a slice while it is live. The timing includes
the host binding and result disposal.
