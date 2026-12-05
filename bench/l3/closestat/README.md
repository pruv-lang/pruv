# LMAP-GL close status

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
