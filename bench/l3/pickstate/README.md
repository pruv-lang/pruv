# Lair selection state bench

Ports the selection-state rules of Lair `8bd72631` (migration folder/thread picks in `migrate-threads.ts`, question picks in `question-picks.ts`) to Pruv, first ported against compiler `b8655471`.

- `hand/pickstate.rs` (baseline) and `root.pruv` use the same array representation, loops, builders and borrows. Every build runs the proof check.
- `judge.mjs` checks the pinned TypeScript excerpts by line number and exact text, strips only the types, and runs them. The question change notification is an empty function.
- `harness.rs` feeds both implementations the same input and prints request rows, the limit verdict, counts and check marks after each migration operation.
- `run.py` compares per back end and checks that each mutant is rejected by the proof or caught by the judge.

Pieces: picked-row set (set, prune, clear, over-limit code, counts, serialization), thread pick/check/disable, source+thread dedup, `shown_len` (recommended-tail strip), `same`, `answer_of`, `answers_ok`, `find_option`, `choose`.

## Run

Needs Python 3, Rust, Node.js 22.13+ (`stripTypeScriptTypes`) and a Clang that accepts LLVM IR.

```sh
python3 bench/l3/pickstate/run.py                      # reads Lair with git show
python3 bench/l3/pickstate/run.py --lair-copy DIR      # no Lair repository needed
python3 bench/l3/pickstate/run.py --bench 9            # perf smoke only, no cases or mutants
```

`DIR` holds the three files of `8bd72631` under `src/renderer/migrate-threads.ts`, `src/renderer/question-picks.ts` and `src/shared/requests/migrate.ts`. The compiler is built from the current checkout unless `PRUVC_RS` points to one; `CLANG` selects Clang; `--backend rust|llvm`, `--seed` and `--random` narrow or vary the run.

`--bench N` alternates hand Rust and Pruv for N rounds on large cells (200 rows x 100 threads, 1,000 options, 4,000 labels, 20,000 dedup entries) and prints median times and the median per-round ratio. It is a smoke figure, not a gate.

## Indexes and input range

Rows, questions, threads and options are 0-based; returned thread and option indexes are relative to their row or question. `shown_len` returns a UTF-8 byte length. Folder and thread keys stay with the host; the port uses its indexes and flat tables. Dedup keeps the first position of each (source, thread) pair and assumes no newline in a source (the TS key joins with a newline).

A question's picked set is a subset of that question's option labels, and a single-select question holds at most one distinct label. Options with the same label are flagged together. Multi-select answers keep option order and duplicate labels.

To prove the integer ranges of builders and counts, serialization limits picked rows and the flat thread table to 1,000,000 entries, and counting limits picked rows and per-row thread counts to 1,000,000. The multi-answer builder stops before the Pruv string limit (2^40 bytes); hand Rust has the same branch.

## Known differences and back-end limits

- **KD-1**: `same` and `find_option` fold ASCII case only, in both Pruv and hand Rust. Where TS Unicode lowercasing gives another result, the judge applies the ASCII rule.
- **LMAPHM-G1**: `rs/llvm` rejects a host entry that takes a read `Vec<String>` together with `inout` arrays, so `choose` is not exported there. The LLVM run drops its `pub` in a temporary copy and skips the Pruv `choose` comparison (hand vs TS still runs).
- **LG-BORROWKEY / SPEC R-6g9-22**: the dedup hash keys borrow the input thread strings.

DOM, rendering, `load()` I/O, caches, events and listeners stay with the host.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 0.1-0.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | picked_counts L | 1.626 (1.623-1.629) | over hand in every run |
| rs/rust | picked_over L | 1.610 (1.595-1.634) | over hand in every run |
| rs/rust | pick_thread L | 0.935 (0.930-0.951) | at or under hand |
| rs/rust | answer_of L | 0.974 (0.967-0.978) | at or under hand |
| rs/rust | find_option L | 0.508 (0.507-0.514) | at or under hand |
| rs/rust | dedup L | 1.010 (1.008-1.013) | over hand in every run |
| rs/llvm | picked_counts L | 2.326 (2.298-2.356) | over hand in every run |
| rs/llvm | picked_over L | 2.193 (2.175-2.217) | over hand in every run |
| rs/llvm | pick_thread L | 2.355 (2.324-2.382) | over hand in every run |
| rs/llvm | answer_of L | 1.030 (1.012-1.041) | over hand in every run |
| rs/llvm | find_option L | 0.606 (0.601-0.611) | at or under hand |
| rs/llvm | dedup L | 1.685 (1.674-1.693) | over hand in every run |
