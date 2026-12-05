# LMAP-DT: session delete block and kept files (Lair @ 74dc1179)

Why a session cannot be deleted now (`deleteBlocker`) and which attachments a delete keeps (`keptFilesOf`). Hand Rust
first (`hand/delblock.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the exact
Lair lines as the judge.

## Pieces (Lair commit 74dc1179)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/requests/common.ts` `RUNNING` | 13 | `turn_running` / `turn_waiting_approval` / `turn_stopping` (code fns 0, 1, 2) and `is_running(status) -> bool`, copied unchanged from LMAP-DN `bench/l3/sesswait` (branch `lair/read-then-read-and-do-e78d`); turn codes of LMAP-CZ `bench/l3/subidle` |
| `src/backend/session-delete-block.ts` `deleteBlocker` | 6-21 | `delete_block(backing_up, importing, preparing, comp_status: [i64], comp_restart: [i64], comp_kind: [i64], active, turn_status: [i64], deleg_status: [i64], deleg_running_host, pending_result) -> i64` (block code, 0 none), with `first_running_compaction` (-1 none), `any_turn_running`, `any_delegation_running` |
| same file, `keptFilesOf` | 23-34 (fn l24) | `kept_files(ids: Vec<String>, copy: [i64]) -> Vec<i64>` (indices of the kept files, first seen per lower-case id, in first-seen order), with `lower_into` (ASCII fold into one reused buffer) |

Host side (not ported): the `WireError` values, every `wire('wireRequests.deleteBlock.*')` key and Korean text (the port
returns the code; the host maps it to its error), and the `state.delegationRunning()` / `state.pendingResult()`
callbacks (the host passes their answers as flags). The TS asks `delegationRunning()` only when no delegation record is
running; the port's `||` keeps the records first, and the judge checks the TS never asked after a running record.
The host lays the four attachment lists out flat in the TS order: every turn's `attachments`, every queue item's
`attachments`, `pendingAttachments`, `excludedScenes` (absent lists are empty), as ids + copy flags; the indices map back
to the host's records. Caller: `src/backend/service.ts:10894` (`keptFilesOf`), `:10931` (`sessionDeleteBlocker`).

Codes (`[i64]` params; the code fns in root.pruv name the ones compared):

| field | codes |
|---|---|
| turn status (LMAP-CZ subidle codes) | running 0, waiting-approval 1, stopping 2, completed 3, failed 4, interrupted 5, unknown 6 |
| compaction status | running 0, completed 1, failed 2, interrupted 3, unknown 4 |
| compaction restart | 1 when the `restart` object is present, else 0 |
| compaction kind | absent 0, 'summary' 1 |
| delegation status | running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5, unknown 6 |
| attachment mode (`copy`) | reference 0, copy 1 |
| block code | none 0, backup 1, importing 2, preparing 3, restartSummary 4, handoffSummary 5, compacting 6, running 7, delegation 8, pendingResult 9 |

`compactions` / `delegations` absent and `[]` are the same empty slice for the port.

## Behaviour sorted (intent / bug / accident)

- Intent: the check order (backup, importing, preparing, the first running compaction, active or a running turn, a
  running delegation record or the host flag, pending result); only the first running compaction is looked at; only
  `copy` attachments are kept; one file per id ignoring case, the first seen wins, in source order.
- KD-1 (accident): `file.id.toLowerCase()` is Unicode lower-casing (`'Ä'` and `'ä'`, `'K'` (Kelvin) and `'k'`, `'ẞ'` and
  `'ß'`, `'İ'` and `'i̇'` are one key in Lair). Attachment ids are app-made ASCII ids; the port folds A-Z only (as LMAP-H
  KD-2). Spec judge: the `F` spec column folds ASCII A-Z only; Lair and spec differ on 155 of the 4,218 cases, all `F`
  cases with non-ASCII case pairs, and hand and Pruv are compared to the spec column.
- No bug found.

## Run

```
python3 bench/l3/delblock/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/delblock/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/delblock/run.py --only perf --rounds 5   # smoke: M and L cells vs hand
```

`cases` and `mutants` need Node 26 and the Lair checkout (`git show 74dc1179:...`), or `--lair-copy DIR` holding the two
source files (`src/backend/session-delete-block.ts`, `src/backend/requests/common.ts`) at that commit. Every judged line
is asserted equal to the source line by line. `PRUVC_RS` picks the compiler.

## Results (2026-12-05, PC Linux lane via work/gate/linuxrun.sh with `--lair-copy`)

- Structure: 23 fns in root.pruv and in the hand, same names in the same order (structure diff 0).
- Cases: 4,218 (D 1,806: every flag combination x compaction shapes, every turn status x active, delegation x host x
  pending; F 2,412: each source alone, absent / empty lists, case-only repeats across sources, KD-1 pairs; plus 4,000
  random, seed 1). rs/rust and rs/llvm: 0 unexplained differences for hand and Pruv (also 0 on the Mac).
- Mutants 12/12 killed: 9 rejected by the verifier (7 by `ensures`, 2 on `kept_files` by `invariant_preserved`:
  `len(seen) == len(out)` catches a reference file kept and a dropped dedupe),
  3 detected by cases (`kind_first_comp` 40, `no_fold` 284, `fold_range` 39).
- Contracts: `delete_block` pins every branch (each flag, compaction running iff 4..6 with the first entry's code,
  running iff 7, then 8, then 9 / 0). `kept_files` pins indices in range, copy-mode only, strictly increasing (each
  index at most once) and one set key per kept file. Not provable: the dedupe and "a copy file is kept" (ids are not readable in a contract,
  LMAPDK-C1, and set membership is not carried across a loop), so cases and mutants pin them.
- Perf (smoke, loaded; PC Linux lane under the ~60% cap, 5 rounds, median, hand and Pruv alternated; ratio = Pruv /
  hand): rs/rust block M 1.021, kept M 1.007, block L 1.016, kept L 1.009; rs/llvm block M 0.989, kept M 1.089,
  block L 1.025, kept L 1.229 (allocs per round 1,125,220 vs 750,320). No cell at 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 13.4-46.8 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | block M calls 1000 | 1.074 (0.910-1.229) | noise band (over median) |
| rs/rust | kept M calls 1000 | 0.976 (0.680-0.995) | at or under hand |
| rs/rust | block L calls 100 | 0.986 (0.895-1.405) | noise band (under median) |
| rs/rust | kept L calls 10 | 0.953 (0.738-1.010) | noise band (under median) |
| rs/llvm | block M calls 1000 | 1.003 (0.921-1.312) | noise band (over median) |
| rs/llvm | kept M calls 1000 | 0.906 (0.466-1.558) | noise band (under median) |
| rs/llvm | block L calls 100 | 0.983 (0.962-1.194) | noise band (under median) |
| rs/llvm | kept L calls 10 | 1.352 (0.952-2.456) | noise band (over median) |

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.6-1.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | block M calls 1000 | 1.002 (0.993-1.005) | noise band (over median) |
| rs/rust | kept M calls 1000 | 0.992 (0.985-1.006) | noise band (under median) |
| rs/rust | block L calls 100 | 1.005 (0.990-1.011) | noise band (over median) |
| rs/rust | kept L calls 10 | 0.992 (0.970-1.018) | noise band (under median) |
| rs/llvm | block M calls 1000 | 1.007 (1.001-1.009) | over hand in every run |
| rs/llvm | kept M calls 1000 | 0.911 (0.888-0.926) | at or under hand |
| rs/llvm | block L calls 100 | 0.999 (0.987-1.025) | noise band (under median) |
| rs/llvm | kept L calls 10 | 1.280 (1.124-1.313) | over hand in every run |
