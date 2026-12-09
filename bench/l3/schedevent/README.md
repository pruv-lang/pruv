# schedevent: Lair schedule event and failure verdicts

A port of the whole of Lair `src/logic/schedule-details.ts` (26 lines, Lair commit `dc75b4738`).
- The PC schedule panel (`renderer/schedule-list.ts`) and the phone schedule projection (`remote/phone-shapes.ts`) both call it.
- The port has hand Rust (`hand/schedevent.rs`) and Pruv (`root.pruv`). Both have the same fns in the same order; structure differences: 0.

## Pieces

| Lair (l) | fn | what |
|---|---|---|
| `scheduleRunEvent` (l9-14) | `schedule_run_event(repeat_is_github, has_github, first, has_latest) -> Option<RunEvent>` | `Pending` is `{event: pending[0], pending: true}`, `Latest` is `{event: latest, pending: false}`, `None` is `null`. `first` is the truthiness of `pending[0]`. |
| `scheduleFailureUnseen` (l20-26) | `schedule_failure_unseen(local, script, last_result: Option<RunResult>, fail_seq, seen_fail_seq) -> bool` | Local and script jobs pass only on `Fail` or `Timeout`; other schedules pass when `fail_seq > seen_fail_seq`. |

## Shape

| before (pin `cabeafa5`) | now (pin `dc75b4738`) |
|---|---|
| `schedule_run_event_kind(.., pending_count: i64, first_truthy, ..) -> i64` (0 / 1 / 2) | `schedule_run_event(..) -> Option<RunEvent>`; `pending_count` dropped (a truthy `pending[0]` implies a non-empty list) |
| `schedule_failure_unseen(local, watch, Option<String>, ..)` | `schedule_failure_unseen(local, script, Option<RunResult>, ..)` |
| `is_failure_word(&str)` over `fail` / `timeout` / `unobservable` | a `match` on `Fail` / `Timeout`; `unobservable` no longer counts |
| `schedule_failure_unseen_pair(.., has_result, result_text, ..)` | removed (it worked around LG-OPT-STR, now closed) |

`RunResult` is `Okay, Empty, Fail, Timeout, Other`. The first variant is not called `Ok` because that is a parse error in Pruv (LMAPPLAN131-G1).

What the host does:
- Maps `localState?.lastResult` to `RunResult`; any string outside `SCHEDULE_AUTO_RESULTS` (such as a stored `unobservable`) is `Other`.
- Reads `failSeq ?? 0` and `seenFailSeq ?? 0` as `i64`. JS compares them exactly only within 2^53; the cases stay in that range.
- Rebuilds `{event, pending}` from `RunEvent` (LMAPAH-G1: no struct result holding a host record).

The contracts give the exact result of every branch of both fns. No `requires` is used.

## How to run

```
python3 bench/l3/schedevent/run.py --only cases    # Node judge on Lair dc75b4738 vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/schedevent/run.py --only mutants  # string edits of root.pruv (rs/rust)
python3 bench/l3/schedevent/run.py --only perf --rounds 9
```

`PRUVC_RS` picks the pruvc binary; `--lair-copy DIR` reads the source from a folder instead of the Lair repo. The judge asserts the source lines by number, first line and sha256 prefix.

## Results (2026-12-10, PC Linux)

- **Cases:** 5,295 (3,000 random, 481 fixed with control characters, quotes, line separators, every flag pair with and without state, and absent values). 0 differences on `rs/rust` and `rs/llvm`.
- **Mutants:** 15 of 15 rejected by the verifier: `event_not_github`, `event_no_github`, `event_first_or_latest`, `event_pending_as_latest`, `event_latest_as_pending`, `event_tail`, `fail_dropped`, `timeout_dropped`, `other_counted`, `rest_true`, `script_ignored`, `local_ignored`, `local_and_script`, `seq_ge`, `seq_reversed`.

Perf smoke (9 rounds, not counted; ratio = Pruv / hand; allocations and peak heap are 0 on both sides in every cell). M is 100 schedules x1000, L is 100,000 schedules.

| back end | event M | event L | opt M | opt L |
|---|---|---|---|---|
| rs/rust | 0.99 | 0.99 | 0.95 | 1.04 |
| rs/llvm | 2.13 | 0.36 | 1.05 | 0.21 |

rs/llvm `event`: Pruv takes about the same time per call in M and L (about 1 ns), while hand Rust is about 6 times faster on the repeating M data than on L. That points to a fixed cost in the Pruv path (the `Option<RunEvent>` result goes through a two-word out array and is decoded by the host binding) against branches in hand Rust that the predictor learns on M. Inferred from the timings and the IR, not profiled. GAPS rows LMAPXO-P1..P3; counted perf is owed.
