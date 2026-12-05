# schedevent (LMAP-CK): Lair schedule event and failure verdicts

A port of the whole of Lair `src/logic/schedule-details.ts` (26 lines, Lair commit `cabeafa5`).
- The PC schedule panel (`renderer/schedule-list.ts`) and the phone schedule projection (`remote/phone-shapes.ts`) both call it.
- The port has hand Rust (`hand/schedevent.rs`) and Pruv (`root.pruv`). Both have the same fns in the same order.

## Pieces

| Lair (l) | Pruv fn | what |
|---|---|---|
| `scheduleRunEvent` (l9-14) | `schedule_run_event_kind` | Returns an event kind code: 0 is `null`, 1 is `{event: pending[0], pending: true}`, 2 is `{event: latest, pending: false}`. The host reads `repeat.kind === 'github'`, the presence of `github`, `pending.length`, the truthiness of `pending[0]` and of `latest`. It then rebuilds `{event, pending}` from the code, and the judge checks the rebuilt JSON. A struct result holding the host's event record is LMAPAH-G1. |
| the three words of l22 | `is_failure_word` | Matches `'fail'`, `'timeout'` and `'unobservable'` exactly. The contracts pin the lengths and the exact bytes. |
| `scheduleFailureUnseen` (l20-25) | `schedule_failure_unseen` | Takes `localState?.lastResult` as a read `Option<String>` entry param (R-6f-15, LG-OPT-STR). Both back ends run this entry (rs/llvm since LG-OPT-STR-L). |
| the same, as a pair | `schedule_failure_unseen_pair` | The same verdict, with the result passed as a `(has, text)` pair. Kept because the hand Rust has the same fn; the harness checks it against the Option entry. |

What the host reads:
- `failSeq ?? 0` and `seenFailSeq ?? 0` are read on the host as `i64`.
- Non-integer or non-number seq values (fractions, strings, `NaN`) are host reads. They are not part of the port.
- JS compares seqs exactly only within 2^53. The cases stay within that range.

The contracts pin the exact values:
- each `schedule_run_event_kind` branch;
- `!is_some ==> !result` and `result ==> is_some`;
- the `"fail"` bytes `==> result`;
- `(!local && !watch) ==> result == (fail_seq > seen_fail_seq)`.

No `requires` is used, so the entries add no check that hand lacks. The only exception is the str length representation check below.

## How to run

```
python3 bench/l3/schedevent/run.py --only cases    # Node 26 judge on Lair cabeafa5 vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/schedevent/run.py --only mutants  # string edits of root.pruv (rs/rust)
python3 bench/l3/schedevent/run.py --only perf --rounds 11
```

Options:
- `PRUVC_RS` picks the pruvc binary.
- `--lair-copy DIR` reads the source from a folder instead of the Lair repo.
- Both back ends build the same `root.pruv`; the Option column calls `schedule_failure_unseen` on both.

Judge (`judge.mjs`):
- It loads the whole source file. Its only import is `import type`, which Node's type stripping erases.
- The lines are asserted by number, by first line and by sha256 prefix `599b3576180e8bbe`.

Case kinds:
- **R cases** cover:
  - repeat words, including near misses (`GitHub`, `githubs`, `githu`);
  - `github` as undefined, null or an object;
  - pending as empty, or a list whose first item is an event, undefined, null, `0`, `''` or `false`;
  - every kind of `latest`.
- **F cases** cover:
  - all local / watch combinations;
  - `localState` absent or present;
  - `lastResult` as absent, `''`, each word, and near misses (`fai`, `faill`, `failed`, `Fail`, `FAIL`, spaces around the word, `fail\n`, `fail\0`, a case change at the end, non-ASCII);
  - seqs absent, equal, above or below, negative, and ±(2^53−1).
- Seeded random cases come on top of these.

## Results (2026-12-04, Mac)

- **Cases:** 4870 cases (R 2256, F 2614) on both rs/rust and rs/llvm. Hand and Pruv each have 0 unexplained differences. There are no KD rows.
- **rs/llvm, whole root:** accepted since LG-OPT-STR-L (2026-12-05 rerun: 4870 cases, 0 unexplained differences on both back ends).
- **Mutants:** 15 of 15 killed, all rejected by the verifier. They cover the kind branches, the three words, the None arm, `local || watch` narrowed to one side, `>` changed to `>=` or reversed, and a dropped `has_result`.
- **Structure:** 4 fns, same names in the same order.

### Perf (Mac only, PC remeasure owed)

Both PC lane tries exited 91: PC CPU was 77%, then 100%, and the limit is 60%.

Setup:
- The cells are generated schedules that cover every branch, each result word, near misses, `''` and absent results, and seqs equal, above and below.
- M is 100 schedules ×1000. L is 100,000 schedules ×1.
- 11 rounds, median. Hand and Pruv are timed in alternation. Ratio = Pruv / hand.
- Allocations are 0/0 in every cell.

| backend | cell | kind | opt | pair |
|---|---|---|---|---|
| rs/rust | M | 1.001 | **1.295** | 1.097 |
| rs/rust | L | 0.989 | 1.036 | 1.191 |
| rs/llvm | M | 1.068 | (1.483, pair entry) | 1.052 |
| rs/llvm | L | 0.486 | (1.041, pair entry) | 0.934 |

How to read these numbers:
- A call takes about 0.5 ns, so Mac noise is large. A 21-round rerun gave rs/rust pair M 0.457 and rs/llvm pair M 1.564.
- One result held up across both runs: rs/rust opt M is about 1.29 (1.290 in the rerun). The Pruv Option entry checks the `Some` string length (≤ 2^40, the R-6f-15 str representation check) on every call. Hand has no such check. This is the likely cost, but it has not been measured apart.

Gate:
- The rs/rust cells go on the gate after the PC remeasure.
- The rs/llvm pair cells go on.
- The rs/llvm opt cells in the table above timed the pair entry (before LG-OPT-STR-L). Since 2026-12-05 the opt column
  times the real Option entry on both back ends. A 5-round Mac smoke gave rs/llvm opt M 1.148, L 1.030 and rs/rust opt
  M 1.153, L 1.050 (no cell >= 1.5x): smoke only, counted in REMEAS-n.

## Gaps cited

- **LMAPAH-G1:** there is no struct result holding a host record. `scheduleRunEvent` returns a kind code, and the host rebuilds `{event, pending}`.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | kind cell=L | 1.015 (0.998-1.075) | noise band (over median) |
| rs/rust | opt cell=L | 1.065 (1.035-1.166) | over hand in every run |
| rs/rust | pair cell=L | 1.050 (1.045-1.054) | over hand in every run |
| rs/rust | kind cell=M | 1.002 (0.992-1.108) | noise band (over median) |
| rs/rust | opt cell=M | 1.356 (1.248-1.394) | over hand in every run |
| rs/rust | pair cell=M | 0.992 (0.921-1.091) | noise band (under median) |
| rs/llvm | kind cell=L | 0.667 (0.544-0.793) | at or under hand |
| rs/llvm | opt cell=L | 1.021 (0.825-1.055) | noise band (over median) |
| rs/llvm | pair cell=L | 1.021 (0.957-1.089) | noise band (over median) |
| rs/llvm | kind cell=M | 1.292 (1.147-1.394) | over hand in every run |
| rs/llvm | opt cell=M | 1.223 (1.153-1.383) | over hand in every run |
| rs/llvm | pair cell=M | 1.143 (1.117-1.366) | over hand in every run |
