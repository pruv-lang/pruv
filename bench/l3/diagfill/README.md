# LMAP-CJ: diagnosis fill: `src/remote/diagnosis.ts` (Lair @ cabeafa5)

The whole of Lair's remote diagnosis table file (`src/remote/diagnosis.ts`, 43 lines): the seven stage names, their labels, the result labels and `fillDiagnosis`, which gives one step per stage (the first known step with that stage, else a `skip` step). Callers, for context: `src/renderer/remote-settings.ts`, `src/renderer/web-connection.ts` and `src/server/cli.ts` (the lair host check).

Hand Rust came first (`hand/diagfill.rs`). Pruv follows with the same 6 fns in the same order (`root.pruv`). The judge is Node running the Lair lines themselves.

## Pieces (Lair commit cabeafa5, `src/remote/diagnosis.ts`)

| Lair lines | what | Port (hand and root.pruv, same order) |
|---|---|---|
| 6 | `DIAGNOSIS_STAGES` (7 names) | `diagnosis_stage_count() -> i64` and `diagnosis_stage_at(i: i64) -> String` |
| 22-30 | `DIAGNOSIS_LABEL` (stage → label) | `diagnosis_label(stage: i64) -> String` |
| 32-38 | `DIAGNOSIS_RESULT_LABEL` (result → label) | `diagnosis_result_label(res: i64) -> String`, codes in table order: ok 0, fail 1, guarded 2, unknown 3, skip 4 |
| 41-43 | `fillDiagnosis(known)` | `first_step(stages: [i64], s: i64) -> i64` and `fill_diagnosis_pick(stages: [i64]) -> Vec<i64>` |

- The tables are fns over i64 codes, not constants (`pub const` is not exported, LMAPAL-G2). A code out of range gives `''`.
- `fillDiagnosis` takes records with `String` fields, which are never an entry param (LMAPAM-P1). The host passes the known steps' stage codes instead. Its result, a list of such records, is LMAPAH-G1. So the port returns, per stage, the index of the first known step with it, or -1.

The host keeps:
- the stage name → code map, through the port's own `diagnosis_stage_at` table; a name outside the seven maps to -1;
- the step rebuild: a picked step is the host's own step, unchanged (its JSON text as it came, `detailI18n` and `at` included); a -1 becomes `{"stage":<name>,"result":"skip","detail":""}` in that key order.

## Run

```
python3 bench/l3/diagfill/run.py --only cases     # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/diagfill/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/diagfill/run.py --only perf      # M and L cells vs hand (--rounds, default 11)
```

`cases` needs Node 26 and the Lair checkout (`git show cabeafa5:src/remote/diagnosis.ts`), or `--lair-copy DIR` holding `src/remote/diagnosis.ts` at that commit. The compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc` (via `bench/l3/supervisor/common.py`). Outputs go to `work/`, which is ignored. Every run also checks the structure: the fn names in `root.pruv` and in hand, in order.

The judge (`judge.mjs`) runs lines 6-43 (38 lines in 1 range), asserted against the file at cabeafa5 by line number, first line and sha256 prefix. Line 1 (`import type { WireText }`) is left out; the interface uses it as a type only.

Case kinds: C (the stage count), A / L / R (stage name, stage label, result label at a code; codes -2^63..2^63-1 around each table's ends), F (a list of known steps as stage name + step JSON → `JSON.stringify(fillDiagnosis(steps))`). F cases are fixed lists (empty, all seven in order and reversed, duplicates, unknown and near-miss names such as `Address`, `TLS`, `tls `, `''`, `skip`, `주소`) plus 3000 random lists of length 0-12. Steps carry every result, Korean and emoji details, optional `detailI18n` and `at`, and some have their keys in another order.

Perf cells: `fill_diagnosis_pick` over known lists of stage codes: one in 8 empty, one all seven in order, one all seven shuffled, the rest random of length 0-12 with codes -1..6 (duplicates and unknown names). M is 100 lists ×20,000, L is 100,000 lists ×20.

## TS behaviour rows (no known differences)

There is no KD. The port matches the TS on every case, and there is no spec copy.

| row | kind | what | kept as |
|---|---|---|---|
| B-1 | intent | a stage given twice: the first known step wins | `first_step` returns the first index |
| B-2 | intent | a known step whose stage is not one of the seven is ignored | code -1, never picked |
| B-3 | intent | a stage with no known step gets `{ stage, result: 'skip', detail: '' }` | -1, host rebuild (key order stage, result, detail) |
| B-4 | intent | a known step is passed through as it is (`detailI18n`, `at` and its key order kept) | the host keeps the step |
| B-5 | intent | the output is always 7 steps in table order, whatever the input order | `len(result) == 7`, stage t at t |
| B-6 | accident | a stage or result outside the tables gives `undefined` in TS | `''` from the fns |

## Results (2026-12-04)

- Source: 38 lines in 1 range match cabeafa5 (number, first line, hash).
- Cases (Mac and PC Linux): 3084 in total: C 1, A 18, L 18, R 18, F 3029.
  - rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
- Mutants (rs/rust): 11 of 11 killed (see `run.py` MUTANTS).
  - Rejected by `ensures`: count_six, stage_oob, label_typo, label_off, result_swap, result_skip, first_none. Rejected by `invariant_preserved`: first_last, pick_shift. Rejected by `invariant_entry`: pick_skip0.
  - Detected by the cases: stage_swap (3031).
- Structure: 6 fns in root.pruv and 6 in hand, with the same names in the same order. Diff 0.

### Perf (PC Linux lane, `work/gate/linuxrun.sh`, 60% cap; 21 rounds; median; ratio = Pruv / hand)

Hand and Pruv are timed in alternation, round by round. Allocations are 2,000,000 per round in every cell, for both (one `Vec` per list).

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| pick | 0.958 | 0.975 | 0.678 | 0.793 |

- The Mac runs (two, load 10-14) agree on rs/rust (0.94-1.01) and give rs/llvm 0.88-0.91. Why rs/llvm is faster than hand was not looked into.

## Contracts

- `diagnosis_stage_count`: exactly 7.
- The three label fns: the byte length of the result for each code, and 0 out of range.
- `first_step`: exact: -1 ≤ result < len; a non-negative result has the stage; no earlier index (no index at all for -1) has it.
- `fill_diagnosis_pick`: length 7, and `first_step`'s contract for each stage t.
