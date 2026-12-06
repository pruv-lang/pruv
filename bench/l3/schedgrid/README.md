# LMAP-PY · schedgrid

This benchmark ports the pure scheduling decisions in Lair commit `15d7f777` to Pruv and hand-written Rust. The source excerpt is from `src/backend/automation/runner.ts`.

| Lines | Piece | Entries |
| --- | --- | --- |
| 15 | Minimum stall threshold | `stalled`, `wake_missed` |
| 68 | Automation result to effect result | `effect_code` |
| 70–71 | Period conversion and task specification equality | `period_ms`, `same_spec` |
| 73 | Advance to the next grid point | `grid_after` |
| 110–126 (116–117) | Rearm clamp and minimum timer target | `clamp_next`, `target_min` |
| 127–147 (136–137) | Timer stall test and grid advance | `stalled`, `grid_after` |
| 192 | Missed intervals for a gap | `missed_count` |
| 326–345 (333–336) | Wake gap tests and grid advance | `wake_covered`, `wake_missed`, `grid_after` |

## Step 0 redesign

- Closure state such as `task.next` and `task.seenAt` becomes explicit parameters and returned decisions. The host updates tasks, arms timers, and writes gap records.
- `Date.now()` becomes a host-supplied `now` parameter.
- An infinite period becomes `has_seconds=false`, with `period_ms` returning the sentinel `-1`. An infinite running timer target becomes `has_target=false`.
- Optional chains become field presence flags. The host converts `script.on` with `Boolean(script.on)`.
- String unions become `i64` codes. The host maps task kinds `local` and `script` to 0 and 1, and result names `ok`, `empty`, `fail`, and `timeout` to 0–3 in the order of `src/shared/schedule-lists.ts` line 11.
- `Math.floor` on doubles becomes division on nonnegative integers. The gap count handles nonpositive durations before dividing.
- The host formats `iso()` date text.

## Entries

Each entry returns an `i64`. Numeric arguments are `i64`, presence flags and normalized `on` fields are `bool`, and text arguments are borrowed `&str`.

| Entry | Result |
| --- | --- |
| `effect_code(result_code)` | 2 for timeout (unknown), 1 for fail (failed), 0 for all other codes (done). |
| `period_ms(has_seconds, seconds)` | Present whole seconds multiplied by 1000, or −1 for absence. Present seconds are bounded to ±10⁹. |
| `same_spec(…)` | 1 when kind, optional URL, optional profile, normalized `on`, command, timeout, cwd, and optional seconds match, otherwise 0. The order follows the 22-parameter signature in `root.pruv`. Two absent values compare equal regardless of the supplied placeholders. An absent string differs from a present empty string. Both implementations compare borrowed strings without allocation. |
| `grid_after(next, period, now)` | Returns `next` if it is ahead of `now`. Otherwise returns the first grid point in `(now, now + period]`. |
| `clamp_next(next, now, period)` | Pulls a timer more than one period ahead back to `now + period`. |
| `target_min(has_target, target, candidate)` | Returns the candidate for an absent target and the smaller time otherwise. |
| `missed_count(from, to, period)` | Counts complete intervals in a positive gap, or returns 0 for a nonpositive gap. |
| `stalled(now, next, period)` | 1 when lateness strictly exceeds the larger of two periods and 10,000 ms. |
| `wake_missed(has_since, now, seen_at, period)` | 1 when a suspension was recorded or time since the last observation strictly exceeds the stall threshold. |
| `wake_covered(has_stall, stall_at, has_since, since, now)` | 1 when a stall was recorded at or after the suspension time, using `now - 60000` as the cutoff when suspension time is absent. |

Judged time inputs are in 0–10¹⁵ ms and positive period inputs are in 1–10¹² ms. The hand port uses plain `i64` arithmetic. The scheduling kernel has no byte walks, so LMAPHE-S1 does not apply. The case harness decodes text outside the entries.

## Known differences

| Row | TypeScript | Port and host contract |
| --- | --- | --- |
| KD-1 | Times and periods are doubles, and `gridAfter` floors the quotient. | The host supplies whole milliseconds. The integer quotient selects the same grid point in the judged range. |
| KD-2 | Seconds can be fractional or carry `NaN` or `Infinity` as numbers. | The host handles fractional and non-finite seconds. `period_ms` receives whole seconds or absence. |
| KD-3 | Zero or negative periods can yield `Infinity`, `NaN`, or a non-forward grid point. | The host guards scheduling arithmetic with `period > 0`. |
| KD-4 | `Math.floor` rounds a negative gap quotient down before clamping it to zero. | The `to <= from` branch returns zero directly. |

## Run

The source tree passed to `--lair-copy` must contain the runner at its original relative path. Node checks every pinned line against that file before stripping TypeScript annotations and evaluating the helpers and copied expressions in a VM. The judge covers strict comparison boundaries, exact grid multiples, reverse gaps, range edges, optional-field distinctions, and deterministic random cases.

```sh
python3 bench/l3/schedgrid/run.py --lair-copy <dir> --hand-only
python3 bench/l3/schedgrid/run.py --lair-copy <dir> --backend both --pruvc <compiler>
python3 bench/l3/schedgrid/run.py --only perf --backend both --rounds 5 --pruvc <compiler>
```

The default runs cases, mutants, and performance. Use `--only cases|mutants|perf` to select one phase. LLVM uses `tests/llvm_lto.py` via `llvm_lto.host_objects`. The six mutants cover grid advancement, clamp output, gap clamping, stall threshold, cwd equality, and inclusive wake coverage. Changing the clamp comparison from `>` to `>=` would produce the same value at equality, so the clamp mutant changes the clamped value by one millisecond.

## Performance smoke

- `grid_after M` and `missed_count M` each use one million deterministic random time and period tuples.
- `same_spec tiny` calls the wide borrowed-string entry once per case. Related off-gate shapes are recorded in LMAPJE-P1, LMAPKR-P1, and LMAPLG-P1. All smoke cells are off-gate.
- The harness lists the cells with `cells` and runs one cell and implementation with `perf <rounds> <cell> <impl>`. Quote cell names containing spaces. Each child reports median ns per call and a checksum.
- The driver runs three pairs per cell and backend, alternating which implementation starts first. Each run has its own process. The table reports the median of the three time measurements and the largest child peak RSS from `wait4`, normalized to KiB. Ratios are Pruv divided by hand. Checksums must agree across all six children.

Smoke, PC Linux, 5 rounds, median of 3 alternating hand/Pruv pairs (ratio = Pruv / hand; RSS equal in every cell).

| Cell | Backend | Hand ns | Pruv ns | Time ratio | Hand RSS KiB | Pruv RSS KiB | RSS ratio |
| --- | --- | --- | --- | --- | --- | --- | --- |
| grid_after M | rust | 6.93 | 6.89 | 0.995 | 25280 | 25280 | 1.000 |
| same_spec tiny | rust | 3.09 | 2.03 | 0.657 | 8952 | 8952 | 1.000 |
| missed_count M | rust | 5.96 | 5.17 | 0.868 | 25280 | 25280 | 1.000 |
| grid_after M | llvm | 4.60 | 5.09 | 1.108 | 25280 | 25280 | 1.000 |
| same_spec tiny | llvm | 1.67 | 1.73 | 1.037 | 9076 | 9076 | 1.000 |
| missed_count M | llvm | 4.59 | 4.72 | 1.030 | 25280 | 25280 | 1.000 |

Cells over 1.0x are all rs/llvm (cross-object tiny entry call, LMAPJE-P1 / LMAPHB-P1 family) and smoke only, owed to REMEAS-n; each has a GAPS.md row (LMAPPY-P1..P3).
