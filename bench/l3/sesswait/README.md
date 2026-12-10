# LMAP-DN / LMAP-ABL: session waiting kind and run / attach state (Lair @ dc75b4738)

What a session is waiting on: the live pending approval of the last turn (`livePending`) and the waiting kind shown for
the session (`waitingKind`), plus the run block and free attachment slots of a session (`sessionRunOf`). Hand Rust first
(`hand/sesswait.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the exact Lair
lines as the judge.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/session-run.ts` `ATTACHMENTS_PER_REQUEST` | 7 | `attachments_per_request() -> usize` |
| `src/backend/requests/common.ts` `RUNNING` | 13 | `is_running(status: TurnStatus) -> bool` |
| `src/backend/pending-approval.ts` `livePending` | 6-14 | `live_pending(last: Option<TurnStatus>, approvals: Vec<Approval>) -> Option<usize>` (index of the first pending approval of a running last turn) |
| same file, `waitingKind` | 16-21 | `waiting_kind(terminal: Option<Terminal>, last: Option<TurnStatus>, approvals: Vec<Approval>) -> Option<WaitingKind>` |
| `src/shared/session-run.ts` `SESSION_RUN_BLOCK_CODES` | 15 | `enum RunBlock` |
| `src/backend/session-run.ts` `ENDING_TEXT`, `ENDING_WIRE`, `sessionRunOf` | 9, 12, 15-20 | `run_block(locked: Option<RunBlock>, ending: bool, storage_error_empty: bool) -> Option<RunBlock>` and `attach_slots(pending: i64) -> i64` |

Host side (not ported): `ENDING_TEXT` / `ENDING_WIRE` and every `wire(...)` key (texts and i18n keys stay on the host;
the port returns codes), the `locked` block object itself (the host passes its code and keeps the object, the judge
checks identity), `storageError`'s text (the port takes only "is it empty"), `steerFiles` (passed through), and
`livePending`'s `last` (the host already holds `turns.at(-1)`). Callers for context: `src/backend/attention.ts:7`,
`src/backend/requests/cli.ts:5`, `src/backend/service.ts:43` (pending-approval); `src/backend/app-request.ts:28`,
`src/backend/pending-attachments.ts:5`, `src/backend/attachment-clips.ts:7`, `src/backend/multi-send.ts:12`,
`src/backend/service.ts:139` (session-run).

Types (variant order = the Lair unions / arrays; the number is the code the test case lines use, harness.rs turns it
into the variant):

| type | variants |
|---|---|
| `TurnStatus` | Running 0, WaitingApproval 1, Stopping 2, Completed 3, Failed 4, Interrupted 5, Unknown 6 (`None`: no turn) |
| `ApprovalStatus` | Pending 0, Accepted 1, Declined 2, Expired 3 |
| `ApprovalKind` | Command 0, FileChange 1, Question 2, Elicitation 3, BrowserOrigin 4, BrowserHandoff 5, BrowserAction 6, McpTool 7, AppAction 8 |
| `TerminalState` | Working 0, Waiting 1, Asking 2, Ended 3 (`Terminal { state: None }`: a terminal without `state`) |
| `WaitingKind` | Approval, Question |
| `RunBlock` | Foreign 0, RestartRequired 1, Folder 2, EngineRetired 3, EngineUnknown 4, ResultUnknown 5, Ending 6, Storage 7 |

Records: `Approval { status, kind }`, `Terminal { state: Option<TerminalState> }`. `approvals` absent and `[]` are the
same empty list for the port.

## Run

```
python3 bench/l3/sesswait/run.py --only structure         # hand vs root.pruv: types, fns, per-fn form
python3 bench/l3/sesswait/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/sesswait/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/sesswait/run.py --only perf --rounds 9   # smoke: M, L and T cells vs hand
```

`cases` and `mutants` need Node 26 and the Lair repository (`LAIR_REPO`, default `~/Projects/lair`), or
`--lair-copy DIR` holding the four source files (`src/backend/requests/common.ts`, `src/shared/session-run.ts`,
`src/backend/pending-approval.ts`, `src/backend/session-run.ts`) at dc75b4738 (on a machine without the repository,
`work/gapfix14c7/prep_lair_copy.py bench/l3/sesswait` makes one). run.py cuts the judged ranges by line number, checks
each against its sha256, and joins them after one glue line (a `wire` stub) into the judge's `lair.ts` (Node erases only
types). `perf` needs no Lair source. `PRUVC_RS` selects an existing compiler. Outputs go to `work/` (ignored). Every run
also checks the structure.

Case forms: `C` the constants; `R` RUNNING over every turn status and "no turn"; `P` / `K` a session (no turns; earlier
turns holding pending approvals that must not count; last turn with each status, approvals absent / empty / each status
x kind in shapes with the pending first, last, absent or repeated; `K` also with no terminal, a terminal without `state`
and each terminal state); `S` sessionRunOf (locked each code or absent x ending x storageError '', 'disk full', ' ', '0'
x steerFiles, pending 0, 1, 15, 16, 17, 100, -1, -16, 2^53-1, -(2^53-1)+16 and +1, +-2^31). Random cases (4000, seed 1)
mix all forms; 699 fixed cases follow them (every last status x approvals absent / empty / one of each status x kind,
pending first / last / twice, every terminal shape, every locked code x ending x storageError, the pending bounds). The
judge also checks `livePending`'s `last` and the approval object's identity, the locked block's identity, `steerFiles`,
and the storage / ending texts.

## Known differences

- KD-1 (domain): `attach_slots` requires `-(2^53-1) + 16 <= pending <= 2^53-1`. Below that `16 - pending` leaves the JS
  safe-integer range and Node rounds it (pending -(2^53-1) gives 9007199254741008, i64 gives ...007). The host passes a
  count of pending attachments (>= 0), so the bound is far outside real input; a fractional or non-number `pending` is
  outside the port's domain too (the host type is a count).

No bug or accident rows.

## Results (2026-12-11, LMAP-ABL, PC Linux, main e049edab + this re-port)

- Source: 27 judged lines in 7 ranges match dc75b4738 (sha256). No judged line changed from 2b94c19e.
- Cases: 5530 (C 1, R 215, P 2058, K 2080, S 1176; 4831 as before + 699 fixed). rs/rust: **0 unexplained
  differences**. rs/llvm: **0 unexplained differences**.
- Mutants (rs/rust): 13 of 13 killed: 12 rejected by `ensures`, 1 detected by cases (`kind_first_only`, 88 cases).
- Structure: 8 types and 6 fns, same members and order, same while / for / if / match / == count per fn. Diff 0.

### Perf (smoke; PC Linux, idle; 9 rounds, median; ratio = Pruv / hand)

| cell | rs/rust | rs/llvm |
|---|---|---|
| `waiting_kind` M (1,000 approvals) | 0.999 | 1.000 |
| `waiting_kind` L (100,000) | 1.013 | 0.967 |
| `waiting_kind` T (one approval) | 1.071 | 1.330 |
| `live_pending` M | 1.005 | 0.987 |
| `live_pending` L | 0.999 | 0.991 |
| `run_block` M run / L run | 1.009 / 0.997 | 1.606 / 1.642 |
| `attach_slots` M run / L run | 1.236 / 1.216 | 1.218 / 1.228 |

0 allocations and 0 peak heap bytes in every lane; max RSS equal (Pruv / hand 1.000). rs/llvm `run_block` is over 1.5x:
the `Option<RunBlock>` param and result pass through memory words with a `match` on each side of the call (GAPS
LMAPABL-P7). Every cell over 1.0x has a GAPS row (LMAPABL-P1..P11).

## Contracts

- `attachments_per_request`: 16.
- `is_running`: true exactly for Running, WaitingApproval, Stopping.
- `live_pending`: a result is in range, is pending and has no pending approval before it; no turn or a turn not running
  gives `None`; a running turn gives `None` exactly when no approval is pending.
- `waiting_kind`: an asking terminal -> Approval; any other terminal -> `None`; no terminal and no running turn ->
  `None`; running -> `None` exactly when none is pending; when the first approval is pending, Question exactly when its
  kind is Question or Elicitation.
- `run_block`: locked -> it; else ending -> Ending; else non-empty storage error -> Storage; else `None`.
- `attach_slots` (`requires` KD-1's range): `pending <= 16` -> `16 - pending`; `pending > 16` -> 0.

## Gaps

- `waiting_kind`'s kind mapping is pinned by `ensures` only for a pending first approval; a pending one later in the list
  is pinned by cases (`kind_first_only` mutant).

## Earlier counted perf

The REMEAS-3 / REMEAS-4 tables measured the i64-code port (before LMAP-ABL); see git history.
