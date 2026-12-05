# LMAP-BG: Lair rules file edit text

Port of the pure text helpers of Lair `src/backend/migrate/work-rules.ts` (lines 80-146) at commit `7afd7290`.
`createWorkRules` (223 on) and everything inside it, `sha16` / `slash` and `readProblemCode` are not ported.

`normalizeBody`, `findBlock` and `RULES_END` come from `src/backend/common-rules.ts`. Its body is the same at
`657ef63e` and `7afd7290`. They are copied unchanged, as callees, from bench/l3/rulesblock (LMAP-AB). This includes the
Pruv fns in `root.pruv` and the hand Rust in `hand/ruleedit.rs`, each in its section "copied from rulesblock". The
copied `find_block` path does not reach `blockHash` / `hash12`, so the trusted extern (LMAPAB-G1) is not needed here.

## Pieces

| TS | hand Rust (`hand/ruleedit.rs`) | Pruv (`root.pruv`) |
|---|---|---|
| `newlineOf` (83) | `newline_of` / entry `newline_crlf` | the same. It counts `/\r\n/g` against `/(^\|[^\r])\n/g` (non-overlapping, so `\n\n\n` counts 2). |
| `lineCount` (89) | `line_count` | `line_count` |
| `flat` (94) | `flat` | `flat` |
| `contains` (95) | `contains` (`includes`, `is_blank`) | the same |
| `commentOf` (98) | `comment_of -> Option<String>` (`comment_ok`, `push_comment`) | the same |
| `bodyOf` (101) | `body_of` (`lead_blank`) | the same |
| `appendPiece` (107) | `append_piece(before, has_from, from, piece)` (`trailing_breaks`, `push_split`) | the same. `from: string \| undefined` is a `(has_from, from)` pair because `undefined` (no comment) and `''` (`<!-- from  -->`) differ (LMAPAS-G1). |
| `blockLinesOf` (117) | `block_lines_of -> Vec<String>` | the same (a bare `Vec<String>` result) |
| `replaceWithLink` (123) | `replace_with_link` (`push_block`) | the same |
| `keepBlockOnly` (130) | `keep_block_only` | the same |
| `hasMarker` (135) | `has_marker` (`has_start`, memchr on `<`) | the same (`find_byte`) |
| `HIDDEN` (140), its one use (320) | `hidden_count -> i64` | the same |
| `excerptOf` (146) | `excerpt_of` | the same |

No entry takes a `Vec<String>` param, so every cell runs on both back ends.

Structure diff vs hand = 0, with two exceptions:
- Hand has `find_byte`, a `memchr` wrapper. Pruv uses its builtin `find_byte` (R-6g5-3a).
- Neither side calls the copied `find_block`: the callers here keep the line bounds and call `split_lines` + `find_in` themselves. It is kept on both sides because it is copied unchanged.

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
python3 bench/l3/ruleedit/run.py --only perf       # M 8 KB / L 2 MB rule files, rounds 501,21
```

The judge (`judge.mjs`) runs the TS itself:
- work-rules.ts lines 28, 78 and 83-146, checked line by line;
- common-rules.ts lines 6-108 with the i18n import stubbed (as LMAP-AB).

So `node:crypto`, `fs` and `path` are never loaded. `run.py` reads the TS from `~/Projects/lair` at `7afd7290`, or
from the folder given in `--lair-copy`, and checks both files' SHA-256.

## Results (2026-12-04)

- **Cases:** 56683 generated cases (seed 1, `--random 3000`).
  - rs/rust and rs/llvm each have 0 unexplained differences.
  - 3896 cases are KD-1. On those, hand and Pruv both match the spec judge.
  - Run on the PC Linux lane.
- **Mutants:** 13 of 13 killed.
  - The verifier rejects 2: `crlf_tie` and `blank_skip`.
  - The cases detect 11: `lf_every`, `count_cut1`, `flat_cr`, `comment_arrow`, `lead_tab`, `pad_two`, `block_bom`, `start_ws`, `hidden_feff`, `hidden_tag` and `excerpt_cut`.
- **Perf:** run on the PC Linux lane (loadavg 1.5-3.0). Two runs: rounds 501,21 and 501,61. Ratio = Pruv / hand, allocations equal in every cell.

| cell | rs/rust M / L | rs/llvm M / L |
|---|---|---|
| append | 0.59-0.96 / 0.93-0.99 | 1.65-1.66 / 1.26-1.52 |
| contains | 0.99 / 0.98-1.01 | 1.11-1.14 / 1.04 |
| hidden | 1.00 / 1.00 | 2.60-2.66 / 2.50-2.58 |
| keep | 0.98-1.12 / 1.11-1.20 | 0.77-0.78 / 0.68-0.69 |
| link | 0.78-0.92 / 0.97-0.98 | 1.22-1.23 / 1.18-1.27 |

Two cells are above 1.05:
- **rs/llvm byte-scan loops** (`hidden`, `append`, `link`, `contains`) are the LMAPAN-P2 family.
  - `hidden_count` has no pushes, so the cost is the byte loop itself.
  - Kept off the perf gate until that row closes.
- **rs/rust keep L (1.11-1.20)** is new row LMAPBG-P1, cause not split.
  - Same structure and allocations as hand.
  - `link` uses the same `find_in` and `push_block` and is at 0.97-0.98.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with the harness's fixed rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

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
