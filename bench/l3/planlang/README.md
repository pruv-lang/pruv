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

Performance is a smoke measurement, PC Linux, 11 rounds, Pruv/hand time ratio:

| Cell | rs/rust | rs/llvm |
|---|---|---|
| `plan_problem-L` | 7443x | 8919x |
| `plan_problem-L-long-scans` | 3.193x | 3.027x |
| `plan_problem-M` | 1.576x | 1.817x |
| `previous_language-L` | 1.474x | 1.545x |
| `previous_language-M` | 0.997x | 0.979x |

The `plan_problem` cost comes from entry checks (LMAPEK-P1, LMAPEN-P1). Hand Rust is O(1) in `plan_problem-L`, so that ratio measures the entry checks. The cause of the `previous_language-L` ratio is open. Cells over 1.0x are owed to REMEAS-n.

A host without `~/Projects/lair` must pass `--lair-copy <dir>`, where the directory holds the Lair files listed above at `85998d42`.
