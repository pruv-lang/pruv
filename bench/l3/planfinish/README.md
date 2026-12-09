# Plan finish values (planfinish)

Pinned Lair commit `dc75b4738`, files `src/backend/app-actions.ts`, `src/backend/app-action-create-session.ts`, `src/shared/i18n/wire.ts` and `src/shared/i18n/wire-work.ts` (the judge checks all four sha256 sums and asserts every cut line).

| Port | Source lines |
| --- | --- |
| `plan_finish(steps, e)` | app-actions.ts 2617–2661 (not-run rewrite, counts, `summaryIn`, `overall`, `names` / `namesEn`, `planEffect`, `titleArgs` / `planLine`, `planLineText`), 2680 (`completedSteps`) |
| `summary_in(c, said)` | app-actions.ts 2621–2627 (the counts) and 2628–2637 (`summaryIn`), `planAcceptedNote` (wire.ts 161–173, 182–184; wire-work.ts 379, 2789) |
| `small_summary(action, has_follow, total, has_result)` | app-actions.ts 2670 (`smallSummary`), app-action-create-session.ts 13 |
| private `lit`, `text_val`, `uint_val`, `cut`, `over`, `fit_val` | app-actions.ts 282 (`tx`), 298 (`clip`), 1041 (`planDefaultTitle`); helpers copied from updview / phonetext |

`plan_finish` returns the `JSON.stringify` text of the finish values in one pass into one reserved `String`: `statuses`, `doneCount`, `skippedCount`, `acceptedCount`, `allOk`, `state`, `failedStep` (when present), `summary`, `shownSummary`, `liveSummary`, `overall`, `effect`, `planLine {key, args}`, `planLineText`, `detail`, `completedSteps`. `summary_in` returns the plain summary text. `small_summary` returns the `bool`.

## Shapes

| Shape | Reason |
| --- | --- |
| `steps: Vec<EndStep>` with enum `SStatus`, `Option<Outcome>`, `Effect`; `PlanEnd { stop: Option<Stop>, failed_at: Option<usize>, … }`; counts `usize` | enum / `Vec<Struct>` / `Option` / `usize`, no sentinels. `u32` counts are not available (LMAPWB-G1). |
| `failed_step = failed_at + 1`, kept as is past 2^40 | Out of the judged range. |
| A failure with no failed step writes `undefined` in the text and `step: 0` in `planLine` | Matches Lair (`${failedStep}` and `failedStep ?? 0`). |
| `names`, `namesEn`, `titles` are built only when the plan finished | Lair reads them only then. |

## Out of the judged range (hand and Pruv agree; Lair differs)

- A count above `i64::MAX` writes no digits (`string_push_int` takes `i64`; LMAPWD-G2).
- A text that must be clipped but is longer than 1e6 bytes writes `""` (`cut` domain). In `plan_finish` the clipped text is `planLineText`, the plan title plus the summary plus every step title, so a plan with huge titles can reach it.
- `failed_at` of 2^40 or more gives `failedStep` and `planLine.step` one too small (`step_of` keeps it as is).
- `KD-TN1` is also tagged for a lone surrogate that is not cut (the judge normalises with `toWellFormed()`).

## Known differences

`KD-TN1`: `cut` counts UTF-16 units like Lair, but a cut inside a surrogate pair gives U+FFFD in Pruv and a lone surrogate in Lair. Cases that hit it are reported as known differences, not failures.

```sh
cd bench/l3/planfinish
python3 run.py --lair-copy /path/to/pinned/lair --rounds 9
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `plan_finish_S` (1e6), `_M` (1e5), `_L` (1e4), `summary_in_S` (1e6), `small_summary_S` (1e7).

## Mutants

`run.py` carries 70 text mutants of `root.pruv`; all are killed. Left out: `over_edge` and `cut_edge` (equivalent: the clip test and `cut` agree, so a changed edge writes the same text), `units_cont` (equivalent: byte 192 is never in a valid `str`), `step_guard` (not equivalent, but it only differs at 2^40, out of the judged range). The 500 clip of `liveSummary` is unreachable in the judge (the summary text is far shorter).
