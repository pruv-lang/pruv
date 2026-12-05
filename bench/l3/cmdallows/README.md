# LMAP-AM: command allow list (Lair `src/backend/command-allows.ts` @ 657ef63e)

The per-session "always allow this command" list: key equality, the repeat mark rule, find, add (update or push, then
evict the oldest `at` past 50), remove by id, and one page of 20. Hand Rust first (`hand/cmdallows.rs`), Pruv in the
same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit 657ef63e)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `src/shared/requests/command-allows.ts` `COMMAND_ALLOWS_MAX` / `COMMAND_ALLOW_COMMAND_MAX` / `COMMAND_ALLOWS_PAGE` | 7-14 | three consts (run.py checks them against the TS literals) |
| same file, `interface CommandAllow` | 20-28 | `struct CommandAllow` (6 String fields + `from: i64`, 0 absent / 1 `'local'` / 2 `'device'`) |
| same file, `interface CommandAllowList` | 42-46 | `Page` (internal) + three per-field entries |
| `src/backend/command-allows.ts` `sameCommandAllowKey` | 12-14 | `same_command_allow_key` (the 4+4 key fields as `str`) |
| `repeatableCommand` | 17-19 | `utf16_len` + `repeatable_command` (`.length` counted in UTF-16 units) |
| `findCommandAllow` | 22-24 | `find_command_allow` -> index, -1 for `undefined` |
| `addCommandAllow` | 30-43 | `at_less`, `own`, `copy_allow`, `add_command_allow` (`next` as its 7 fields) |
| `removeCommandAllow` | 46-49 | `remove_command_allow` (internal) + `_items` / `_removed` |
| `commandAllowPage` | 52-58 | `command_allow_page` (internal) + `_items` / `_total` / `_next_offset` |

Not ported: `validCommandAllow`, `readCommandAllows` (brief). The judge runs 73 lines in 4 pieces (the type-only imports
at 3-6 are left out; Node strips the types), each asserted once against the file at 657ef63e.

## Run

```
python3 bench/l3/cmdallows/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/cmdallows/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/cmdallows/run.py --only perf --rounds 21   # M/L cell (n = 2000, 20000) vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 657ef63e:...`), or `--lair-copy DIR` holding the two `src/`
files at that commit. Outputs go to `work/` (ignored). Every run also checks the three limits and the structure
(fn names of root.pruv and hand in file order).

## Results (2026-12-04, PC Linux lane)

- Source: 73 lines in 4 pieces match 657ef63e once each. Limits: root.pruv and hand match the TS literals.
- Cases: 4272 (K 623, R 413, F 569, A 1198, X 630, G 839; boundary pins + 4000 random, seed 1).
  rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**. KD rows judged by spec: 1 (A, KD-1).
  The judge also asserts every function leaves its argument list unchanged.
- Mutants (rs/rust): 28 of 28 killed, none survived. 16 detected by cases, 11 rejected by `ensures`, 1 by
  `invariant_preserved` (`page_bound`). (`page_total` was rewritten to `total: n + 1` after the lane run, whose form
  was refused as `foreign_move`; the new form was checked with one pruvc compile: `ensures`.) Kept out as equivalent: `a[k] < b[k]` -> `<=` in `at_less` (bytes differ
  there), page `offset > 0` -> `>= 0` (offset 0 gives from 0 either way), `end = from + PAGE`. The negative bound
  `offset >= -MAX_SAFE_INTEGER` was dropped from both ports: `offset > 0` already implies it (its mutant survived as
  equivalent on the first run).
- Structure: 15 fns in root.pruv, 15 in hand, same names in the same order. Diff 0.

### Perf (PC Linux lane, 21 rounds, median; ratio = Pruv / hand; allocs per round equal on every row)

| lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
|---|---|---|---|---|
| add (50-item list, n adds chained) | 1.008 | 0.853 | 1.366 | 1.389 |
| find (key of the last item) | 0.988 | 1.523 | 30.6 | 12.1 |
| page (walk all pages, 3 entries per page) | 1.497 | 14.23 | 37.1 | 360 |
| remove | 1.016 | 0.960 | 1.371 | 1.145 |
| repeat | 0.995 | 1.009 | 0.971 | 0.970 |

Cause (from the generated code, not split by timing): every entry that takes `Vec<CommandAllow>` first walks the whole
list checking the 6 string lengths of each element against 2^40 (rs/rust `for pruv_elem in list.iter()` in the entry
glue; rs/llvm `scan.list` after `pruv_owned_check_v1`). The hand has no such loop. That is PERFRM4-E1 (GAPS.md, lane F:
one bound from the Vec type instead of a per-element loop). It dominates where the body is small next to the list:
`page` reads 20 items but scans n per call, 3 calls per page, n/20 pages, so the ratio grows with n (1.5 -> 14 on
rs/rust). rs/llvm adds non-inlined cross-object calls (LG-4) and the element scan through the C ABI; add/remove at
1.1-1.4 are in the PERFRM4-E3 / LG-4 group. No workaround in the port.

## Contracts

- `same_command_allow_key`: true -> the four length pairs are equal.
- `utf16_len`: 0 <= result <= 2*len(s); a non-empty text with an ASCII first byte has >= 1 (loop invariants).
- `repeatable_command`: `!result || (len(shown) == len(original) && len(shown) >= 1)`.
- `find_command_allow`: -1 <= result < len(list).
- `add_command_allow`: 1 <= len(result) <= 50, len(result) <= len(list) + 1, and len(result) is 50 or >= len(list);
  eviction loop invariants keep `oldest < i <= len(items)`.
- `remove_command_allow`: `removed == (len(items) != len(list))`.
- `command_allow_page`: total == len(list), len(items) <= 20, next_offset is -1 or in [max(1, len(items)), len(list));
  a bad offset gives a full first page (or the whole list); a good offset below len(list) gives >= 1 item.
- Every list parameter: `requires len(list) < 2^30` (LIST_LIMIT, for `vec_push`). Hand has no such bound; unreachable
  for a 50-item list.

## Intent / bug / accident

- **Intent (kept):** first item with the key is updated (duplicates past it untouched); `from` falsy deletes the field;
  eviction picks the first of equal oldest `at`s; `removeCommandAllow` drops every item with the id; a bad offset
  (non-number, non-safe-integer, <= 0) means page 0; `nextOffset` only when more items follow.
- **Accident (KD-1, judged by spec):** `item.at < items[oldest].at` compares UTF-16 units; the port compares UTF-8
  bytes via `at_less`, which calls `str_cmp` (LMAPDR-G1). They differ only when two `at`s first differ at a BMP char >= U+E000 against an astral char (pin:
  `'a￿'` vs `'a\U00010000'`). `at` is an ISO time in Lair, so unreachable in practice. spec.ts =
  lair.ts with `Buffer.compare` on that line; 1 case hits it.
- **Not a gap (brief):** `sameCommandAllowKey` is exact equality, no Unicode normalisation (pins `é` composed vs
  decomposed: different keys on both sides).
- No bugs found in the Lair lines.

## Shape notes and gaps

- Struct results with a Vec of records are split into per-field entries (`_items` / `_removed`, `_items` / `_total` /
  `_next_offset`), the LMAPAH-G1 shape, on both back ends so the hand matches. rs/rust would admit the struct result.
- `offset: unknown` -> `is_int: bool` (Number.isInteger, the driver's encoding) + `offset: i64` (saturated); the
  isSafeInteger range test is `offset <= 9007199254740991` with `offset > 0`.
- `vec_get::<CommandAllow>` cannot be bound to a local (foreign-owned type), so the field reads are inlined; a String
  field passed to a `str` parameter is lent as `as_str()`. `own(s)` makes one allocation per copied field (hand the same).
- Blocking gaps: none; all six functions run on rs/rust and rs/llvm. Perf debt: PERFRM4-E1 (both), PERFRM4-E3 / LG-4
  (rs/llvm), see above.
