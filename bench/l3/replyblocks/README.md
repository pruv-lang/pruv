# LMAP-Z reply blocks

Port of Lair `src/logic/reply-blocks.ts` (whole file, 183 lines) at Lair commit **dc75b4738**.

Pieces: `visibleReply` (79), `splitReply` (160) with `delimiterOf` (19), `isDelimiterPrefix` (25), `scan` (34),
`withoutPlanMarks` (55), `visibleBlocks` (83), `chipBlock` (93), `reportBlock` (117), `memoryBlock` (141) and the module
consts `DELIM_LINE`, `DELIM_PART`, `JUNK`, `label`. Fixed input (copied, not pieces): `shared/reply-blocks.ts`
`NEXT_DELIM` / `REPORT_DELIM` / `MEMORY_DELIM` / `REPORT_HEADINGS` (ko + en) and `shared/common-memory.ts`
`CANDIDATE_LINE` / `hasCandidatePrefix` (75).

Files: `hand/replyblocks.rs` (hand Rust, written first), `root.pruv` (the Pruv port, same 65 fns in the same order),
`judge.mjs` (Node output judge), `harness.rs` (cases + perf), `run.py` (driver), `pruv.json`.

## Run

```
python3 run.py [--only cases|mutants|perf] [--random N] [--seed N] [--rounds N] [--lair-copy DIR]
```

Without `--lair-copy`, the three source files are read with `git -C /Users/spica4345/Projects/lair show dc75b4738:<path>`.
On a lane without the Lair repo, pass a folder holding `src/logic/reply-blocks.ts`, `src/shared/reply-blocks.ts` and
`src/shared/common-memory.ts` at that commit. Work files go to `work/` (ignored). `run.py` asserts the three import
lines and each copied source line (LMAP-O form). Node then runs `blocks.ts` (the TS as written) and `spec.ts` (the TS
with the KD rules below, each edit counted).

## Entries

| TS | Pruv entry | rs/rust | rs/llvm |
|---|---|---|---|
| `visibleReply(t, streaming)` | `visible_reply(t: str, streaming: bool) -> String` | runs | runs |
| `visibleReply(t)` | driver `visible_reply_default(t)` = `visible_reply(t, false)` | runs | runs |
| `splitReply(t).body` | `split_reply_body(t) -> String` | runs | runs |
| `splitReply(t).suggestions` | `split_reply_suggestions(t) -> Vec<String>` (bare, LG-27) | runs | runs |
| `splitReply(t).memory` | `split_reply_memory(t) -> Vec<String>` (bare, LG-27) | runs | runs |
| `splitReply(t).report` | driver `split_reply_report(t, inout out: [i64]) -> String` | runs | runs |

Report driver (LMAP-E pattern; no optional owned record, LMAPK-N1): the result is the joined item text of all three
fields. `out` needs 22 slots: `out[0]` = 1 present / 0 absent (-1 if `len(out) < 22`, nothing else written),
`out[1..4]` = item counts of verified / unverified / remaining (each <= 6), `out[4..]` = the end offset of each item in
the joined text, in field order. The harness checks the flag, the counts and that the last end is the joined length.

rs/llvm (2026-12-04, LG-LLVM-3): the whole module runs. The two `Vec<String>` entries lower since LG-LLVM-2, and the
`Vec<i64>` locals passed to read-only `[i64]` params (`lines`, `marks`, `keep`, `lead`: gap LMAPZ-G2, R-6e-17) lower
since LG-28: the call lends the vector header's data pointer and length. 12915 cases, 0 unexplained differences.
On rs/llvm a String result is `PruvOwned<u8>`; the harness reads it through `Out::text` (`into_string`, no copy).

## Known differences (spec judge)

| row | TS | port | why |
|---|---|---|---|
| KD-1 | `\s`, `trim()`, `trimEnd()` are Unicode white space (NBSP, U+3000, U+2028/9, BOM, ...), including the `\s*` / `\s+` of the bullet test `chipBlock` runs between chips | ASCII `[\t\n\v\f\r ]` | accident; port rule (byte loops, no Unicode tables) |
| KD-2 | a 200-unit report item cut keeps a lone high surrogate when unit 199 is the first half of a pair | cuts before the pair (199 units) + `…` | bug: the TS makes a broken string |

`spec.ts` applies exactly these edits. Each case is judged against `ts` and, if they differ, against `spec`. A case that
matches neither is an unexplained difference.

## TS behaviour split

- Intent (ported as is): the delimiter line forms (3+ `<`, spaces, any count of `>`, up to 4 junk symbols before, B-878 /
  B-953). Quoted delimiters inside ``` / ~~~ fences are body; a fence closes only on a bare fence line of the same char
  and at least the same length. The last block of each kind wins, and every block line is dropped (B-878). Up to two short
  (<= 120 units) lead lines before the first heading stay in the body (B-39). Chips: `<br>` forms to space, bullet /
  number / quote strip, max 60 units, no backtick, no `#` heading, dedupe, first 3. Report: headings ko + en, case and
  space free, bullets continue the field, `**` / backtick strip, 6 items, 200-unit cut. Memory: lines with a candidate
  prefix, `LAIR_MEMORY` repeats. Streaming: hide a tail line that is becoming a delimiter or a plan mark.
- Accidents (reproduced): the `\r?\n` split keeps a lone `\r`, and the rejoin drops `\r` before `\n`. Dedupe runs before the
  3-chip cut. A lone `<` tail line is hidden while streaming (any delimiter prefix). Inside `**…**` the `.` does not
  cross U+2028 / U+2029 / `\n` / `\r`. Line lengths are UTF-16 units. The report lead counts raw length before the bullet strip.
- Accident chosen as a KD: KD-1. Bug: KD-2.

## Results (2026-12-04, Mac; PC lane was busy at 91% CPU, rc 91)

- Cases (`--only cases`, default random 3000 + boundaries + pinned): rs/rust 12915 cases, 0 unexplained differences,
  KD judged by spec 1637 (S 494, V 771, D 372); short-out refusal (len 1, 21) checked. rs/llvm (2026-12-04): the same 12915 cases, 0 unexplained differences.
- Mutants (`--only mutants --random 300`, rs/rust): 15 detected (cr_strip, fence_len, plan_fence, stream_last,
  stream_fenced, chip_60, chip_tick, chips_3, heading_6, lead_120, cut_200, items_6, u2029, cand_rules,
  fullwidth_colon). 3 rejected by the verifier (delim_3, plan_len: ensures; lead_2: invariant). 0 survived.
- Structure: 65 fns in root.pruv and hand, same names in the same order.
- Perf (rs/rust, median ns over 9 rounds, ratio = Pruv / hand; allocations equal in every cell):

| cell | n | pruv | hand | ratio |
|---|---|---|---|---|
| split (body + report driver) M | 2000 | 3218292 | 3401167 | 0.946 |
| stream (`visible_reply(cut, true)` x 8 cuts) M | 2000 | 15802708 | 15168708 | 1.042 |
| split L | 20000 | 30592167 | 30838333 | 0.992 |
| stream L | 20000 | 139294208 | 137656208 | 1.012 |

rs/llvm perf (LG-LLVM-3 run, 2026-12-04, PC Linux lane, median of 9; allocations equal to hand in every cell):

| cell | n | pruv | hand | ratio | allocs |
|---|---|---|---|---|---|
| split M | 2000 | 3116998 | 3242770 | 0.961 | 29298/29298 |
| stream M | 2000 | 13048580 | 12787358 | 1.020 | 161825/161825 |
| split L | 20000 | 31425612 | 33046800 | 0.951 | 289795/289795 |
| stream L | 20000 | 130998587 | 124170866 | 1.055 | 1624613/1624613 |

## Re-pin to Lair dc75b4738 (LMAP-XJ, 2026-12-10, PC Linux)

`chipBlock` now skips blank lines between bulleted chips (up to 3 chip lines). 261 fixed texts added, plus random
gapped chip lists. 14067 cases, 0 unexplained differences on rs/rust and rs/llvm; 1529 KD cases judged by spec
(S 457, V 727, D 345). Mutants 20/20 (17 detected, 3 rejected by the verifier), including `chip_gap_count` and
`chip_gap_bullet`. Perf smoke, median of 9, Pruv / hand (allocations equal in every cell):

| cell | rs/rust | rs/llvm |
|---|---|---|
| split M | 0.984 | 1.029 |
| stream M | 0.963 | 1.143 |
| split L | 0.991 | 1.050 |
| stream L | 1.010 | 1.153 |
