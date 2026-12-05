# Rules Undo port

`src/backend/migrate/work-rules-undo.ts` from Lair commit `0441a2dc` is kept unchanged in [lair/work-rules-undo.ts](lair/work-rules-undo.ts). The Node judge checks its built-in copy against that file line by line, strips types and imports, and adds observation hooks. The file system, the common-rules port and the ledger are fakes. Hashing, base64 and UTF-8 decoding use the Node implementations. Block editing and path absoluteness are injected at the host boundary.

| Piece | Entries | Lair decision path |
| --- | --- | --- |
| Records and file markers | `has_path_of`, `before_revision`, `has_bom`, `is_replace_link` | `pathOf`, `beforeOf`, `hasBom`, `isReplaceLink` |
| File and common-rule judgement | `judge_file`, `judge_common`, `propagate` | `judgeFile`, `judgeCommon`, the propagation step of `judge` |
| Undoing one file | `restore_action`, `write_code` | `restoreFile`, the write results and exceptions of `undoFile` |
| Undoing a common rule | `staged_check`, `s1_write_code`, `already_saved`, `saved_after_throw`, `consent_targets`, `s3_check` | the pre-check, s1, s2 and s3 of `undoCommon` |
| Execution order | `undo_order` | the halt calls, unit starts, file handling and ledger records of the real `run`, compared with a replay of the unit list |

Run from the repository root. Needs Node 22.13 or newer, Python 3, Rust, Clang and the Rust Pruv compiler. `PRUVC_RS` sets the compiler path and `PRUV_CLANG` the Clang path. Outputs go to `work/` inside this folder.

```sh
python3 bench/l3/rulesundo/run.py --only cases
python3 bench/l3/rulesundo/run.py --only mutants
python3 bench/l3/rulesundo/run.py --only perf
```

The perf step alternates hand Rust and Pruv order every round. Defaults are 10,000 items for `propagate` and `undo_order` and 1,000,000 calls for `judge_file`. The perf build uses `--trust-callers` to leave out call-boundary checks of verified code; the tests keep the checks on.

## Preconditions and boundaries

- `seqs` are unique. Per-item arrays have the same length. End-offset arrays are non-decreasing and the last offset equals the length of the flat array. Missing references are ignored, as in Lair's map lookup.
- Judgement values are 0 to 4. Path presence follows the truthiness of the `pathOf` result. An empty target path does not fall back to the record path. `has_before` includes the empty string.
- Integer boundaries are i64. Revision numbers compared directly with Lair's JS `number` are generated in the safe integer range. Where `after_rev + 1` is used it must not overflow.
- To prove the Pruv vector length bound statically, `undo_order` carries a conservative `requires`: `(2*n+1)*(5+2*p+s) <= 2^40`, where `p` and `s` are the lengths of the flat reference arrays.
- Array traversal uses `usize` indices in Rust and `i64` indices in Pruv, matching the proof and vector APIs. The LLVM host reads the returned vector as a slice.
- The `propagate` contract is weak: it does not by itself require that propagation happens. That behaviour is pinned by the Node-judged cases; none of the mutants targets it.

## Accidental behaviour in Lair, kept

- A source file referenced by several common rules is processed again for each of them. A source number repeated in one list stays repeated.
- An item can list itself as its pair. Links are attempted once per occurrence, while non-link files are deduplicated by the done mark. After a link failure the skipped files are recorded in the original pair-list order.
- Pair propagation is a single pass in item order. A judgement produced by a later group does not go back to an earlier one. `spec_judge` pins this boundary and the repeated run of a self-paired link with fixed expectations, and both cases also compare the port with the real Lair result.
- An exception in s3 gives `unknown`; an exception in s1 or its pre-check gives `rule-changed`.

No case is excluded for differing behaviour.

## Gap notes

String comparison passes vector elements directly as arguments (LMAPFA-G1). Runtime `requires` clauses use neither `string_eq` (LGCF-F2) nor the length of a string element (LMAPEZ-C1). No static strings with the same name are declared per branch (LMAPAR-G2).

## Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 25.2-38.9 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | propagate 10000 | 0.955 (0.917-1.026) | noise band (under median) |
| rs/rust | judge_file 1000000 | 0.971 (0.833-1.017) | noise band (under median) |
| rs/rust | undo_order 10000 | 0.785 (0.689-0.966) | at or under hand |
| rs/llvm | propagate 10000 | 1.243 (1.033-1.319) | over hand in every run |
| rs/llvm | judge_file 1000000 | 1.039 (1.012-1.122) | over hand in every run |
| rs/llvm | undo_order 10000 | 0.887 (0.154-0.905) | at or under hand |

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.8-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | propagate 10000 | 0.961 (0.888-0.986) | at or under hand |
| rs/rust | judge_file 1000000 | 0.992 (0.979-1.014) | noise band (under median) |
| rs/rust | undo_order 10000 | 0.813 (0.802-0.827) | at or under hand |
| rs/llvm | propagate 10000 | 1.235 (1.207-1.282) | over hand in every run |
| rs/llvm | judge_file 1000000 | 1.116 (1.008-1.120) | over hand in every run |
| rs/llvm | undo_order 10000 | 0.905 (0.882-0.921) | at or under hand |
