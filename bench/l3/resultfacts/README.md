# Result card decisions

- TypeScript UTF-16 length → count UTF-16 units from UTF-8 lead bytes.
- TypeScript switch → direct literal comparisons.
- TypeScript `Set<string>` → borrowed lookups in a local set.
- TypeScript map/filter objects → byte ranges or index lists for host materialization.
- TypeScript regex and trim → byte scans using the ECMAScript whitespace set.

Oracle commit `50cca85c` in Lair. The judge checks the copied decision lines at their pinned locations before stripping type syntax and evaluating them.

| Lair piece | Rust and Pruv entries |
| --- | --- |
| `failureText` | `failure_code` |
| `authSettingsPlace` | `auth_place_code` |
| `unfinishedPlan` | `plan_line_open`, `unfinished_ranges` |
| `commandFacts` | `command_class`, `command_counts` |
| `changedFiles` | `changed_source`, `file_counted`, `outside_indices` |
| `relative` | `relative_start` |
| `exitLabel` | `exit_code_label` |
| `planIsLong` | `plan_is_long` |

The host performs DOM rendering, localization, engine display names, account ID fallback, failed-command selection, reset formatting, cross-edit notes, and plan requests. It also slices strings at the returned offsets and materializes file rows. `space_len` comes from the hand and Pruv implementations in `bench/l3/echoredact/`.

## Run

From the Pruv repository root:

```sh
python3 bench/l3/resultfacts/run.py --only cases --hand-only
python3 bench/l3/resultfacts/run.py --only cases
python3 bench/l3/resultfacts/run.py --only mutants
python3 bench/l3/resultfacts/run.py --only perf --rounds 5
```

Use `--lair-copy PATH` for a tree containing `src/renderer/result-card.ts`, `src/shared/turn-outcome.ts`, and `src/shared/contracts.ts` from the pinned commit. The default reads those files from the local Lair Git object database. Cases use Node and rustc. Pruv lanes also use pruvc-rs and the repository's LLVM harness toolchain. `PRUVC_RS`, `NODE`, and `PRUV_CLANG` can select executables. The hand-only lane also accepts `RUSTC`.

The performance lane uses 2,000 base paths against 200 result paths, a 100,000-byte plan, and 100,000 command entries. It alternates lane order and reports median Pruv/hand ratios. Mutations must fail verification or differ from the oracle.

## Gaps

| ID | Observation |
| --- | --- |
| LMAPDO-G1 | The prescribed `HashSet<String>` copies each base key for insertion. Hand Rust borrows the base key, and both lanes borrow for lookup. |
| LMAPBF-G1 | An internal vector-mutation contract using `old(out)` was rejected with `old_argument` (accepted since LG-ELEMVIEW, R-6g9-23). Both ports keep the shared layout: compute a line range and append in the caller, which is also the hand shape, so nothing to undo. |
| LMAPDT-G2 | The verifier did not establish the full membership invariant across String set insertions. The final contract pins the empty-base case and proves index validity and order. The oracle judge checks membership for populated bases. |

## Results

Cases and mutants ran on the PC Linux lane: 1,854 cases with 0 unexplained
differences for hand Rust and Pruv on rs/rust and rs/llvm; 5/5 mutants killed
by the verifier.

Perf is a smoke, PC Linux (median Pruv/hand, 7 rounds). It is not a counted
measurement; every cell over 1.0x is owed to REMEAS-n.

| Cell | rs/rust | rs/llvm |
|---|---|---|
| `outside_indices` L (2,000 x 200) | 2.038 | 4.668 |
| `plan_is_long` M (100,000 bytes) | 1.016 | 1.097 |
| `command_counts` M (100,000) | 1.006 | 0.937 |

`outside_indices` is over 1.5x and stays off any gate. With hand Rust changed
to copy the base keys the same way (temporary variant, not committed) the cell
is 1.005x on rs/rust and 2.566x on rs/llvm: the rs/rust gap is LMAPDO-G1, and
the rs/llvm remainder is the native set cost (LGMAPL2-M1 / LMAPDJ-M1 family).

`plan_is_long` returns as soon as either limit is passed, so the 100,000-byte
input measures roughly the first 1,400 bytes.
