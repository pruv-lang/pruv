# LMAP-DL: board change notices (Lair @ 2b94c19e)

The whole of Lair's `src/logic/board-changes.ts`: `isId` and `boardChanges`, which turns a successful board change
request and its result into the change notices (`BoardChange[]`) other windows reload from. Hand Rust first
(`hand/boardchg.rs`), Pruv in the same structure (`root.pruv`), contracts pin the values. Node runs the Lair lines as
the judge.

## Pieces (Lair commit 2b94c19e)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `switch (request.kind)` (12 kinds + default) | 8-43 | `board_kind(kind) -> i64` (source position 0..11, -1 default) |
| `isId` | 3 | `is_id(is_string, value) -> bool` |
| `list.filter(isId).length` (restore) | 31, 33 | `has_id(ids, is) -> bool` (private) |
| one id copy | 17, 24, 31 | `own(s) -> String` (private; LG-14, a `Vec<String>` element is only a direct argument) |
| `boardChanges`: the changes | 5-44 | `board_changes(kind, ..22 host fields) -> Vec<i64>`, rows `[board_slot, revision, card_source]` |
| `boardChanges`: the `cardIds` local | 5-44 | `card_ids(kind, ..same fields) -> Vec<String>` |

Line 1 is the type-only import. The judge runs 41 lines in 2 pieces (line 3, lines 5-44), each asserted once against
the file at 2b94c19e. Callers for context: `src/desktop/board.ts`, `src/desktop/board-capture-ipc.ts`,
`src/desktop/capture-ai-actions.ts`, `src/desktop/remote-browser.ts`, `src/server/node-consumers.ts`.

Port notes:
- The request / result are per-field params the host reads (LMAPAM-P1): `boardId`, `fromBoardId`, `toBoardId`, the
  result card's `boardId` / `id` as `(is_string, text)`; requested `cardIds` as `(req_is_array, ids, per-id is_string)`;
  the move's `applied` / `conflicts` ids; `revision` as `(present = an integer number, value)`; `truncated` as one code
  (0 falsy, 1 exactly `true`, 2 other truthy; move tests `!= 0`, restore `== 1` and not an array result);
  `result_is_array`; the restore list's ids (the array result, else `cards` when it is an array, else empty).
- Rows: board_slot 0 null, 1 request boardId, 2 result card boardId, 3 from, 4 to; card_source 0 no `cardIds` key,
  1 the result card id, 2 applied ++ conflicts, 3 requested filtered, 4 restored list filtered. The host attaches the
  one `card_ids` list to each row whose card_source is not 0 (both transfer rows share it, as in TS).

Known differences (spec judge in `judge.mjs`, the tag column counts them):
- KD-1: a revision that is not an integer number (a fraction, NaN, Infinity on delete-cards / transfer; any non-number
  on move, which carries `moved.revision` raw) is 0 in the port.
- KD-2: a move `applied` / `conflicts` item whose `id` is not a string (outside `BoardMoveResult`) is `''` in the port.

Contracts (z3): `board_kind` in `[-1, 12)` and -1 for short texts; `is_id` exact; `board_changes` pins every kind's
rows (default empty, create..delete one null row, card kinds one slot-2 row iff both ids, move / delete-cards /
restore empty without a board id, move truncated and non-truncated rows with the revision, restore truncated row,
transfer's 6 / 3 / 3 / 0 cases); `card_ids` lengths per kind (move = applied + conflicts, filters at most the input,
none for `req_is_array == 0`).

## Run

```
python3 bench/l3/boardchg/run.py                  # structure + cases + mutants + perf
python3 bench/l3/boardchg/run.py --only cases     # judged cases on rs/rust and rs/llvm
python3 bench/l3/boardchg/run.py --only mutants
python3 bench/l3/boardchg/run.py --only perf [--rounds 21] [--cells 1000,100000]
```

`cases` needs Node 26 and the Lair checkout (`git show 2b94c19e:...`), or `--lair-copy DIR` holding
`src/logic/board-changes.ts` at 2b94c19e. On the PC Linux lane:
`work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/boardchg/run.py --only cases --lair-copy <copy>'`.

## Results (2026-12-05)

- Structure: 6 fns in root.pruv and hand, same names in the same order (diff 0).
- Cases (PC Linux lane, seed 1, 6000 random): 8,455 cases over all 12 kinds and the default (non-string, empty and
  near-miss kinds), 0 unexplained differences on rs/rust and rs/llvm, hand and Pruv. Spec judge applied on 241 (KD-1)
  and 33 (KD-2) cases.
- Mutants 10/10 killed (Mac): 6 rejected by the verifier (`is_id_empty`, `board_range`, `move_rev`, `move_truncated`,
  `restore_exact_true`, `transfer_from_rev`), 4 by cases (`kind_name` 115, `ids_req_filter` 189, `ids_list_filter` 51,
  `ids_applied_first` 55).

## Perf (smoke, loaded)

Mac, 21 rounds, hand and Pruv alternating per round; one call = one kind of -1..11 over the same request; M = 1,000
and L = 100,000 card ids (every 7th not a string, every 11th empty). Ratio = Pruv / hand; allocations equal on every
cell. Smoke only, counted in REMEAS-2.

| cell | rs/rust | rs/llvm |
|---|---|---|
| board_changes M | 1.019 | 1.368 |
| card_ids M | 1.011 | 1.125 |
| board_changes L | 1.000 | 1.374 |
| card_ids L | 1.034 | 2.015 (load; same binary again 0.962, 1.000) |

The rs/llvm card_ids L cell over 1.5x is load (Mac 1-min load 35 then): the hand lane in that runner was 1.7x the hand
lane in the rs/rust runner, and two reruns of the same binary give 0.962 and 1.000. The entry glue does not split hand
and Pruv there: `Vec<String>` params are O(1) views (`pruv__strings_view`), the result is adopted in place, allocations
are equal (311,760 per round both).

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | board_changes n=1000 | 0.876 (0.865-0.957) | at or under hand |
| rs/rust | card_ids n=1000 | 0.969 (0.935-0.998) | at or under hand |
| rs/rust | board_changes n=100000 | 0.858 (0.841-0.888) | at or under hand |
| rs/rust | card_ids n=100000 | 0.980 (0.970-0.990) | at or under hand |
| rs/llvm | board_changes n=1000 | 0.838 (0.817-0.895) | at or under hand |
| rs/llvm | card_ids n=1000 | 1.137 (1.110-1.168) | over hand in every run |
| rs/llvm | board_changes n=100000 | 0.805 (0.720-0.818) | at or under hand |
| rs/llvm | card_ids n=100000 | 1.064 (0.984-1.100) | noise band (over median) |
