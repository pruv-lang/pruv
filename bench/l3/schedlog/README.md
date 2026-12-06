# Schedule local log

This bundle ports pagination and visible-row planning from Lair commit `8bd72631`,
`src/renderer/schedule-local-log.ts`. The Pruv workspace base is `901fe8c7`.

| Lair piece | Port |
| --- | --- |
| `keyOf` (138), `timeOfLog` (141) | Host encodes keys and timestamps |
| `mergeFirst` (146–153), `mergeMore` (155–159) | `merge_first_plan`, `merge_more_plan` |
| `heldFrom` (187–190), `floorOf` (193–197), `visibleRows` (199–209) | `held_from`, `floor_of`, `visible_rows` |

The host passes literal UTF-8 keys in a joined string and the exclusive byte
end of each key. Adjacent ends may be equal for an empty key. Run keys use
`run-` plus `startedAt`, gap keys use `gap-` plus `fromAt`, and effects use
their IDs. The set borrows the key slices. Page plans list the selected row
indexes followed by the next offset and a 0/1 presence flag. An absent offset
is encoded as zero. The first-page plan selects an old suffix after the last
overlap. The additional-page plan checks membership against the old page
only, so repeated fresh keys in the new page are retained.

Run timestamps come from `endedAt`, gap timestamps from `toAt`, and effect
timestamps from `at`. The host performs `Date.parse` and supplies valid i64
milliseconds. Invalid JS dates and ill-formed UTF-16 strings are outside the
input domain. There are no known differences within that domain. The error
flag corresponds to a nonempty error string. A run's row code is its index;
an effect's code is its index plus the run count. For all rows, the bottom-up
stable merge sort follows `bench/l3/clipnotice`, adapted to compare the
timestamps of these codes. The effects-only route preserves input order.
Page requests, local summaries, and DOM rendering belong to the host.

## Running

Use Python 3, Node 22.13 or later with `stripTypeScriptTypes`, Rust, Clang for
LLVM, and a built `pruvc-rs`. Set `PRUVC_RS` for an existing compiler binary
outside the standard release path and `PRUV_CLANG` to select Clang.

```sh
python3 bench/l3/schedlog/run.py --lair-copy path/to/pinned-copy
python3 bench/l3/schedlog/run.py --lair-copy path/to/pinned-copy --only cases --hand-only
python3 bench/l3/schedlog/run.py --only perf
```

The pinned directory must contain `src/renderer/schedule-local-log.ts`
from the named commit. Without `--lair-copy`, the driver reads the file via
`git show` from the local Lair checkout. The judge checks each embedded source
line against the pinned file and evaluates the extracted module. It compares
each lane's plan exactly. The default runs boundaries, 500 seeded random
worlds, three mutants on each backend, and four smoke cells per backend.
`--only mutants` includes the baseline case check. `--backend` selects a
single backend; `--hand-only` runs the hand reference and optionally its
mutants. Smoke timings alternate which lane runs first in each round and
report median nanoseconds per call and the Pruv/hand ratio. These timings
are owed to REMEAS-n and carry no performance gate.

## Verification scope

The key-slice proofs need the per-end range, UTF-8 boundary, and monotonicity
preconditions. The visibility entry needs equal effect-column lengths and a
bound on the total row count. It has no per-timestamp or per-flag
precondition. Both implementations use the same loops, borrowed keys, and
allocation sites. In Rust, slice positions are `usize`, and the internal sort
accepts an unused floor argument to match the Pruv signature.

The contracts prove page-index bounds, suffix shape or increasing page
indexes, the documented short-page length boundaries, and both pagination
words. Visibility contracts prove row-code bounds, the exact output length,
the effects-only index sequence, and the inclusive floor in all-rows mode.

- The merge contracts do not prove key-based selection or its exact
  cardinality in general. In particular an empty new page in
  `merge_first_plan` and an empty old page in `merge_more_plan` are tested
  boundaries. Keeping the corresponding length invariants produced
  `verify/invariant_preserved: cannot prove loop invariant preserved` even
  when the key-set result length was bounded by the number of input keys.
  This is the empty-membership limitation in the LMAPFU-V1 / LMAPDT-G2 family.
- Non-increasing all-rows timestamps are tested. The block-order proof hit
  `verify/verify_unknown: solver gave up proving loop invariant preserved in
  crate::stable_order (canceled)`. A split merge proof also timed out when
  combining the sorted prefix with the merged block. Stable tie order and
  the exact retained row identities in all-rows mode are checked by the
  oracle and are outside the active proof.

## Local results

The pinned-copy run on PC Linux exited 0 and matched all 2,046 cases on hand
Rust, `rs/rust`, and `rs/llvm`. Both compiler lanes killed all three mutants:
the judge cases killed the first-overlap and right-first-tie mutants, and the
verifier rejected the exclusive-floor mutant.

| Cell | rs/rust | rs/llvm |
| --- | ---: | ---: |
| merge first, 50 + 50 | 1.341× | 0.601× |
| merge first, 500 + 500 | 0.745× | 1.347× |
| visible rows, 50 + 50 | 0.811× | 0.830× |
| visible rows, 500 + 500 | 0.690× | 0.948× |

These are smoke ratios from a loaded machine (PC Linux, 20 cores, 1-minute load
61.33, 9 rounds). No cell reached 1.5×. The two above-parity cells are owed to a
quiet remeasurement in REMEAS-n; there is no performance gate.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.2-2.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | merge_first 50+50 | 1.034 (1.013-1.053) | over hand in every run |
| rs/rust | visible_rows 50+50 | 0.815 (0.805-0.886) | at or under hand |
| rs/rust | merge_first 500+500 | 1.038 (1.030-1.046) | over hand in every run |
| rs/rust | visible_rows 500+500 | 0.887 (0.876-0.900) | at or under hand |
| rs/llvm | merge_first 50+50 | 0.527 (0.523-0.546) | at or under hand |
| rs/llvm | visible_rows 50+50 | 0.679 (0.669-0.681) | at or under hand |
| rs/llvm | merge_first 500+500 | 1.676 (1.152-1.710) | over hand in every run |
| rs/llvm | visible_rows 500+500 | 0.823 (0.821-0.828) | at or under hand |
