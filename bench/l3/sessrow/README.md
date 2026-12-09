# sessrow (LMAP-DR, re-ported by LMAP-XP): the decision half of Lair `sessionSummary`

Port of Lair commit **dc75b4738** `src/backend/session-summary.ts` `sessionSummary` (l29-83): the queue / compaction /
delegation counts, `workingSince`, and the five optional flags (unread, asking, chatFolderPath, parentId, openQuestion).
Not ported: the record assembly (id, title, spreads of other fields), `SummaryParts`, `WireText`. The host builds the
record from these results and copies the winning `workingSince` stamp.

LMAP-XP moved the pin from 74dc1179 to dc75b4738 and rewrote the folder in Rust shape. Lair added
`autoCompactTokens`, `effectiveAutoCompactTokens` and `scheduled.onlyScheduled` (a third `canDeleteWithSchedule`
parameter); all three are record assembly, so the ported outputs are unchanged.

Hand Rust first (`hand/sessrow.rs`), then `root.pruv` with the same types and fns in the same order.

## Entries

| entry | result | Lair lines |
|---|---|---|
| `row_counts(queue_held: &[bool], comps: &Vec<Comp>, delegs: &Vec<Deleg>)` | `RowCounts { queued, held, compacting, summarizing, delegating, delegating_commands }` | l31-34, l39-54 |
| `working_since(last: Option<TurnStatus>, last_created_at: &str, comps, delegs)` | `Option<Since { from: From, index: usize }>` (earliest stamp, first wins a tie) | l35-38, l41-54 |
| `row_flags(attn: &Vec<Attn>, chat_folder_made, chat_folder_path, project_path, has_parent, parent_live, has_turn, async_questions: usize, running)` | `RowFlags { unread, asking, chat_folder, parent, open_question }` | l63, l66-69, l72 |

Helpers: `has_open_question`, `stamp_before` (JS `<` on stamps), `before_best`, `attention_marks` (one walk, stops when
both marks are found).

Host reads: absent arrays are empty; `queue_held[j]` is `state === 'held'`; `last` is `None` when there is no turn
(`last_created_at` '' then; the TS 'idle'); `chat_folder_path` is '' when absent; `Attn.conflict` is
`sync === 'conflict'`; `Comp.summary` is `kind === 'summary'`; `async_questions` is the last turn's array length (0
absent). A stored status outside the union maps to `Unknown`; a delegation mode outside the union maps to any variant
but `Command`.

`has_open_question` was first copied from `bench/l3/subidle`; this copy now takes `usize` (subidle keeps `i64`).

## Shape (old -> new)

| old (LMAP-DR) | new |
|---|---|
| status / kind / mode / attention `i64` codes and code fns | `TurnStatus`, `CompStatus`, `DelegStatus`, `DelegMode`, `AttnKind` |
| code 7 for no turn | `Option<TurnStatus>` `None` |
| column arrays (`comp_status`, `comp_kind`, `comp_created_at`, ...) | `Vec<Comp>`, `Vec<Deleg>`, `Vec<Attn>` |
| `queue_held: [i64]` | `[bool]` |
| `working_since -> i64` (-1 none, 0 turn, 1 + j, 1 + nc + j) | `Option<Since>` |
| `row_flags -> i64` bit mask and `bit_*` fns, `attention_bits` | `RowFlags`, `attention_marks -> Marks` |
| `i64` counts | `usize` |

Structure differences between hand and Pruv: 0.

`Since` would be `enum Since { LastTurn, Compaction(usize), Delegation(usize) }` in natural Rust. rs/llvm refuses a
`usize` payload in a direct `Option<E>` result (LMAPPLAN132-G1), so both sides use the struct.

## How to run

```
PRUVC_RS=<main checkout>/pruvc-rs/target/release/pruvc python3 bench/l3/sessrow/run.py            # cases, mutants, perf
python3 bench/l3/sessrow/run.py --only cases|mutants|perf [--seed N] [--random N] [--rounds N] [--cells M,L]
python3 bench/l3/sessrow/run.py --lair-copy DIR   # DIR/src/backend/{session-summary,sub-sessions}.ts at dc75b4738
```

`run.py` asserts the judged lines (sub-sessions.ts l71-77, session-summary.ts l6-83) line by line against the Lair
source, writes them to `work/lair/lair.ts`, and `judge.mjs` runs them in Node (types stripped). Each case is judged twice:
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

- `row_counts`: `queued + held == len(queue_held)`, held 0 / len iff no / every flag; compacting and summarizing equal
  the `exists`; `summarizing ==> compacting`; delegating bound, 0 / len iff no / every running;
  `delegating_commands <= delegating`, 0 iff no running command.
- `working_since`: `None` iff the last turn is not running / stopping and no compaction or delegation is running; a
  `Some` names a live source and its `index` is in that list (0 for the last turn).
- `stamp_before`: '' is before any non-empty stamp, nothing is before ''; a smaller / larger first byte decides.
- `row_flags` / `attention_marks`: one equality per field (the chat folder as length + per-byte equality).
- Not stated: that the `Since` source is the earliest one. It is pinned by cases and mutants.

## Results (LMAP-XP, 2026-12-10, on main 72353c04)

- Source: 85 judged lines in 2 excerpts match dc75b4738 line by line.
- Cases (Mac): 4,800 = 565 boundary + 235 fixed (control characters, `"` `\` U+2028 U+2029, empty lists, flag-only
  rows, equal stamps) + 4,000 random (seed 1); 18 KD-1. rs/rust 0 unexplained differences, rs/llvm 0.
- Mutants (rs/rust, Mac): 15 of 15 killed: 13 rejected by the verifier, 2 detected by cases (compare against the last
  turn swapped: 736 cases; compare against a compaction dropped: 507 cases).

### Perf (smoke; Mac arm64, load 1.5, 9 rounds, median, hand and Pruv alternated; ratio = Pruv / hand; main 72353c04)

The PC Linux lane was busy. M: 1,000 items, 1,000 calls; L: 100,000 items, 10 calls.

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| `working_since` | 1.351 | 1.228 | 1.228 | 1.512 |
| `row_flags` | 0.994 | 1.004 | 1.677 | 1.792 |
| `row_counts` | 1.339 | 1.470 | 2.836 | 3.565 |

Memory: rs/rust 0 allocations and 0 peak heap on every cell, like the hand. rs/llvm allocates one view per record Vec
per call (2 for `working_since` and `row_counts`, 1 for `row_flags`; peak 16 kB-4 MB): the host binding converts
`Vec<record>` entry params (GAPFIX20-E1), which is the cause of the rs/llvm cells at 1.5x and above.

Before the re-shape (REMEAS-3, PC Linux, so not the same machine): since M / L rs/rust 1.54x / 1.38x, now
1.35x / 1.23x; flags M / L rs/llvm 1.53x / 1.59x, now 1.68x / 1.79x (the old shape passed `i64` slices without a copy).

## Gaps

- LMAPPLAN132-G1: `Since` is a struct because rs/llvm refuses `Option<E>` results with `usize` payloads.
- LMAPXP-P1..P11: every perf cell over 1.0x.
