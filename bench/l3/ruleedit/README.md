# LMAP-BG: Lair rules file edit text

Port of the pure text helpers of Lair `src/backend/migrate/work-rules.ts` (lines 78 and 83-146) at commit
`dc75b4738`. `createWorkRules` and everything inside it, `sha16` / `slash` and `readProblemCode` are not ported.
Re-pinned and re-ported in Rust shape (LMAP-ADK, 2026-12-11); no output change.

`normalizeBody`, `findBlock` and `RULES_END` come from `src/backend/common-rules.ts`. Their port started as a copy of
bench/l3/rulesblock (LMAP-AB) and now has this folder's own shape (section "common-rules.ts" in both sources).
`findBlock` does not reach `blockHash` / `hash12`, so the trusted extern (LMAPAB-G1) is not needed here.

## Pieces

| TS | hand Rust (`hand/ruleedit.rs`) | Pruv (`root.pruv`) |
|---|---|---|
| `newlineOf` (83) | `newline_of` / entry `newline_crlf` | the same. It counts `/\r\n/g` against `/(^\|[^\r])\n/g` (non-overlapping, so `\n\n\n` counts 2). |
| `lineCount` (89) | `line_count -> usize` | `line_count` |
| `flat` (94) | `flat` | `flat` |
| `contains` (95) | `contains` (`includes`, `is_blank`) | the same |
| `commentOf` (98) | `comment_of -> Option<String>` (`comment_ok`, `push_comment`) | the same |
| `bodyOf` (101) | `body_of` (`lead_blank`) | the same |
| `appendPiece` (107) | `append_piece(before, from: &Option<String>, piece)` (`trailing_breaks`, `push_split`) | `from: Option<String>`. `None` (no comment) and `Some("")` (`<!-- from  -->`) differ. |
| `blockLinesOf` (117) | `block_lines_of -> Vec<String>` | the same (a bare `Vec<String>` result) |
| `replaceWithLink` (123) | `replace_with_link` (`push_block`) | the same |
| `keepBlockOnly` (130) | `keep_block_only` | the same |
| `hasMarker` (135) | `has_marker` (`has_start`, memchr on `<`) | the same (`find_byte`) |
| `HIDDEN` (140), its one use | `hidden_count -> usize` | the same |
| `excerptOf` (146) | `excerpt_of` | the same |

No entry takes a `Vec<String>` param, so every cell runs on both back ends.

## Shape

Types on both sides: `Line { start, end: usize }` (`Vec<Line>` from `split_lines`), `RulesBlock`, and the payload enum
`BlockFind { Absent, Found(RulesBlock), Multiple, Nested, NoEnd }`. Bytes are `u8`, positions and counts `usize`,
`match_start -> Option<usize>`, the builders take `inout String` where hand takes `&mut String`.

`run.py --only structure` compares types (member names), fn order and per-fn loop / reservation / push counts: 0
differences over 36 fns and 3 types. Spellings that differ:

- Hand has `find_byte`, a `memchr` wrapper. Pruv uses its builtin `find_byte` (R-6g5-3a, `i64` arguments, so call sites cast).
- `subview` cannot be bound to a local, so Pruv repeats `subview(breaks, cut, 2)` where hand binds `nl` (LMAPADK-S1).
- `is_some` is contract-only, so `find_in` uses a two-arm `match` (LMAPAAS-L1).
- Slice equality (`&b[a..z] == p`) is `eq_range` plus a length test.
- `append_piece` keeps `t0` (the first pad count) as its own local for the loop invariant.
- Neither side calls `find_block` outside itself: the callers keep the line bounds and call `split_lines` + `find_in`.

## Known differences

- **KD-1:** JS `trim()` and `\s` read Unicode spaces (U+00A0, U+FEFF, U+2028, …). The port reads ASCII whitespace.
  - Where TS and the spec judge (the TS with ASCII trim and `\s`) differ, hand and Pruv both match the spec answer.
- **`excerptOf` cut:** the 2N UTF-16 unit cut never binds, so there is no lone-surrogate row.
  - 2N units always hold at least N code points.
  - So a surrogate pair split at unit 2N is code point N+1 or later, and the N code point slice drops it.

## How to run

```
export PATH=$HOME/.cargo/bin:$PATH
python3 bench/l3/ruleedit/run.py --only cases      # judge: TS vs spec vs hand vs Pruv, rs/rust + rs/llvm
python3 bench/l3/ruleedit/run.py --only mutants
python3 bench/l3/ruleedit/run.py --only structure
python3 bench/l3/ruleedit/run.py --only perf       # M 8 KB / L 2 MB rule files, rounds 501,21
```

The judge (`judge.mjs`) runs the TS itself:
- work-rules.ts lines 16, 28, 78 and 83-146, each range checked by SHA-256;
- common-rules.ts lines 3-4 and 6-108 with the i18n import stubbed (as LMAP-AB).

So `node:crypto`, `fs` and `path` are never loaded. `run.py` reads the TS from `~/Projects/lair` at `dc75b4738`, or
from the folder given in `--lair-copy`, and checks both files' SHA-256. The spec judge is made by regex edits on the
loaded text, with asserted counts; no Lair source text is committed here.

## Results (2026-12-11, LMAP-ADK)

- **Cases:** 56683 generated (seed 1, `--random 3000`) + 129 fixed (Mac).
  - rs/rust and rs/llvm each have 0 unexplained differences.
  - 3898 cases are KD-1 (3896 generated, 2 fixed). On those, hand and Pruv both match the spec judge.
- **Mutants:** 15 of 15 killed.
  - The verifier rejects 2: `crlf_tie` and `blank_skip`. The cases detect the other 13, including `nested_ignored` and
    `from_empty_none`.
  - `Nested` returned as `Multiple` is an equivalent mutant (no export tells the non-`Found` variants apart), so
    `nested_ignored` stands in for it.

## Perf (smoke, PC Linux, 706c8604 + LMAP-ADK, 2026-12-11)

Ratio = Pruv / hand time, rounds 501 (M, 8 KB) / 21 (L, 2 MB). "old" is the i64 shape on the same tree and machine;
"new" is three runs of the re-port (the first before three `if`-expression edits). Allocations, peak heap and max RSS
are equal to hand in every cell, old and new. Rows LMAPADK-P1..P14.

| cell | rs/rust M old / new | rs/rust L old / new | rs/llvm M old / new | rs/llvm L old / new |
|---|---|---|---|---|
| append | 1.73 / 1.01-1.65 | 1.62 / 1.37-1.44 | 1.65 / 0.57-1.01 | 1.49 / 0.59-0.99 |
| contains | 0.98 / 0.98-0.99 | 0.98 / 0.79-0.97 | 1.09 / 1.08-1.09 | 1.05 / 1.04-1.10 |
| hidden | 1.00 / 1.00 | 1.00 / 0.97-1.01 | 2.58 / 2.59-2.62 | 2.67 / 2.57-2.67 |
| keep | 0.96 / 1.00-1.18 | 0.92 / 1.12-1.15 | 0.95 / 0.79-0.95 | 0.82 / 0.92-1.02 |
| link | 0.96 / 1.00-1.18 | 0.97 / 1.05-1.16 | 0.94 / 0.94-0.96 | 0.97 / 0.94-1.11 |

- **rs/llvm `hidden` (2.6x, unchanged by the re-port):** clang turns each `c == X && i + 2 < len` into a `select` and
  forms no `switch`, so a plain byte pays three tests; rustc dispatches hand's chain with one `switch` (LMAPADK-P10).
- **rs/rust `append` M:** the same function takes about 2.6 us or 4.4 us on either side from run to run, so the ratio
  follows that; cause not confirmed (LMAPADK-P1).

## Earlier perf (PC Linux, REMEAS-2, K=5, i64 shape)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with the harness's fixed rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. They were taken at the old pin and shape.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | append bytes=8339 | 0.843 (0.734-0.914) | at or under hand |
| rs/rust | contains bytes=8339 | 1.025 (0.901-1.527) | noise band (over median) |
| rs/rust | hidden bytes=8339 | 0.992 (0.807-1.464) | noise band (under median) |
| rs/rust | keep bytes=8339 | 0.992 (0.912-1.122) | noise band (under median) |
| rs/rust | link bytes=8339 | 1.025 (0.879-1.192) | noise band (over median) |
| rs/rust | append bytes=2097299 | 0.948 (0.705-1.498) | noise band (under median) |
| rs/rust | contains bytes=2097299 | 1.024 (0.955-1.044) | noise band (over median) |
| rs/rust | hidden bytes=2097299 | 1.022 (0.503-1.143) | noise band (over median) |
| rs/rust | keep bytes=2097299 | 0.862 (0.517-1.117) | noise band (under median) |
| rs/rust | link bytes=2097299 | 0.930 (0.674-1.155) | noise band (under median) |
| rs/llvm | append bytes=8339 | 1.148 (0.605-1.231) | noise band (over median) |
| rs/llvm | contains bytes=8339 | 1.095 (1.006-1.276) | over hand in every run |
| rs/llvm | hidden bytes=8339 | 2.589 (2.039-3.262) | over hand in every run |
| rs/llvm | keep bytes=8339 | 0.866 (0.642-0.931) | at or under hand |
| rs/llvm | link bytes=8339 | 1.014 (0.656-1.302) | noise band (over median) |
| rs/llvm | append bytes=2097299 | 0.969 (0.893-1.099) | noise band (under median) |
| rs/llvm | contains bytes=2097299 | 1.017 (0.836-1.048) | noise band (over median) |
| rs/llvm | hidden bytes=2097299 | 2.553 (2.279-2.691) | over hand in every run |
| rs/llvm | keep bytes=2097299 | 0.872 (0.675-1.077) | noise band (under median) |
| rs/llvm | link bytes=2097299 | 1.065 (0.953-1.307) | noise band (over median) |
