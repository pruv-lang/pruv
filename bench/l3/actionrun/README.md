# Action runner judgements

Port of the pure judgements in `src/backend/automation/action-runner.ts` at Lair `fc7754176`. Hand Rust is `hand/actionrun.rs`, Pruv is `root.pruv` (same functions and types, in the same order). The Node judge (`judge.mjs`) builds `lair.ts` from the pinned file (stub header, then the exact source lines, asserted by line range and sha256) and drives the real `pump` / `launch` / `settle` / `stop` / `comeBack` / `commit` / `closeUnsaved` / `runTrace` code with fake deps and fake timers, then classifies the observed calls into the port's enums and records. Both back ends (rs/rust, rs/llvm) are compared with hand Rust and the judge.

## Pieces (Lair lines)

| Entries | Lair lines |
|---|---|
| `retry_later_ms`, `trace_steps`, `manual_cause`, `run_cause` | 7, 24, 192, 240, 368 |
| `trace_plan`, `trace_start`, `trace_n` (`runTrace`) | 26-42 |
| `commit_plan`, `commit_report` (`commit`) | 138-162 |
| `close_unsaved_plan` (`closeUnsaved`) | 165-171 |
| `pump_gate`, `pump_hold`, `pump_ready`, `pump_head` (`pump`) | 177-212 |
| `arm_plan` (`arm`) | 215-225 |
| `launch_ready`, `launch_head`, `launch_tail`, `launch_keep`, `run_result`, `crash_keep`, `crash_attempts`, `finally_plan` (`launch`) | 228-287 |
| `settle_exhausted`, `settle_kind`, `settle_state`, `retry_after_ms`, `first_differs`, `failed_step_n`, `judge_mask` (`settle`) | 289-348 |
| `stop_plan`, `gen_bump` (`stop`) | 350-363 |
| `come_back_verdict` (`comeBack`) | 373-384 |
| `fold_pump`, `fold_settle`, `fold_both` (M), `fold_sequence` (L) and their helpers | bench only, no Lair counterpart |

Shapes: states, results, causes and verdicts are fieldless enums; the plans are records of named bools (`CommitPlan`, `JudgeLines`, `TracePlan`, `FinallyPlan`, `CloseUnsavedPlan`, `StopPlan`, `StateSet`); absent values are `Option`; counts, generations and indexes are `usize`; millisecond times stay `i64`. Packets exist only in `harness.rs`.

One language-forced difference: `come_back_verdict` takes `Option<&str>` in hand Rust and `Option<String>` (read parameter) in Pruv, because `Option<str>` is refused (GAPS LMAPAAE-G1, LMAPADZ-G1). `match` stands where hand Rust uses `unwrap_or` / `is_some` (`is_some` is contract-only, LMAPAAS-L1).

The host keeps: timers, the slot / epoch / cache / dryRun maps, `AbortController`, the deps object, `taskOpsExchange`, `guard`, `changed()`, engine IO and every `Date` call (it passes milliseconds as numbers; `Date.parse` NaN is mapped to 0 by the host). Trace and judge-evidence text, including the note (Lair keeps it whole), stays on the host (LMAPIW-P1); the judge asserts that long notes reach the event and the trace unchanged.

## Running

The judge reads the pinned file with `git -C $LAIR_REPO show` (default `~/Projects/lair`). On a machine without that object, pass a folder with the pinned `action-runner.ts` (or `src/backend/automation/action-runner.ts`) as `--lair-copy`; keep it untracked and delete it afterwards.

```sh
python3 run.py
python3 run.py --only structure
python3 run.py --only hand
python3 run.py --only cases --backend llvm
python3 run.py --only mutants
ACTIONRUN_PC_LINUX=1 python3 run.py --only perf --rounds 9 --reps 20
```

Structure check: every function (name and parameter names, in order), every type (fields / variants) and the `while` count are equal between hand and Pruv. 27 mutants (orders, `>` vs `>=`, `+ 1`, caps, variant maps, record fields, id compares) must each be killed by a proof failure or a judge difference. Perf cells: `fold_both_M`, `fold_sequence_L`, `pump_head_tiny`, `settle_kind_tiny`; time, allocations, peak heap and max RSS; smoke only.

## Results

PC Linux (WSL), seed 1: 11064 cases, hand Rust and Pruv on rs/rust and rs/llvm all 0 differences. Fixed cases: 7 rows (`unchanged` with and without time-out; commit of a saved closed + unchanged event with the runner open / closed, closed + done, pending, no work) and 11 judge-side whole-note checks (0 / 1 / 500 / 501 / 2000 characters, ASCII and Hangul, and an emoji across the old 500 limit). Mutants 27/27 killed (25 by proof, 2 by the judge). Structure: 55 functions, 17 types, 5 loops, 0 differences.

Smoke, 9 rounds, median paired Pruv / hand time (not a counted measurement). Max RSS is 1.000x in every cell.

| Cell | rs/rust | rs/llvm | Allocations per call (hand / Pruv) |
|---|---|---|---|
| `fold_both_M` | 0.870x | 0.934x | 0 / 0 |
| `fold_sequence_L` | 0.871x | 0.789x | 0 / 2 (4 B peak heap, the two ids) |
| `pump_head_tiny` | 1.162x | 1.228x | 0 / 0 |
| `settle_kind_tiny` | 0.674x | 0.998x | 0 / 0 |
