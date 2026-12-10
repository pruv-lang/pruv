# Phone delegation steer text paging and the direct / retry record picks

This LMAP-NQ piece (re-pinned and re-shaped by LMAP-ABY) ports the pure parts of Lair
`src/remote/phone-delegation.ts` at commit `dc75b4738` (read only, via `git show`). Pinned lines:
`DELEGATION_STEER_PAGE_CHARS` 54, `isHighSurrogate` / `isLowSurrogate` 56-57, `delegationSteerText` 64-76,
`delegationDirect` 105-114, `retryTails` 117, `delegationRetry` 125-146. No Lair text is stored here: `run.py` cuts
the six ranges by number, checks each one's sha256, and the Node judge runs that real TypeScript (types stripped) with
a fake host (`view`, `change`, `delegationIds`, `delegationOf`, `lost`, `waiting`) and compares every entry.

Host (not ported): `host.view` / `host.change`, `delegationOf` / `delegationChangeOf`, the `retryTails` promise chain,
`host.lost()` / `host.waiting()` error building, the string id compare behind the bool records, slicing the text by the
returned byte offsets, `delegationApplyPreview`, `delegationChange`, `delegationApproval` (pure forwarding).

## Types and entries

| Entry | Inputs and results |
| --- | --- |
| `page_bounds(text, offset_units: usize) -> Page` | `Page { start_byte, end_byte, start_units: usize, next_units: Option<usize> }`: `start_units` is the TS `offset`, `next_units` the TS `nextOffset` (`None` when the page reaches the end). One byte walk counts UTF-16 units (a 4-byte lead is 2 units, a continuation byte none). The page starts at the first code point that holds unit `offset` (an offset on the low unit of a pair pulls back to the pair) and ends before the first code point that reaches unit `start + 32768`. The host slices `text[start_byte..end_byte]`; no page text is built. |
| `direct_pick(matches: Vec<bool>) -> Option<usize>` | Index of the first record whose `direct.clientRequestId` equals the request id, `None` = lost. The host builds the bools (empty when the snapshot has no session or another session id). |
| `retry_pick(source: Source, list: Vec<Candidate>) -> Retry` | `Source { Missing, Pending, Ready }`, `Candidate { was_before, same_lineage }`, `Retry { Lost, Waiting, Created(index) }`. `Created` is the one record that is not in the `before` set and has the source lineage (proved: it is fresh and no other record is). Zero or two or more fresh records are `Lost`. |

The hand takes slices (`&[bool]`, `&[Candidate]`) where the bindings take `&Vec<_>`, and indexes `matches[i]` where
Pruv writes `vec_get::<bool>` (spelling only). `Source` is passed by value on both sides (LMAPPLAN176-G1).

## Known differences (KD)

- KD-1: a negative or fractional `offset` is mapped by the host (`offset_units: usize`); the judge uses non-negative integers, including offsets far past the end.
- KD-2: UTF-16 units are counted once from the UTF-8 bytes (LMAP-T `chunks` "Unit choice").
- KD-3: a text with a lone surrogate cannot be a `str` (LMAPKJ-C1); the judge asserts `isWellFormed()` for every fixture, so the unit arithmetic over an already split pair stays with the Node judge.

## Gaps cited

LMAPKJ-C1 (lone surrogates), LMAPJU-G1 (offsets, not a borrowed `str`), LMAPHA-G1 (no per-byte UTF-8 validity facts, so `offset == 0 ==> start_byte == 0` is not provable and is not in the contract), LMAPKF-C1 (every entry has an ensures a constant result cannot satisfy), LMAPPLAN176-G1 (enum by value).

## Results (2026-12-11, LMAP-ABY, main 9cd349c1)

Cases on the Mac and PC Linux: 1267 fixtures (the former 1246 with 200 random per group, seed 2026, plus 21 fixed
boundary cases), 0 unexplained differences for the hand Rust and the Pruv lane on rs/rust and rs/llvm. Structure
check: 0 differences over 4 fns and 4 types. Mutants: 15/15 killed on both backends (10 by verification, 5 by the
judge). With `--no-verify` the judge kills 14/15; `retry-found-first-only` (skip the missing-source return) cannot be
seen by a case because the host gives `same_lineage = false` to every record when the source is missing, so only the
verifier rejects it.

Perf smoke, PC Linux, load < 1, 11 rounds, main 9cd349c1 (ratio = Pruv / hand). Every cell: 0 allocations, 0 peak
heap bytes, max RSS equal to hand.

| Cell | rs/rust | rs/llvm | GAPS |
| --- | --- | --- | --- |
| `page_bounds` L (1 MiB astral text, offset in the middle) | 0.96x | 0.99x | |
| `page_bounds` M (40 KB, first page) | 1.00x | 1.004x | LMAPABY-P4 |
| `direct_pick` tiny | 0.88x | 1.14x | LMAPABY-P3 |
| `retry_pick` tiny | 2.12x | 1.76x | LMAPABY-P1, P2 |

Causes of the `retry_pick` cells: on rs/rust the `ref` local from `vec_get` is emitted as a copy of the record that is
then borrowed (editing that one generated line brings the cell to about 1.0x); on rs/llvm the record-Vec host view
calls a per-element function (GAPFIX27-R3).

## Run

`python3 run.py` reads Lair from `$LAIR_REPO` (default `~/Projects/lair`) at the pinned commit;
`--lair-copy <dir with src/remote/phone-delegation.ts>` reads a copy instead (on the PC:
`work/gapfix14c7/prep_lair_copy.py` writes one). `--only structure|cases|mutants|perf`, `--no-verify` (mutants built
without the verifier), `--perf --rounds 7`. The compiler is `$PRUVC_RS` or this repo's release `pruvc`. Pieces:
`hand/steertext.rs`, `root.pruv`, `pruv.json`, `harness.rs`, `judge.mjs`, `run.py`. Hand Rust walks bytes as `u8` with
`usize` positions and is never widened to `i64` (LMAPHE-S1).
