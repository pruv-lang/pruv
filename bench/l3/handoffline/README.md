# Handoff and compaction lines

The reference is Lair commit `8bd72631`, file
`src/renderer/panels/text-panels.ts`. The judge pins the exact lines for
`charsLabel`, `handoffSummary`, `tokenLabel`, and `compactionSummary`.
It executes those bodies with deterministic host fakes and decodes the parts
from their output, including the formatter that produced each numeric label.

- `hand/handoffline.rs` is the hand port. `root.pruv` and `pruv.json` are
  the corresponding Pruv module with numeric, plan, and borrowed-view contracts.
- `judge.mjs` emits the JSON case list. `harness.rs` runs each port and
  measures the three timing cells. `run.py` checks structure, builds the
  selected lanes, compares results, and runs mutants or timing rounds.
- The host owns `engineName`, `fpText`, `wireLocal`, locale formatting,
  `formatElapsed`, and the DOM. It supplies engine names and restart reason
  text, and passes the localized failure text or fallback to `failure_line`.
  An absent handoff record is also handled by the host.

## Plan encoding

A vector consists of part codes followed by the payload shown below. A dash
means zero payload numbers. A label is `payload * 4 + kind`. Kind 0 stores
the plain count, kind 1 stores the original count for compact formatting, and
kind 2 stores rounded tenths of 10,000. Label, token, and duration inputs are
integers in 0..=10^15. Compaction status 0 through 4 maps to running,
interrupted, unknown, failed, and completed.

| Code | Part | Payload |
| --- | --- | --- |
| 1, 2, 3, 4 | recovered, restart, delta, full | - |
| 5 | turns | count |
| 6 | restartTurns | turns, documents |
| 7 | hasSummary | - |
| 8, 9 | decisions, attachments | count |
| 10 | chars / charsMan | encoded label |
| 11 | omittedSummary | omitted |
| 12 | omittedPartial | omitted, covers |
| 13 | omitted | omitted |
| 14 | clipped | - |
| 20, 21, 22, 23 | restartRunning, restartInterrupted, restartUnknown, restartFailed | ai (0/1) |
| 24, 25 | restartDoneAi, restartDone | - |
| 26 | restart reason | - |
| 27 | priorTurns | count |
| 28 | engineSummary | - |
| 29 | docs | count |
| 30, 31, 32, 33, 34 | summaryRunning, summaryInterrupted, summaryUnknown, summaryFailed, summaryDone | - |
| 35, 36, 37, 38, 39 | running, interrupted, unknown, failed, done | auto (0/1) |
| 40 | standalone engine name | - |
| 41 | tokens | encoded pre and post labels |
| 42 | elapsed | rounded seconds, minimum 1 |

## Differences and verification

- KD-1: If the 4000-unit limit lands between the surrogates of one scalar,
  JavaScript retains the high surrogate. The port returns the longest
  valid borrowed UTF-8 prefix. The judge checks both expectations. LF ends
  the line, so CR remains when it precedes LF.
- LLVM host entry bindings lack borrowed string results (SPEC R-6f-7).
  The LLVM lane exports the same scanner's byte count and borrows the
  prefix in the Rust harness. The Rust lane covers the native borrowed ABI.
- The judge covers full part order and payloads, status/flag combinations,
  formatting boundaries, missing versus zero values, and exact UTF-16 cut
  positions. 43605 cases, 0 unexplained differences on rs/rust and rs/llvm;
  four mutants killed on each lane.
- `failure_line` counts units on lead bytes only in one walk; there is no
  inner continuation loop. The contract pins the length bound, the absence of
  LF and non-emptiness; prefix identity is checked by the harness (borrowed
  pointer and `starts_with`), since contracts cannot call `eq_range`.
- Hand Rust uses `Vec::with_capacity`, matching the verified
  `vec_new` + `vec_reserve` lowering on rs/rust.

## Running

From the repository root with the supplied Lair copy:

```sh
node bench/l3/handoffline/judge.mjs --lair-copy /path/to/lair-copy
python3 bench/l3/handoffline/run.py --only hand --lair-copy /path/to/lair-copy
PRUVC_RS=/path/to/pruvc python3 bench/l3/handoffline/run.py --smoke --lair-copy /path/to/lair-copy
```

Without `--lair-copy`, the judge uses `git show` in `LAIR_REPO` or
`~/Projects/lair`. The hand lane runs cases and four mutations with Rust
only. The full run includes rs/rust and rs/llvm (requires Clang for LLVM).
Use `--only judge|hand|cases|mutants|perf` to select work,
`--seed` and `--random` to control generated cases, and `--rounds` for
timing repetitions. `--smoke` includes a single timing round with a full
run or a hand-only run. Timing covers a small completed compaction with tokens, a handoff
with every optional part, and a long failure line. It alternates lane
order by round and reports output checksums and allocations per call.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | compaction-tiny | 0.375 (0.359-0.380) | at or under hand |
| rs/rust | handoff-M | 1.011 (1.000-1.018) | noise band (over median) |
| rs/rust | failure-L | 1.000 (0.996-1.003) | noise band (under median) |
| rs/llvm | compaction-tiny | 1.134 (1.113-1.150) | over hand in every run |
| rs/llvm | handoff-M | 0.662 (0.649-0.665) | at or under hand |
| rs/llvm | failure-L | 0.999 (0.994-1.008) | noise band (under median) |
