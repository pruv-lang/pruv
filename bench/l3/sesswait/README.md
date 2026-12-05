# LMAP-DN: session waiting kind and run / attach state (Lair @ 2b94c19e)

What a session is waiting on: the live pending approval of the last turn (`livePending`) and the waiting kind shown for
the session (`waitingKind`), plus the run block and free attachment slots of a session (`sessionRunOf`). Hand Rust first
(`hand/sesswait.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the exact Lair
lines as the judge.

## Pieces (Lair commit 2b94c19e)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/backend/requests/common.ts` `RUNNING` | 13 | `turn_running` / `turn_waiting_approval` / `turn_stopping` (code fns 0, 1, 2) and `is_running(status) -> bool` |
| `src/backend/pending-approval.ts` `livePending` | 6-14 (fn l9) | `live_pending(last_status: i64, approval_status: [i64]) -> i64` (index of the first pending approval, -1 none; `last_status` -1 is "no turn") |
| same file, `waitingKind` | 16-21 | `waiting_kind(has_terminal, terminal_asking, last_status, approval_status: [i64], approval_kind: [i64]) -> i64` (0 undefined, 1 'approval', 2 'question') |
| `src/shared/session-run.ts` `ATTACHMENTS_PER_REQUEST` | 7 | `attachments_per_request() -> i64` (table fn, 16) |
| same file, `SESSION_RUN_BLOCK_CODES` | 15 | `block_code_count() -> i64` (8) and the code fns `block_ending` 6, `block_storage` 7, `block_none` -1 |
| `src/backend/session-run.ts` `sessionRunOf` | 15-20 | `run_block(locked_code, ending, storage_error_empty) -> i64` (the block's code, -1 none) and `attach_slots(pending) -> i64` |

Host side (not ported): `ENDING_TEXT` / `ENDING_WIRE` and every `wire(...)` key (texts and i18n keys stay on the host;
the port returns codes), the `locked` block object itself (the host passes its code and keeps the object, the judge
checks identity), `storageError`'s text (the port takes only "is it empty"), `steerFiles` (passed through), and
`livePending`'s `last` (the host already holds `turns.at(-1)`). Callers for context: `src/backend/attention.ts:7`,
`src/backend/requests/cli.ts:5`, `src/backend/service.ts:43` (pending-approval); `src/backend/app-request.ts:28`,
`src/backend/pending-attachments.ts:5`, `src/backend/attachment-clips.ts:7`, `src/backend/multi-send.ts:12`,
`src/backend/service.ts:139` (session-run).

Codes (`[i64]` params; the code fns in root.pruv name the ones compared):

| field | codes |
|---|---|
| turn status (LMAP-CZ subidle codes) | running 0, waiting-approval 1, stopping 2, completed 3, failed 4, interrupted 5, unknown 6; no turn -1 |
| approval status | pending 0, accepted 1, declined 2, expired 3 |
| approval kind | command 0, file-change 1, question 2, elicitation 3, browser-origin 4, browser-handoff 5, browser-action 6, mcp-tool 7, app-action 8 |
| terminal state | working 0, waiting 1, asking 2, ended 3 (`terminal_asking` is state == asking; a terminal without `state` is not asking) |
| waiting kind | undefined 0, approval 1, question 2 |
| block code (SESSION_RUN_BLOCK_CODES order) | foreign 0, restart-required 1, folder 2, engine-retired 3, engine-unknown 4, result-unknown 5, ending 6, storage 7; none -1 |

`approvals` absent and `[]` are the same empty slice for the port.

## Run

```
python3 bench/l3/sesswait/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/sesswait/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/sesswait/run.py --only perf --rounds 5   # smoke: M and L cells vs hand
```

`cases` and `mutants` need Node 26 and the Lair checkout (`git show 2b94c19e:...`), or `--lair-copy DIR` holding the four
source files (`src/backend/requests/common.ts`, `src/shared/session-run.ts`, `src/backend/pending-approval.ts`,
`src/backend/session-run.ts`) at that commit. The judge does not import the files: run.py keeps the judged lines (7
excerpts, 27 lines), asserts each equal to those lines of the source, and joins them after one glue line (a `wire` stub)
into the judge's `lair.ts` (Node erases only types). `perf` needs no Lair source. `PRUVC_RS` selects an existing
compiler. Outputs go to `work/` (ignored). Every run also checks the structure (fn names of root.pruv and hand in order).

Case forms: `C` the constants; `R` RUNNING over every turn status and -1; `P` / `K` a session (no turns; earlier turns
holding pending approvals that must not count; last turn with each status, approvals absent / empty / each status x kind
in shapes with the pending first, last, absent or repeated; `K` also with no terminal, a terminal without `state` and
each terminal state); `S` sessionRunOf (locked each code or absent x ending x storageError '', 'disk full', ' ', '0' x
steerFiles, pending 0, 1, 15, 16, 17, 100, -1, -16, 2^53-1, -(2^53-1)+16 and +1, +-2^31). Random cases (4000, seed 1)
mix all forms. The judge also checks `livePending`'s `last` and the approval object's identity, the locked block's
identity, `steerFiles`, and the storage / ending texts.

## Known differences

- KD-1 (domain): `attach_slots` requires `-(2^53-1) + 16 <= pending <= 2^53-1`. Below that `16 - pending` leaves the JS
  safe-integer range and Node rounds it (pending -(2^53-1) gives 9007199254741008, i64 gives ...007). The host passes a
  count of pending attachments (>= 0), so the bound is far outside real input; a fractional or non-number `pending` is
  outside the port's domain too (the host type is a count).

No bug or accident rows.

## Results (2026-12-05)

- Source: 27 judged lines in 7 excerpts match 2b94c19e line by line.
- Cases (Mac; the PC Linux lane has no Lair checkout): 4831 (C 1, R 215, P 1759, K 1751, S 1105; boundary pins + 4000
  random, seed 1). rs/rust: **0 unexplained differences**. rs/llvm: **0 unexplained differences**.
- Mutants (rs/rust, Mac): 13 of 13 killed, none survived: 12 rejected by `ensures`, 1 detected by cases
  (`kind_first_only`, 76 cases: reading the first approval's kind instead of the pending one's).
- Structure: 19 fns in root.pruv, 19 in hand, same names in the same order. Diff 0.

### Perf (smoke, loaded; PC Linux lane under the ~60% cap, shared with other runs; 5 rounds, median, hand and Pruv alternated; ratio = Pruv / hand)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| `live_pending` (M 1,000 approvals x 1,000 calls; L 100,000 x 100; only the last pending) | 1.001 | 1.034 | 1.005 | 1.013 |
| `waiting_kind` (same shapes, the pending one's kind elicitation) | 1.013 | 0.971 | 0.999 | 1.000 |
| `run_block` (tiny, 1,000,000 calls) | 1.086 | 1.086 | 1.127 | 1.115 |
| `attach_slots` (tiny, 1,000,000 calls) | 1.184 | 1.232 | 1.219 | 1.221 |

Allocations 0 in every lane. `run_block` / `attach_slots` do not depend on the cell size (the M and L rows are two
runs of the same input). Every cell is under 1.5x: smoke only, counted in REMEAS-n.

## Contracts

- Code fns: each `ensures result ==` its table code.
- `is_running`: `result == (status == 0 || status == 1 || status == 2)`.
- `live_pending`: `-1 <= result < len`; not running -> -1; a result >= 0 is pending with no pending before it; when
  running, -1 exactly when no approval is pending.
- `waiting_kind` (`requires` equal lengths): 0..2; terminal asking -> 1; terminal not asking -> 0; no terminal and not
  running -> 0; no terminal and running -> 0 exactly when none is pending; when the first approval is pending, 2 exactly
  when its kind is question or elicitation.
- `run_block` (`requires -1 <= locked_code < 8`): locked -> its code; else ending -> 6; else non-empty storage error ->
  7; else -1.
- `attach_slots` (`requires` KD-1's range): `pending <= 16` -> `16 - pending`; `pending > 16` -> 0.

## Gaps

- `waiting_kind`'s kind mapping is pinned by `ensures` only for a pending first approval; a pending one later in the list
  is pinned by cases (`kind_first_only` mutant).

## Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 15.1-16.2 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | live M calls 1000 | 0.992 (0.972-0.998) | at or under hand |
| rs/rust | wkind M calls 1000 | 1.006 (0.998-1.525) | noise band (over median) |
| rs/rust | block M calls 1000000 | 1.084 (0.564-1.088) | noise band (over median) |
| rs/rust | slots M calls 1000000 | 1.224 (1.221-1.267) | over hand in every run |
| rs/rust | live L calls 100 | 0.982 (0.945-1.078) | noise band (under median) |
| rs/rust | wkind L calls 100 | 1.038 (0.998-1.183) | noise band (over median) |
| rs/rust | block L calls 1000000 | 1.097 (1.091-1.762) | over hand in every run |
| rs/rust | slots L calls 1000000 | 1.219 (1.192-1.230) | over hand in every run |
| rs/llvm | live M calls 1000 | 0.999 (0.987-1.046) | noise band (under median) |
| rs/llvm | wkind M calls 1000 | 0.996 (0.524-1.445) | noise band (under median) |
| rs/llvm | block M calls 1000000 | 1.094 (0.608-1.185) | noise band (over median) |
| rs/llvm | slots M calls 1000000 | 1.216 (1.211-1.264) | over hand in every run |
| rs/llvm | live L calls 100 | 1.010 (0.983-1.131) | noise band (over median) |
| rs/llvm | wkind L calls 100 | 1.015 (0.978-1.101) | noise band (over median) |
| rs/llvm | block L calls 1000000 | 1.086 (1.077-1.099) | over hand in every run |
| rs/llvm | slots L calls 1000000 | 1.222 (1.205-1.238) | over hand in every run |

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.4-1.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | live M calls 1000 | 0.998 (0.995-1.003) | noise band (under median) |
| rs/rust | wkind M calls 1000 | 1.000 (0.998-1.005) | noise band (under median) |
| rs/rust | block M calls 1000000 | 1.096 (1.094-1.109) | over hand in every run |
| rs/rust | slots M calls 1000000 | 1.224 (1.209-1.244) | over hand in every run |
| rs/rust | live L calls 100 | 0.982 (0.976-1.024) | noise band (under median) |
| rs/rust | wkind L calls 100 | 0.997 (0.982-1.046) | noise band (under median) |
| rs/rust | block L calls 1000000 | 1.097 (1.082-1.113) | over hand in every run |
| rs/rust | slots L calls 1000000 | 1.216 (1.199-1.227) | over hand in every run |
| rs/llvm | live M calls 1000 | 1.000 (0.972-1.015) | noise band (under median) |
| rs/llvm | wkind M calls 1000 | 1.002 (0.990-1.012) | noise band (over median) |
| rs/llvm | block M calls 1000000 | 1.100 (1.089-1.112) | over hand in every run |
| rs/llvm | slots M calls 1000000 | 1.223 (1.220-1.226) | over hand in every run |
| rs/llvm | live L calls 100 | 0.992 (0.958-1.014) | noise band (under median) |
| rs/llvm | wkind L calls 100 | 0.999 (0.963-1.008) | noise band (under median) |
| rs/llvm | block L calls 1000000 | 1.102 (1.076-1.112) | over hand in every run |
| rs/llvm | slots L calls 1000000 | 1.222 (1.200-1.236) | over hand in every run |
