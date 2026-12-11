# LMAP-Z / LMAP-ADQ reply blocks

Port of Lair `src/logic/reply-blocks.ts` (whole file, 190 lines) at Lair commit **dc75b4738**.

Pieces: `visibleReply` (:79), `splitReply` (:167) with `delimiterOf` (:19), `isDelimiterPrefix` (:25), `scan` (:34),
`withoutPlanMarks` (:55), `visibleBlocks` (:83), `chipBlock` (:93), `reportBlock` (:124), `memoryBlock` (:148) and the
module consts `DELIMS`, `label`, `JUNK`, `DELIM_LINE`, `DELIM_PART`; the result type `AgentReport`. Fixed input (copied,
not pieces): `src/shared/reply-blocks.ts` `NEXT_DELIM` / `REPORT_DELIM` / `MEMORY_DELIM` / `REPORT_HEADINGS` (ko + en)
and `src/shared/common-memory.ts` `CANDIDATE_LINE` / `hasCandidatePrefix` (:75).

Files: `hand/replyblocks.rs` (hand Rust, written first), `root.pruv` (the Pruv port, same fns and types), `judge.mjs`
(Node output judge), `harness.rs` (cases + perf), `run.py` (driver), `pruv.json`.

## Run

```
python3 run.py [--only cases|mutants|perf] [--random N] [--seed N] [--rounds N] [--lair-copy DIR]
```

Without `--lair-copy`, the three source files are read with `git -C /Users/spica4345/Projects/lair show dc75b4738:<path>`.
On a lane without the Lair repo, pass a folder holding `src/logic/reply-blocks.ts`, `src/shared/reply-blocks.ts` and
`src/shared/common-memory.ts` at that commit. Work files go to `work/` (ignored). `run.py` checks every judged line by
line range and sha256. Node then runs `blocks.ts` (the TS as written) and `spec.ts` (the TS with the KD rules below,
each edit counted).

## Entries and shape (LMAP-ADQ)

| TS | entry (hand and Pruv, rs/rust and rs/llvm) |
|---|---|
| `visibleReply(text, streaming)` | `visible_reply(t, streaming: bool) -> String` |
| `splitReply(text)` | `split_reply(t) -> Split { body, suggestions, report: Option<AgentReport>, memory }` |

`AgentReport { verified, unverified, remaining }` holds three string lists. The five former entries and the flat
`out: [i64]` report packet are gone, so the host parses a reply once.

Inside, positions are `usize`, "not found" is `Option`, delimiters and report fields are enums (`Delim`, `Field`), and an
open fence is `Option<Fence>`. `run.py` compares fn names and type members of `root.pruv` with the hand file. Spots where
the two differ:

| spot | hand | Pruv | why |
|---|---|---|---|
| line list | `Vec<&str>` | `Vec<Span>` + `line_at(t, lines, k) -> ref str` | LMAPPLAN211-G1 (no `Vec<ref str>` parameter) |
| fence test | `open.is_some()` | `is_open(open)` | `is_some` is contract-only (LMAPAAS-L1) |
| `keep` list parameter | `&[usize]` | `Vec<usize>` | `[usize]` parameter is refused (parity row P3-1) |
| string building | `&mut String` / `&mut Vec<String>` | take and return (`append`, `push_item`) | a push takes the owned value |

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

## Results (LMAP-ADQ, 2026-12-11, PC Linux, main c668bfe8 + this change)

- Cases (`--only cases`): rs/rust and rs/llvm 14639 cases each (14067 generated + 572 fixed boundary texts), 0
  unexplained differences; 1530 KD cases judged by spec (S 458, D 345, V 727).
- Mutants (`--only mutants`): 22/22. 19 detected; 3 rejected by the verifier (`delim_3`, `plan_len`: ensures;
  `lead_2`: invariant). 0 survived.
- Structure: 70 fns and 9 types in hand; 0 differences in `root.pruv` apart from `line_at`, `is_open` and `Span`.
- Perf smoke, median of 9, ratio = Pruv / hand. Max RSS is equal in every cell. Gap rows LMAPADQ-P1..P8.

| cell | n | rs/rust time | rs/llvm time | allocs (Pruv = hand) | peak heap B (Pruv = hand) |
|---|---|---|---|---|---|
| split M | 2000 | 1.039 | 1.038 | 12526 | 2431 |
| stream M | 2000 | 1.044 | 1.075 | 132521 | 4519 |
| split L | 20000 | 1.039 | 1.050 | 123783 | 2562 |
| stream L | 20000 | 1.068 | 1.102 | 1330096 | 4678 |

`split` is one `split_reply` call per reply. Before the re-shape the host made two (body and report), so its absolute
split times and allocation counts are not like for like with these.
