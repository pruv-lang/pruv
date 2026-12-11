# sessrow (LMAP-DR, re-ported by LMAP-XP, re-shaped by LMAP-ADR): the decision half of Lair `sessionSummary`

Port of Lair commit **dc75b4738** `src/backend/session-summary.ts` `sessionSummary` (l29-83): the queue / compaction /
delegation counts, `workingSince`, and the five optional flags (unread, asking, chatFolderPath, parentId, openQuestion).
Not ported: the record assembly (id, title, spreads of other fields), `SummaryParts`, `WireText`. The host builds the
record from these results and copies the winning `workingSince` stamp.

LMAP-XP moved the pin from 74dc1179 to dc75b4738 and rewrote the folder in Rust shape. Lair added
`autoCompactTokens`, `effectiveAutoCompactTokens` and `scheduled.onlyScheduled` (a third `canDeleteWithSchedule`
parameter); all three are record assembly, so the ported outputs are unchanged.

Hand Rust first (`hand/sessrow.rs`), then `root.pruv` with the same types and fns in the same order.

## Entries

Signatures as the hand writes them; Pruv takes `Vec<T>` for `&[T]` and `Option<T>` for `Option<&T>`.

| entry | result | Lair lines |
|---|---|---|
| `row_counts(queue: &[QueueState], comps: &[Comp], delegs: &[Deleg])` | `RowCounts { queued, held, compacting, summarizing, delegating, delegating_commands }` | l31-34, l39-54 |
| `working_since(last: Option<&LastTurn>, comps, delegs)` | `Option<Since>`: `LastTurn`, `Compaction(j)` or `Delegation(j)` (earliest stamp, first wins a tie) | l35-38, l41-54 |
| `row_flags(attn: &[Attn], chat_folder: Option<&ChatFolder>, project_path, has_parent, parent_live, last: Option<&LastTurn>, running)` | `RowFlags { unread, asking, chat_folder, parent, open_question }` | l63, l66-69, l72 |

Helpers: `has_open_question` (`hasOpenQuestion`, src/backend/sub-sessions.ts l71-77), `stamp_before` (JS `<` on stamps),
`before_best` (reads the best stamp back through `Since`), `attention_marks` (one walk, stops when both marks are found).

Host reads: absent arrays are empty; `queue[j]` is the item's state; `last` is the last turn (`None` when there is none,
the TS 'idle') with its status, stamp and async question count (0 absent); `chat_folder` is `None` when absent and its
`path` is '' when absent (the Lair rule tests the string for truthiness, so '' is not an extra sentinel);
`Attn.conflict` is `sync === 'conflict'`; `Comp.summary` is `kind === 'summary'`. A stored status outside the union maps
to `Unknown`; a delegation mode outside the union maps to any variant but `Command`.

`bench/l3/subidle` has its own `has_open_question` with a different signature.

## Shape (old -> new, LMAP-ADR)

| old (LMAP-XP) | new |
|---|---|
| `last: Option<TurnStatus>` + `last_created_at` ('' without a turn) + `has_turn` + `async_questions` | `Option<LastTurn>` |
| `chat_folder_made` + `chat_folder_path` ('' without a folder) | `Option<ChatFolder>` |
| `queue_held: [bool]` | `QueueState { Pending, Held, Waiting }` list |
| `struct Since { from: From, index: usize }` + `enum From` | `enum Since { LastTurn, Compaction(usize), Delegation(usize) }` |

Structure differences between hand and Pruv: 0 (fns and types).

## How to run

```
PRUVC_RS=<main checkout>/pruvc-rs/target/release/pruvc python3 bench/l3/sessrow/run.py            # cases, mutants, perf
python3 bench/l3/sessrow/run.py --only cases|mutants|perf [--seed N] [--random N] [--rounds N] [--cells M,L]
python3 bench/l3/sessrow/run.py --lair-copy DIR   # DIR/src/backend/{session-summary,sub-sessions}.ts at dc75b4738
```

`run.py` checks the judged lines (src/backend/sub-sessions.ts l71-77 `hasOpenQuestion`, src/backend/session-summary.ts
l6-83 `SummaryParts` and `sessionSummary`) by line range and sha256, writes them to `work/lair/lair.ts`, and `judge.mjs` runs them in Node (types stripped). Each case is judged twice:
as is (TS, UTF-16 order) and on stamps mapped to fixed-width hex code points (spec, code-point order). Hand and Pruv are
compared to the spec line, including which source `Since` names; a case where TS and spec differ is a KD-1 case (run.py
checks only the stamp differs and the case holds a supplementary character).

## Behaviour sorted (intent / bug / accident)

- Intent: 'held' queue items are held, every other state counts as queued; a waiting-approval turn is not working; only
  running compactions / delegations count; a sync item counts as unread only on a conflict; `chatFolder.path` '' counts
  as absent (truthy test); openQuestion only when nothing runs.
- Accident: stamps are compared as text, in UTF-16 order (KD-1). Stamps in other formats (offsets, no milliseconds)
  compare lexically, not by instant; Lair writes `toISOString()` stamps, so the port keeps the text compare. A tie keeps
  the first source (strict `<`).
- Bug: none found.

## Known differences

| row | TS | port | spec judge |
|---|---|---|---|
| KD-1 | `at < current` compares UTF-16 code units | `stamp_before` compares UTF-8 bytes (= code-point order) | the same Lair lines on stamps mapped to 6-hex-digit code points; differs only for a supplementary character against U+E000..U+FFFF at the first differing position (not reachable with ASCII ISO stamps) |

A lone surrogate in a stamp or path is not UTF-8: converting it is the host's job and no case makes one.

## Contracts

- `row_counts`: `queued + held == len(queue)`, held 0 / len iff no / every item is `Held`; compacting and summarizing equal
  the `exists`; `summarizing ==> compacting`; delegating bound, 0 / len iff no / every running;
  `delegating_commands <= delegating`, 0 iff no running command.
- `working_since`: `None` iff the last turn is not running / stopping and no compaction or delegation is running; a
  `Some` names a live source and a payload index is inside its list.
- `stamp_before`: '' is before any non-empty stamp, nothing is before ''; a smaller / larger first byte decides.
- `row_flags` / `attention_marks`: one equality per field (the chat folder as length + per-byte equality).
- Not stated: that the `Since` source is the earliest one. It is pinned by cases and mutants.

## Results (LMAP-ADR, 2026-12-11, PC Linux, main c668bfe8 + this change)

- Source: 85 lines in 2 ranges match dc75b4738 (line number, sha256).
- Cases: 4,864 = 565 boundary + 299 fixed + 4,000 random (seed 1); 24 KD-1. rs/rust 0 unexplained differences, rs/llvm 0.
- Mutants (rs/rust): 17 of 17 killed: 14 rejected by the verifier, 3 detected by cases (`since_tie` 137,
  `turn_order_swapped` 740, `deleg_vs_comp` 508).
- Structure: 7 fns and 15 types, 0 differences.

### Perf (smoke; PC Linux, 9 rounds, median, hand and Pruv alternated; time ratio = Pruv / hand)

M: 1,000 items, 1,000 calls; L: 100,000 items, 10 calls. The machine was not quiet: hand times moved by up to 2x between
runs, so single cells are weak evidence. "Before" is the old shape on the same machine.

| backend | entry | size | before | after, run 1 | after, run 2 |
|---|---|---|---|---|---|
| rs/rust | `working_since` | M | 1.204 | 1.409 | 0.627 |
| rs/rust | `row_flags` | M | 1.022 | 1.665 | 1.112 |
| rs/rust | `row_counts` | M | 1.290 | 1.630 | 1.304 |
| rs/rust | `working_since` | L | 1.121 | 1.893 | 1.415 |
| rs/rust | `row_flags` | L | 1.013 | 0.571 | 1.169 |
| rs/rust | `row_counts` | L | 2.130 | 1.831 | 1.633 |
| rs/llvm | `working_since` | M | 0.462 | 0.619 | 0.599 |
| rs/llvm | `row_flags` | M | 1.426 | 1.680 | 1.362 |
| rs/llvm | `row_counts` | M | 1.267 | 0.845 | 0.751 |
| rs/llvm | `working_since` | L | 0.447 | 0.835 | 1.072 |
| rs/llvm | `row_flags` | L | 1.395 | 1.694 | 1.315 |
| rs/llvm | `row_counts` | L | 1.159 | 1.323 | 1.094 |

Memory: no allocation and no peak heap in either lane, except rs/llvm `row_counts`, which allocates once per call
(8,000 B at M, 800,000 B at L): the host binding collects the `Vec<QueueState>` param (LMAPAAI-P8 family). Max RSS is
equal in every cell.

## Gaps

- LMAPADR-P1..P11: every cell over 1.0x in time or memory.
