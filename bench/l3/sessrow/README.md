# sessrow (LMAP-DR): the decision half of Lair `sessionSummary`

Port of Lair commit **74dc1179** `src/backend/session-summary.ts` `sessionSummary` (l27-79): the queue / compaction /
delegation counts, `workingSince`, and the five optional flags (unread, asking, chatFolderPath, parentId, openQuestion).
Not ported: the record assembly (id, title, spreads of other fields), `SummaryParts`, `WireText`. The host builds the
record from these results and copies the winning `workingSince` stamp.

Hand Rust first (`hand/sessrow.rs`), then `root.pruv` with the same fns in the same order (structure diff 0).
`has_open_question` and the TurnStatus / DelegationStatus code numbering are copied unchanged from `bench/l3/subidle`
(LMAP-CZ).

## Pieces

| entry | result | Lair lines |
|---|---|---|
| `row_counts(queue_held, comp_status, comp_kind, deleg_status, deleg_mode)` | `RowCounts { queued, held, compacting, summarizing, delegating, delegating_commands }` (ints/bools only, so rs/llvm takes it) | l29-32, l37-50 |
| `working_since(last_status, last_created_at, comp_status, comp_created_at, deleg_status, deleg_created_at)` | -1 none, 0 the last turn, 1 + j compaction j, 1 + len(comp) + j delegation j (earliest stamp, first wins a tie) | l33-36, l39-52 |
| `row_flags(attention_kind, attention_conflict, chat_folder_made, chat_folder_path, project_path, has_parent, parent_live, has_turn, async_questions, running)` | bits: unread 1, asking 2, chatFolderPath 4, parentId 8, openQuestion 16 | l61, l64-65, l67-68 |

Helpers: `stamp_before` (byte loop for JS `<` on stamps), `before_best`, `attention_bits` (one walk, stops when both
bits are found), the code fns, `has_open_question` (copied).

Host reads: absent arrays are `[]`; `queue_held[j]` is 1 for state 'held'; `last_status` is the last turn's code or
`turn_idle()` 7 when there is no turn (`last_created_at` '' then); `chat_folder_path` is '' when absent;
`attention_conflict[j]` is 1 for `sync === 'conflict'`; `async_questions` is the last turn's array length (0 absent).

### Codes

- TurnStatus (subidle): running 0, waiting-approval 1, stopping 2, completed 3, failed 4, interrupted 5, unknown 6; idle 7.
- Compaction status (src/shared/handoff-record.ts): running 0, completed 1, failed 2, interrupted 3, unknown 4. Kind:
  absent 0, summary 1.
- DelegationStatus (subidle): running 0, completed 1, failed 2, timeout 3, stopped 4, interrupted 5, unknown 6.
  DelegationMode: research 0, generate 1, command 2, write 3, check 4.
- AttentionItem kind (src/shared/attention.ts l12): approval 0, question 1, failed 2, unknown 3, held 4, result 5,
  delegation 6, plan 7, checks 8, schedule 9, sync 10, budget 11, browser-wait 12.

## How to run

```
PRUVC_RS=<main checkout>/pruvc-rs/target/release/pruvc python3 bench/l3/sessrow/run.py            # cases, mutants, perf
python3 bench/l3/sessrow/run.py --only cases|mutants|perf [--seed N] [--random N] [--rounds N] [--cells M,L]
python3 bench/l3/sessrow/run.py --lair-copy DIR   # DIR/src/backend/{session-summary,sub-sessions}.ts at 74dc1179
```

`run.py` asserts the judged lines (sub-sessions.ts l67-73, session-summary.ts l6-79) line by line against the Lair
source, writes them to `work/lair/lair.ts`, and `judge.mjs` runs them in Node (types stripped). Each case is judged twice:
as is (TS, UTF-16 order) and on stamps mapped to fixed-width hex code points (spec, code-point order). Hand and Pruv are
compared to the spec line; a case where TS and spec differ is a KD-1 case (run.py checks only the stamp differs and the
case holds a supplementary character).

## Behaviour sorted (intent / bug / accident)

- Intent: 'held' queue items are held, every other state counts as queued (l30 comment); a waiting-approval turn is not
  working (l34 comment); only running compactions / delegations count; a sync item counts as unread only on a conflict
  (l63 comment); `chatFolder.path` '' counts as absent (truthy test); openQuestion only when nothing runs.
- Accident: stamps are compared as text (l34 "ISO 문자열 그대로 비교"), in UTF-16 order (KD-1). Stamps in other formats
  (offsets, no milliseconds) compare lexically, not by instant; Lair writes `toISOString()` stamps, so the port keeps
  the text compare as is. A tie keeps the first source (strict `<`); the copied stamp is the same text either way.
- Bug: none found.

## Known differences

| row | TS | port | spec judge |
|---|---|---|---|
| KD-1 | `at < current` compares UTF-16 code units | `stamp_before` compares UTF-8 bytes (= code-point order) | the same Lair lines on stamps mapped to 6-hex-digit code points; differs only for a supplementary character against U+E000..U+FFFF at the first differing position (not reachable with ASCII ISO stamps) |

## Results (2026-12-05, Mac; the PC Linux lane was busy, exit 91)

- Source: 81 judged lines in 2 excerpts match 74dc1179 line by line.
- Cases: 4565 (boundary pins + 4000 random, seed 1), 18 of them KD-1. rs/rust: **0 unexplained differences**.
  rs/llvm: **0 unexplained differences**.
- Mutants (rs/rust): 10 of 10 killed: 8 rejected by the verifier (`ensures` / invariants: held flag, summary kind,
  command mode, stopping turn, prefix order, sync conflict, empty chat folder path, running open question), 2 detected by
  cases (stamp compare against the last turn swapped: 658 cases; compaction compare dropped: 373 cases).
- Structure: 24 fns in root.pruv, 24 in hand, same names in the same order. Diff 0.

### Perf (smoke, loaded; Mac, load average ~13-15; 5 rounds, median, hand and Pruv alternated; ratio = Pruv / hand)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| `working_since` (M 1,000 / L 100,000 compactions + delegations, 2 of 3 running; M 1,000 calls, L 10) | 0.944 | 1.299 | 1.223 | 1.274 |
| `row_flags` (M 1,000 / L 100,000 attention items, full walk; M 1,000 calls, L 10) | 1.319 | 0.994 | 1.256 | 1.367 |

Allocations 0 on every lane. Every cell is under 1.5x: smoke only, counted in REMEAS-n.

## Contracts

- `row_counts`: `0 <= held <= len`, `queued == len - held`, held 0 / len iff no / every flag; compacting and summarizing
  equal the `exists`; delegating bounds, 0 / len iff no / every running; `delegating_commands <= delegating`, 0 iff no
  running command.
- `working_since`: `-1 <= result < 1 + nc + nd`; `-1` iff nothing is live; a result names a live source (running /
  stopping turn, running compaction, running delegation); with only a live turn the result is 0.
- `stamp_before`: '' is before any non-empty stamp, nothing is before ''; a smaller / larger first byte decides.
- `row_flags` / `attention_bits`: one biconditional per bit (the chat folder bit as length + per-byte equality).

## Gaps

- LMAPDR-G1: Pruv has no text ordering op; `stamp_before` is a byte loop (the hand uses the same loop for parity).
- The "earliest" part of `working_since` is not in `ensures`: stamps are `Vec<String>` elements, which contracts cannot
  read (LMAPDK-C1). It is pinned by cases and the two detected mutants.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.1-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | since M calls 1000 | 1.538 (1.525-1.548) | over hand in every run |
| rs/rust | flags M calls 1000 | 0.965 (0.948-0.972) | at or under hand |
| rs/rust | since L calls 10 | 1.379 (1.357-1.395) | over hand in every run |
| rs/rust | flags L calls 10 | 0.976 (0.954-0.986) | at or under hand |
| rs/llvm | since M calls 1000 | 1.239 (1.228-1.242) | over hand in every run |
| rs/llvm | flags M calls 1000 | 1.529 (1.511-1.563) | over hand in every run |
| rs/llvm | since L calls 10 | 1.114 (1.102-1.121) | over hand in every run |
| rs/llvm | flags L calls 10 | 1.590 (1.550-1.632) | over hand in every run |
