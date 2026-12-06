# Phone delegation steer text paging and the direct / retry record picks

This LMAP-NQ piece ports the pure parts of Lair `src/remote/phone-delegation.ts` at commit `ec8f9b03` (read only, via
`git show`; the file is unchanged at Lair HEAD `54e1878a`). Pinned lines: `DELEGATION_STEER_PAGE_CHARS` 54,
`isHighSurrogate` / `isLowSurrogate` 56-57, `delegationSteerText` 64-76, `delegationDirect` 105-114, `retryTails` 117,
`delegationRetry` 125-146. The Node judge asserts each copied line against the Lair copy and then runs the real
TypeScript (types stripped) with a fake host (`view`, `change`, `delegationIds`, `delegationOf`, `lost`, `waiting`) and
compares every entry.

Host (not ported): `host.view` / `host.change`, `delegationOf` / `delegationChangeOf`, the `retryTails` promise chain,
`host.lost()` / `host.waiting()` error building, the string id compare behind the flag arrays, slicing the text by the
returned byte offsets, `delegationApplyPreview`, `delegationChange`, `delegationApproval` (pure forwarding).

## Encoding

| Entry | Inputs and results |
| --- | --- |
| `page_bounds(text, offset_units) -> PageBounds` | Four `i64`: `start_byte`, `end_byte`, `start_units` (the TS `offset`), `next_units` (the TS `nextOffset`, `-1` when the page reaches the end). One byte walk counts UTF-16 units (a 4-byte lead is 2 units, a continuation byte none). The page starts at the first code point that holds unit `offset` (an offset on the low unit of a pair pulls back to the pair) and ends before the first code point that reaches unit `start + 32768` (a pair that would be split stays out). The host slices `text[start_byte..end_byte]`; no page text is built. |
| `direct_pick(match_flags) -> i64` | Index of the first record whose `direct.clientRequestId` equals the request id, `-1` = lost. The host builds the flags (empty when the snapshot has no session or another session id). |
| `retry_pick(source_found, source_pending, was_before, same_lineage) -> i64` | `-1` lost, `-2` waiting, else the index of the one record that is not in the `before` set and has the source lineage. Zero or two or more fresh records are lost. |

## Known differences (KD)

- KD-1: a negative or fractional `offset` is mapped by the host (`requires 0 <= offset_units`); the judge uses non-negative integers, including offsets far past the end.
- KD-2: UTF-16 units are counted once from the UTF-8 bytes (LMAP-T `chunks` "Unit choice").
- KD-3: a text with a lone surrogate cannot be a `str` (LMAPKJ-C1); the judge asserts `isWellFormed()` for every fixture, so the unit arithmetic over an already split pair stays with the Node judge.

## Gaps cited

LMAPKJ-C1 (lone surrogates), LMAPJU-G1 (offsets, not a borrowed `str`), LMAPKO-G1 (`text[i]` takes `usize` here, so no widening; the four result fields are `i64` by the entry contract), LMAPHA-G1 (no per-byte UTF-8 validity facts, so `offset == 0 ==> start_byte == 0` is not provable and was dropped from the contract), LMAPKF-C1 (every pick has an ensures an always-lost result cannot satisfy: `page_bounds` pins `start_units + 1 >= offset || start_byte == len`, `direct_pick` is exact for first-match, `retry_pick` pins the chosen record's flags; "exactly one fresh" is judged by Node), LMAPJE-P1 / LMAPKR-P1 (tiny cells are smoke only).

## Results

Check on PC Linux (`linuxrun.sh`, `run.py --lair-copy`): 1246 fixtures (200 random per group, seed 2026), 0 unexplained
differences on rs/rust and rs/llvm for the hand Rust and the Pruv lane; 15/15 mutants killed on both backends (9 by
verification, 6 by the judge).

Perf smoke, PC Linux (7 rounds, median; ratio = Pruv / hand). Smoke only; cells over 1.0x are owed to REMEAS-n.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `page_bounds` L (1 MiB astral text, offset in the middle) | 0.99x | 0.81x |
| `page_bounds` M (40 KB, first page) | 1.00x | 1.00x |
| `direct_pick` tiny (loop in the timer) | 0.94x | 1.69x (LMAPJE-P1) |
| `retry_pick` tiny (loop in the timer) | 0.60x | 2.13x (LMAPJE-P1) |

The two rs/llvm tiny cells are over 1.5x. Cause: the same source is 0.94x / 0.60x on rs/rust, so the split is the rs/llvm
entry glue called from another object (the hand function is inlined, the Pruv entry is not): the LMAPJE-P1 / LMAPKR-P1 /
LMAPHB-P1 family with widened bool args and flag-array params. No new GAPS row; REMEAS-n owns the counted number.

## Run

`python3 run.py --lair-copy <dir with src/remote/phone-delegation.ts> [--perf --rounds 7]` (the PC has no Lair checkout;
without `--lair-copy` the file is read from `/Users/spica4345/Projects/lair` at `ec8f9b03`). Pieces:
`hand/steertext.rs`, `root.pruv`, `pruv.json`, `harness.rs`, `judge.mjs`, `run.py`. Hand Rust walks bytes as `u8` with
`usize` positions and is never widened to `i64` (LMAPHE-S1).
