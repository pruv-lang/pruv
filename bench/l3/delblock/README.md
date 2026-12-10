# LMAP-DT / LMAP-ABM: session delete block and kept files (Lair @ dc75b4738)

Why a session cannot be deleted now (`deleteBlocker`) and which attachments a delete keeps (`keptFilesOf`). Hand Rust
first (`hand/delblock.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the exact
Lair lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/requests/common.ts` `RUNNING` | 13 | `is_running(status: TurnStatus) -> bool`, copied from `bench/l3/sesswait` (LMAP-ABL) |
| `src/backend/session-delete-block.ts` `deleteBlocker` | 6-21 | `delete_block(state: DeleteState, compactions: Vec<Compaction>, turns: Vec<Turn>, delegations: Vec<Delegation>) -> Option<DeleteBlock>`, with `first_running_compaction -> Option<usize>`, `any_turn_running`, `any_delegation_running` |
| same file, `keptFilesOf` | 40-51 (fn l41) | `kept_files(files: Vec<Attachment>) -> Vec<usize>` (indices of the kept files, first seen per lower-case id, in first-seen order), with `lower_into` (ASCII fold into one reused buffer) |

Host side (not ported): the `WireError` values, every `wire('wireRequests.deleteBlock.*')` key and Korean text (the port
returns the code; the host maps it to its error), and the `state.delegationRunning()` / `state.pendingResult()`
callbacks (the host passes their answers as flags). The TS asks `delegationRunning()` only when no delegation record is
running; the port's `||` keeps the records first, and the judge checks the TS never asked after a running record.
The host lays the four attachment lists out flat in the TS order: every turn's `attachments`, every queue item's
`attachments`, `pendingAttachments`, `excludedScenes` (absent lists are empty), as one `Vec<Attachment>`; the indices
map back to the host's records.

Types (the number is the code the test case lines use; harness.rs turns it into the variant):

| type | variants |
|---|---|
| `TurnStatus` | Running 0, WaitingApproval 1, Stopping 2, Completed 3, Failed 4, Interrupted 5, Unknown 6 |
| `CompStatus` | Running 0, Completed 1, Failed 2, Interrupted 3, Unknown 4 |
| `CompKind` | Summary (`Compaction.kind` is `None` when absent) |
| `DelegStatus` | Running 0, Completed 1, Failed 2, Timeout 3, Stopped 4, Interrupted 5, Unknown 6 |
| `Mode` | Reference 0, Copy 1 |
| `DeleteBlock` | Backup 1, Importing 2, Preparing 3, RestartSummary 4, HandoffSummary 5, Compacting 6, Running 7, Delegation 8, PendingResult 9 (`None` is 0) |

Records: `DeleteState` (six bools), `Compaction { status, restart: bool, kind }`, `Turn { status }`,
`Delegation { status }`, `Attachment { id: String, mode }`. `compactions` / `delegations` absent and `[]` are the same
empty list for the port.

## Behaviour sorted (intent / bug / accident)

- Intent: the check order (backup, importing, preparing, the first running compaction, active or a running turn, a
  running delegation record or the host flag, pending result); only the first running compaction is looked at; only
  `copy` attachments are kept; one file per id ignoring case, the first seen wins, in source order.
- KD-1 (accident): `file.id.toLowerCase()` is Unicode lower-casing (`'Ä'` and `'ä'`, `'K'` (Kelvin) and `'k'`, `'ẞ'` and
  `'ß'`, `'İ'` and `'i̇'` are one key in Lair). Attachment ids are app-made ASCII ids; the port folds A-Z only (as LMAP-H
  KD-2). Spec judge: the `F` spec column folds ASCII A-Z only; Lair and spec differ on 160 of the 4,302 cases, all `F`
  cases with non-ASCII case pairs, and hand and Pruv are compared to the spec column.
- No bug found.

## Run

```
python3 bench/l3/delblock/run.py --only structure         # hand vs root.pruv: types, fns, per-fn form
python3 bench/l3/delblock/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/delblock/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/delblock/run.py --only perf --rounds 9   # smoke: M, L and T cells vs hand
```

`cases` and `mutants` need Node 26 and the Lair repository (`LAIR_REPO`, default `~/Projects/lair`), or
`--lair-copy DIR` holding the two source files (`src/backend/session-delete-block.ts`,
`src/backend/requests/common.ts`) at dc75b4738 (`work/gapfix14c7/prep_lair_copy.py bench/l3/delblock` makes one).
run.py cuts the judged ranges by line number and checks each against its sha256. `PRUVC_RS` picks the compiler.

## Contracts

- `delete_block` pins every branch: each flag; with no flag, a compaction code exactly when some compaction is running,
  and the first entry's restart / kind when it is the running one; then Running, then Delegation, then PendingResult or
  `None`.
- `kept_files` (`requires len < 2^30`): indices in range, copy mode only, strictly increasing (each index at most once),
  one set key per kept file. Not provable: the dedupe and "a copy file is kept" (ids are not readable in a contract,
  LMAPDK-C1, and set membership is not carried across a loop), so cases and mutants pin them.

## Structure

Types and fns are the same in the same order with the same while / for / if / match / == count per fn, with one
language-forced difference: `lower_into` has a room guard (`len(id) + 4 > TEXT_MAX`) that the hand does not need,
because the length of a `String` inside a `Vec` element cannot be bounded in a contract (LMAPDK-C1); without it the
verifier rejects `string_push_char`.

## Results (2026-12-11, LMAP-ABM; PC Linux, main e049edab + LMAP-ABL / ABM)

- Structure: 0 differences (7 fns, 11 types), plus the one language-forced difference above.
- Source: 29 judged lines in 3 ranges match dc75b4738 (sha256).
- Cases: 4,302 (D 1,844, F 2,458; 84 of them fixed cases), 0 unexplained differences on rs/rust and rs/llvm.
  160 cases where Lair differs from the spec, all KD-1.
- Mutants: 12/12. Rejected by `ensures` 7 (running_no_stopping, flag_order, comp_completed_too, restart_before_kind,
  active_ignored, host_ignored, pending_ignored); rejected as `verify_unknown` 2 (keep_reference, no_dedupe: the
  verifier does not prove them, it does not show a counterexample either); killed by cases 3 (kind_first_comp 42,
  no_fold 319, fold_range 39).

Perf smoke, one run of 9 alternating rounds (ratio = Pruv / hand):

| cell | rs/rust time | rs/rust peak heap | rs/llvm time | rs/llvm peak heap | rs/llvm allocs per round |
|---|---|---|---|---|---|
| block M | 0.977 | 0 / 0 | 0.983 | 0 / 0 | 0 / 0 |
| kept M | 0.982 | 24,880 / 24,880 | 0.892 | 67,088 / 24,880 (2.70) | 766,000 / 768,000 |
| block L | 0.985 | 0 / 0 | 1.009 | 0 / 0 | 0 / 0 |
| kept L | 1.015 | 3,178,544 / 3,178,544 | 1.251 | 8,585,232 / 3,178,544 (2.70) | 750,300 / 750,320 |
| delete_block tiny | 3.541 (2.17 / 0.61 ns) | 0 / 0 | 4.516 (3.09 / 0.68 ns) | 0 / 0 | 0 / 0 |

rs/rust allocation counts equal the hand's. Max RSS is 1.000 in every cell except rs/llvm L (19,564 / 13,212 KB, 1.481;
the L run holds both lanes).

Causes of the cells over 1.5x (read from the generated code):

- tiny, rs/rust: same body as the hand; the public wrapper adds one length check per list param around a sub-ns body.
- tiny, rs/llvm: the binding is not inlined; it copies the flags into an array, builds three list headers and decodes
  the `Option<DeleteBlock>` result from an out array.
- kept peak heap, rs/llvm: the runtime string set has 40-byte slots and keeps the old table while growing.

Every cell over 1.0x has a row in `work/lgapplan/GAPS.md` (LMAPABM-P1 to P8).

## Earlier counted perf

The REMEAS-3 / REMEAS-4 tables measured the i64-code port (before LMAP-ABM); see git history.
