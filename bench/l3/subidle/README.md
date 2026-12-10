# LMAP-CZ: sub-session idle and limit checks (Lair @ dc75b4738)

The sub-session checks: the running limit (`runningLimitOf`), open async questions (`hasOpenQuestion`), open browser
waits (`hasOpenWait`), the idle test (`isIdle`) and where a limited child's request waits (`childWait`). Hand Rust first
(`hand/subidle.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the exact Lair
lines as the judge. Re-ported in Rust shape on 2026-12-11 (LMAP-ACD): enums instead of `i64` codes, row records
instead of parallel arrays, `usize` positions, `Option` instead of sentinels.

## Pieces (Lair commit dc75b4738)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/sub-session-types.ts` `SUB_SESSION_LIMITS.running` | 9 | `default_running_limit() -> i64` (3) |
| `src/backend/sub-sessions.ts` `runningLimitOf` | 67-69 | `running_limit_of(setting: Option<i64>) -> i64` |
| same file, `hasOpenQuestion` | 75-77 | `has_open_question(has_turn: bool, async_questions: usize) -> bool` (the array length, 0 when absent) |
| `src/backend/browser-wait.ts` `hasOpenWait` | 19-21 | `has_open_wait(waits: Vec<Wait>) -> bool` ([] when any link is absent) |
| `src/backend/sub-sessions.ts` `isIdle` | 80-88 | `is_idle(running, last_questions: usize, last_waits: Vec<Wait>, queue: Vec<Queued>, delegs: Vec<Deleg>, turns: Vec<TurnRow>, recovery_reserved, main_apply_reserved) -> bool` with `queue_busy`, `delegation_busy`, `turn_blocked` |
| same file, `childWait` | 555-558 | `child_wait(parent_id: str, parent_title: Option<String>) -> ChildWait { session_id, title, children }`; field entries `child_wait_title`, `child_wait_session_id`, `child_wait_children`; `.trim()` is `space_at` / `space_before` (`-> Option<usize>`) over UTF-8 bytes with the exact JS whitespace set |

Types: `WaitState`, `QueueState`, `DelegStatus`, `Origin`, `PlanStatus`, `TurnStatus` (the members of the Lair string
unions, in their order); `Wait { state }`, `Queued { state }`, `Deleg { status, origin: Option<Origin> }`, `TurnRow { plan: Option<PlanStatus>, status }`.
The last turn (`turns.at(-1)`) exists when `turns` is non-empty; `last_questions` / `last_waits` are its fields.

Host side (not ported): the `deps` callbacks (`isRunning`, `recoveryReserved`, `mainApplyReserved`, `session`) are
answered by the host and passed as bools / `Option<String>`; `child.parent!` is a host precondition. Callers for
context: `src/backend/service.ts:625, 3710, 3838` and `src/backend/remote-meta-settings.ts:59`,
`src/backend/settings-compare/keys.ts:94` (runningLimitOf), `src/backend/sub-sessions.ts:176, 479` (isIdle).

Kept on purpose:

- `running_limit_of` stays `Option<i64>`: the setting is any number and the cases include negatives.
- Waits and queue rows are one-field records `Wait { state }` / `Queued { state }`, not bare `Vec<WaitState>` /
  `Vec<QueueState>`: on rs/llvm a bare fieldless-enum Vec is collected into a new Vec on every call (GAPS LMAPAAI-P8:
  `is_idle` M 2.282x, 2 allocations per call against 0). With the records the rows pass without a copy (0.985x, 0).
- The hand takes `&[T]`; the generated bindings take `&Vec<T>`. Hand loops are `for`, Pruv loops are `while`.

## Run

```
python3 bench/l3/subidle/run.py --only structure         # fns, types and per-fn loop / if / match / == counts vs hand
python3 bench/l3/subidle/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/subidle/run.py --only mutants           # root.pruv mutants on rs/rust (add --no-verify: cases only)
python3 bench/l3/subidle/run.py --only perf --rounds 9   # smoke: M and L cells vs hand, time and memory
```

`cases` needs Node 26 and a Lair checkout (`LAIR_REPO`, default `~/Projects/lair`; read with `git show dc75b4738:...`),
or `--lair-copy DIR` holding the three source files at that commit. run.py keeps no Lair text: `RANGES` names 4 ranges
(33 lines) by line number and sha256, checks them and joins them into the judge's `lair.ts` (Node erases only types).
`PRUVC_RS` selects an existing compiler. Outputs go to `work/` (ignored). Every run also checks the structure.

Case forms: `L` the limit (setting absent, 0, 1, 3, 8, 9, -1, +-2^53-1, random); `Q` / `W` a turn (undefined, no field,
empty, 1..5 questions; no browser, no waits, waits with each state); `I` a session (turns with each status and plan
status, last-turn questions and waits, earlier-turn questions and waits that must not count, queue with each state or
absent, delegations with each status x origin or absent, each deps flag); `C` / `D` childWait (no parent session; titles
with every trim-set member alone and around `x`, near misses U+0085, U+180E, U+200B, U+200C, U+2060 and lead-byte
lookalikes, empty, all blank, non-ASCII; parent ids '', ASCII, Korean), `C` through the struct entry, `D` through the
three field entries. Random cases (4000, seed 1) mix all forms. 35 fixed cases (counted apart) add: no turns with a
queue or delegation list, a turn that is plan-pending and waiting-approval at once, a running delegation with each
origin, each queue state alone, closed waits on the last turn with questions on an earlier one, and trim-set members at
the cut bounds.

## Known differences

None. `trim()` is ported with the exact ECMAScript WhiteSpace + LineTerminator set as UTF-8 byte forms (U+0085 and
U+180E are outside it, as in Node). Inputs are valid UTF-8, so lone surrogates (possible in a JS title) are out of the
port's domain. The cut is guarded by `is_char_boundary` on both ends (always true for valid UTF-8, since the set members
are whole code points; the hand slices with the same check). No bug or accident rows.

## Results (2026-12-11, LMAP-ACD; cases and mutants on the Mac, base eec04644)

- Source: 33 judged lines in 4 ranges match dc75b4738 (number, sha256).
- Cases: 6276 generated + 35 fixed = 6311 (L 419, Q 204, W 203, I 1661, C 1912, D 1912), **0 unexplained differences**
  on rs/rust and on rs/llvm.
- Mutants (rs/rust), verified: 15 total, 9 rejected by pruvc, 6 killed by cases, 0 survived. With `--no-verify`: 13
  killed by cases, 2 survive (`question_turn`, `idle_last_turn`). Both change only the answer for "no turn, but
  questions > 0", which no `Session` can express, so only the `ensures` can reject them.
- Structure: 14 fns and 11 types, diff 0.
- The `is_idle` biconditional over the enum rows proves as one `ensures` on both back ends.

### Perf smoke (2026-12-11, PC Linux WSL, main eec04644 + this port, 9 alternating rounds; ratio = Pruv / hand)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| `is_idle` (M 50 turns / 20 queue / 20 delegations; L 2,000 / 500 / 500) | 1.059 | 1.041 | 0.985 | 0.909 |
| `child_wait_title` (M 10,000 / L 1,000,000 calls) | 1.058 | 1.038 | 0.986 | 1.034 |

Memory: allocations per round and peak heap equal to hand in every cell (`is_idle` 0 / 0; `child_wait_title` one per
call, peak 200 B); max RSS equal or lower.
## Contracts

- `default_running_limit`: 3. `running_limit_of`: the setting when some, else 3.
- `has_open_question`: `result == (has_turn && async_questions > 0)`.
- `has_open_wait`, `queue_busy`, `delegation_busy`, `turn_blocked`: result equals the `exists` over the rows.
- `is_idle`: one biconditional with every condition of `isIdle` (so a dropped or flipped check fails).
- `space_at` / `space_before`: when some, a width 1..3 inside the bounds; `Some(1)` for each ASCII space, `None` for any
  other ASCII byte.
- `child_wait_title`: None -> a byte copy of `parent_id`; '' -> `parent_id`; a title whose first and last bytes are
  visible ASCII -> a byte copy of the title.
- `child_wait_session_id`: a byte copy of `parent_id`. `child_wait_children`: true. `child_wait`: children true,
  session_id a copy of `parent_id`, None -> title a copy of `parent_id`.

## Gaps

- The non-ASCII members of the trim set are pinned by cases and mutants, not by `ensures` (the contract pins the ASCII
  edges and the blank fallback).
- Perf cells over 1.0x: GAPS LMAPACD-P1..P5 (the largest 1.059x). Bare enum Vec entry: LMAPAAI-P8 / LMAPACD-P6.

## History (a5814a70 port, `i64` codes; numbers below are for that older code)

### Results (2026-12-05, PC Linux lane; the Mac gave the same counts)

- Source: 33 judged lines in 4 excerpts match a5814a70 line by line.
- Cases: 6276 (L 419, Q 204, W 203, I 1646, C 1902, D 1902; boundary pins + 4000 random, seed 1).
  The historical run reported **0 unexplained differences** in the cases compared on each back end. With LG-OWNOUT,
  both back ends compare all `C` cases using `child_wait`.
- Mutants (rs/rust): 13 of 13 killed, none survived: 7 rejected by `ensures`, 6 detected by cases (trim set edits:
  U+00A0, U+2000..200A range, U+0085 added, BOM, trailing NBSP lead check, trailing 3-byte check).
- Structure: 21 fns in root.pruv, 21 in hand, same names in the same order. Diff 0.

#### Perf (smoke, loaded; Mac, load average 35..53; 5 rounds, median, hand and Pruv alternated; ratio = Pruv / hand)

| cell | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| `is_idle` (M 50 turns / 20 queue / 20 delegations, 10,000 calls; L 2,000 / 500 / 500, 100,000 calls) | 1.153 | 0.986 | 0.851 | 0.739 |
| `child_wait_title` (M 10,000 / L 1,000,000 calls, titles 0..200 bytes, 10% blank) | 2.193 | 1.270 | 1.078 | 1.386 |

Allocations: `is_idle` 0 both; `child_wait_title` one per call both. The rs/rust `child_wait_title` M cell (2.193) is
load noise: the cell is about 0.35 ms per round, and three reruns of the same runner gave 2.037, 1.066 and 0.949 with
both lanes jumping between ~35 and ~70 ns per call; the generated body is the same loop shape as the hand (see
NOTES / GAPS row). Every other cell is under 1.5x: smoke only, counted in REMEAS-n.

### Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | idle M calls 10000 | 0.760 (0.730-0.895) | at or under hand |
| rs/rust | cwait M calls 10000 | 1.036 (0.998-1.269) | noise band (over median) |
| rs/rust | idle L calls 100000 | 0.826 (0.752-0.837) | at or under hand |
| rs/rust | cwait L calls 1000000 | 1.035 (1.004-1.048) | over hand in every run |
| rs/llvm | idle M calls 10000 | 0.967 (0.876-1.032) | noise band (under median) |
| rs/llvm | cwait M calls 10000 | 0.923 (0.647-1.016) | noise band (under median) |
| rs/llvm | idle L calls 100000 | 0.820 (0.765-0.859) | at or under hand |
| rs/llvm | cwait L calls 1000000 | 0.993 (0.966-1.000) | at or under hand |
