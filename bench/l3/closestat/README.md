# LMAP-GL close status

`ending_rows_new` validates the input columns once and stores them in `EndingRows`. `ending` borrows
the record. Each lane constructs it once inside each timed round, including the cost of preparing
owned inputs. The ending count borrows the validated turn and run columns. The sealed record entry
uses the Rust backend. Earlier measurements below describe the previous entry shape.

`hand/closestat.rs` and `root.pruv` use the same borrowed columns and loops. The four
entries implement ending runs, the active total, temporary sessions, and stricter
approval overrides. The host flattens session ranges and converts JavaScript
truthiness to flags before calling them. Neither implementation allocates in the
entries. Ending scans each non-compaction range backward to the last matching ID.
Both other counting loops are linear in their input column lengths.

The Node output judge executes the embedded TypeScript from Lair commit
`85998d42` (`src/backend/close-status.ts` and `src/logic/approval-override.ts`).
It asserts every source line against the supplied copy or the commit exported
from the local Lair checkout when available. The embedded source also runs
standalone on hosts without Lair. Use Node 22.13 or later.

From the repository root, run:

```sh
python3 bench/l3/closestat/run.py
python3 bench/l3/closestat/run.py --only cases --hand-only
python3 bench/l3/closestat/run.py --make-lair-copy /path/to/copy
python3 bench/l3/closestat/run.py --lair-copy /path/to/copy
```

Set `PRUVC_RS` to select an existing compiler and `PRUV_CLANG` to select clang.
The runner compares both back ends with the oracle, checks mutations against
rs/rust, and alternates hand Rust and Pruv for the performance smoke cells.
Use `--only cases|mutants|perf`, `--seed`, `--random`, or `--rounds` to select
work. Timing has no pass threshold. Timings include generated entry wrappers;
both back ends check Vec<String> arguments per call.

`active_total`, `temporary_count`, and `stricter_count` have exact result
contracts. For `ending`, the verifier could not establish the exact prefix
count with the nested last-match predicate. Its contract proves the range and
whether the count is positive, using the full last-match predicate. The
differential tests compare the exact result.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | ending M | 1.113 (1.100-1.132) | over hand in every run |
| rs/rust | temporary_count L | 1.000 (1.000-1.002) | noise band (under median) |
| rs/rust | stricter_count L | 0.753 (0.742-0.756) | at or under hand |
| rs/llvm | ending M | 1.552 (1.545-1.606) | over hand in every run |
| rs/llvm | temporary_count L | 2.905 (2.900-2.908) | over hand in every run |
| rs/llvm | stricter_count L | 0.743 (0.723-0.757) | at or under hand |
