# Archive paging

`read_rows_new` validates the input columns once and stores them in `ReadRows`. `plan_read` borrows
the record. Each lane constructs it once inside each timed round, including the cost of preparing
owned inputs. The same record is borrowed for each page in the round. The sealed record entry uses
the Rust backend. Earlier measurements below describe the previous entry shape.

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

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan_read | 5.611 (5.465-6.274) | over hand in every run |
| rs/rust | cut_piece | 0.738 (0.728-0.852) | at or under hand |
| rs/rust | page_tail | 1.039 (1.015-1.066) | over hand in every run |
| rs/llvm | plan_read | 5.628 (5.214-5.808) | over hand in every run |
| rs/llvm | cut_piece | 0.761 (0.750-0.795) | at or under hand |
| rs/llvm | page_tail | 0.689 (0.603-0.711) | at or under hand |
