# Archive paging

Hand Rust and Pruv ports of the paging constants, byte cuts, read planning,
page tails, count selection, source metadata, and optional field presence
from Lair `0441a2dc` (`src/backend/migrate/archive-db.ts`).

`plan_read` consumes sorted unique sequence numbers, flat message bytes, and
cumulative ends. It returns `[seq, from, taken, cut]` per message followed by
`[next_offset, next_from, more]`. `cut_piece` returns `[end, cut, stop]`.
`row_flags` uses bits 0 and 1 for creation and update timestamps.
`source_flags` uses bits 0 and 1 for the end timestamp and error code.
`model_flag` returns 1 for a present model.

SQL, blob extraction, lossy decoding, JSON parsing, archive setup, row
metadata, and missing conversation heads stay with the host. The counts
interface takes integer values. The host supplies parsed type flags, ordered
sequences in [-2^53, 2^53), and numeric inputs as integers. The read planner
limits the row count so its output fits a Pruv vector.
`page_tail` requires `offset <= 2^53 - 100`, so the sum stays exact as a
JavaScript number.

From the repository root, set `PRUVC_RS` to the built compiler and run:

```sh
python3 -B bench/l3/archpage/run.py --only judge
python3 -B bench/l3/archpage/run.py --only mutants
python3 -B bench/l3/archpage/run.py --only perf --sizes 10000,100000,1000000 --rounds 9
```

The judge needs Node with `node:module.stripTypeScriptTypes`. Use
`--lair-copy DIR` to read the pinned file from a supplied checkout. Both
backends verify the contracts and keep the run-time `requires` checks of the
pub entries. Build and fixture files are temporary and stay inside this
directory. `PRUV_CLANG` can select the LLVM toolchain.

Perf cells: `plan_read` pages through the whole conversation (default 10,000
messages), `cut_piece` runs with 200 bytes left of the budget (with and
without a newline), `page_tail` is a call loop.
