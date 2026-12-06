# Plan approval and previous answer language

Lair commit `85998d42` supplies the source for LMAP-GH.

- `src/backend/plan-approval.ts` lines 6–9 and 11–19 supply `latestPlanTurn` and `pendingPlanProblem`.
- `src/logic/answer-language.ts` lines 6–12 supply `previousAnswerLanguage`.
- `src/logic/records.ts` line 4 supplies `copiedTurn`. `src/shared/turn-parts.ts` line 47 defines `PlanStatus`.

The host supplies aligned ID, status, and copied slices. Status codes are `-1` for no plan and `0` through `3` for pending, approved, dismissed, and superseded. Set each copied flag with `Boolean(copiedFrom || imported)`. Language codes are nonnegative with `-1` for no applied language. The host maps plan problem codes `0` through `5` to success, missing plan, copied turn, dismissed plan, superseded plan, and non-pending plan, respectively.

Pruv requires each ID to be at most 2^40 UTF-8 bytes (LG-LLVM-DEBT-3). The functional contracts use ID equality in postconditions and the search invariant. LGCFD3-F1 limits runtime `string_eq` in rs/rust preconditions. The entry preconditions check lengths only.

Run `python3 bench/l3/planlang/run.py` from the repository root for structure, both backends against the asserted Lair lines, and five mutants. Select a stage with `--only structure|cases|mutants|perf`. Use `PRUVC_RS` to select an existing compiler, `--lair-copy` to read a source checkout, and `--random` (default 3000) and `--seed` to control generated cases.

On Linux, `--only perf --rounds 5` reports median Pruv/hand time ratios for smoke measurements. The two large plan cases exercise short scans and longer scans in both directions.

## Status

Tested on PC Linux:

- 3014/3014 cases pass on rs/rust and rs/llvm, for both hand Rust and Pruv.
- 5/5 mutants are killed by proof.
- Structure diff is 0. No known differences (KD) are recorded.

Performance after GAP-SEAL-1 (PC Linux, `run.py --only perf --rounds 11`, 3 runs, hand and Pruv alternated; ratio = Pruv / hand, range over the 3 runs). `plan_problem` takes a sealed `TurnIds` record built once by `turn_ids_new`, outside the timed entry. Memory is not measured by this harness.

| Cell | rs/rust | rs/llvm |
|---|---|---|
| `plan_problem-L` | 1.002-1.007 (noise) | 1.14-1.21 |
| `plan_problem-L-long-scans` | 0.85-0.87 | 1.25-1.27 |
| `plan_problem-M` | 1.02-1.04 | 1.12-1.14 |
| `turn_ids_new-L` (one-time constructor) | 1.02-1.05 | 1.09-1.11 |
| `turn_ids_new-L-long-scans` | 1.02-1.03 | 1.15-1.18 |
| `previous_language-L` | 1.45-1.50 | 1.49-1.50 |
| `previous_language-M` | 0.92-1.07 | 1.08-1.15 |

The entry checks no longer run per call: `plan_problem-L` went from 1.02 (rs/rust) and 1.42 (rs/llvm) before sealing to the values above, and `plan_problem-M` from 1.08/1.56. The remaining rs/llvm excess on tiny entries is the LLVM IR bundle (next compiler bundle). The `previous_language-L` ratio is untouched by this change and stays open. Cells over 1.0x keep their GAPS rows.

A host without `~/Projects/lair` must pass `--lair-copy <dir>`, where the directory holds the Lair files listed above at `85998d42`.
