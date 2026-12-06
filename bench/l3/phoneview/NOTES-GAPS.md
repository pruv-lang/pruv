# Step 0: redesign list

- Regex split/filter/pop and UTF-16 string pieces -> search backwards in the UTF-8 bytes for ASCII separators and borrow the last name.
- JSON field picking, spread, array map -> the transport field selection is a host contract. The original has no branch that reorders rows or caps their count.
- Error-object casts and string keys -> the host checks the types of WireText and the picked fields; the core decides the exact key match and the empty directory.
- Message split/join and key argument copy -> the host substitutes the original text with the verdict and the borrowed name and builds the transport object.
- Defensive type rechecks in scrub and i18n -> stay on the host, which keeps transport behavior that allows partial records.
- Promise and port requests -> stay on the host. The selected pure functions have no exceptional control flow.

Intent: export only the last path name, decide by the exact refusal key, keep the input order and field selection of the rows.
In `mergePreviewOf` the problem-list length is used for the i18n argument mapping.
A non-empty path made only of separators becomes an empty name. An empty `usedBy` itself is omitted.
For valid UTF-8 input there is no bug or accidental behavior chosen to be fixed, and no known output difference.
Apart from the branch-row path conversion, history, commit detail, worktree, merge/clean, merge result, GitHub status/check/PR and gitFailure are transport field projections.

Pruv base commit: `8e35e06393a75a7fe4c5f09850926059c90ede56`.

## Verification

- Cases and mutants ran on PC Linux through `linuxrun.sh` (lane worked from the main session; the worker's own sandbox could not start it, exit 90). rs/rust and rs/llvm each ran 2,083 cases (1,048 path, 1,035 refusal) with 0 unexplained differences. Mutants 9/9 are rejected at the rs/rust proof stage.
- RUST_SHAPE_RESET §8 line: QW phoneview - the two ported decisions use the same backward byte walk, borrowed path piece, string match and empty-value check as hand Rust. Cases that reimplement the whole projection functions: 0.

## Gaps

| Proposed ID | Scope | Status |
|---|---|---|
| LMAPQW-S1 | `branch_rows` L and the other transport rows | Excluded: apart from the branch path there is no decision in them. Full-row comparison for history/commit detail/worktree/merge-clean preview/merge result/GitHub status-check-PR/gitFailure: 0 cases. The row types that fall under LGOWNOUT-L1 and LMAPKW-G1 were not compiled this time. |

## Perf smoke · PC Linux

| cell | backend | time | allocs | peak heap | max RSS |
|---|---|---|---|---|---|
| `last_segment` M (1 MiB) | rs/rust | 0.995x | 1.000x (0/0) | 1.000x (0/0) | 1.000x |
| `last_segment` M (1 MiB) | rs/llvm | 0.997x | 1.000x (0/0) | 1.000x (0/0) | 1.000x |
| `other_worktree_hidden` tiny | rs/rust | 1.137x | 1.000x (0/0) | 1.000x (0/0) | 1.000x |
| `other_worktree_hidden` tiny | rs/llvm | 1.344x | 1.000x (0/0) | 1.000x (0/0) | 1.000x |
| `branch_rows` L (100,000) | both | excluded (LMAPQW-S1) | - | - | - |

Over 1.0x: `other_worktree_hidden` tiny time, 1.137x rs/rust and 1.344x rs/llvm. It is a ~4 ms-per-round tiny entry, the same call-boundary cost as LMAPJE-P1 / LMAPJP-P1 (row LMAPQW-P1). Allocations and heap are those seen by the Rust global allocator; separate rs/llvm allocations may be missed, so max RSS is reported too (LMAPJD-M1).
