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
