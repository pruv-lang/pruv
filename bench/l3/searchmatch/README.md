# bench/l3/searchmatch — LMAP-X: search match (choseong, composing last syllable, path scores)

Lair source: `/Users/spica4345/Projects/lair` at commit **dc75b4738**, file `src/logic/search-match.ts` (read with
`git show dc75b4738:src/logic/search-match.ts`), lines 1-128 (the whole file). Hand Rust first
(`hand/searchmatch.rs`), then the Pruv port (`root.pruv`) with the same structure, both in Rust shape (LMAP-ADE).
Node runs the Lair text as the output judge only (`judge.mjs`; run.py asserts the judged range by number and sha256
and writes it to `work/lair/match.ts`).

## Pieces

| Lair (dc75b4738) | Ported | Backends |
|---|---|---|
| `CHOSEONG`, `JONGSEONG`, `COMPOUND` | local tables in `cho_index`, `jong_at`, `compound_row` / `compound_front` / `compound_back` (11 rows, LG-5 / LG-6 shape) | rs/rust + rs/llvm |
| `normalized` | `units(s, lower)`: UTF-16 units, ASCII `A-Z` lowered (KD-1, KD-2) | rs/rust + rs/llvm |
| `sameLast`, `same`, `charIndex`, `indexOfToken`, `tokenScore` | same fns, same loops (`same_last`, `same`, `char_index`, `index_of_token`, `token_score`) | rs/rust + rs/llvm |
| `searchTokens` | `pub fn search_tokens(query: str) -> Vec<String>` | rs/rust + rs/llvm |
| `matchScore` | `pub fn match_score(tokens: Vec<String>, text: str) -> Option<i64>` | rs/rust + rs/llvm |
| `pathMatchScore` | `pub fn path_match_score(tokens: Vec<String>, path: str) -> Option<f64>` (compared bit for bit) | rs/rust + rs/llvm |

**Unit (decided once):** scoring works on UTF-16 code units, the unit of `charCodeAt`, `indexOf` and `length` in the
TS. Text and each token become `[u16]` once per call (`units`, a `for u in s.encode_utf16()` loop); positions are
usize unit indices. A unit past the end (`charCodeAt` NaN) is `None` (`unit_at`), which no syllable's initial equals,
as NaN never does. The TS -1 results ("not found", "does not match") are `None`; the harness writes them back as -1.
`searchTokens` only splits on and lower-cases ASCII bytes, so it walks the UTF-8 bytes; the pieces are the same
strings. Hangul arithmetic is on non-negative values (`/ 588`, `/ 28`, `% 28`, the same as `Math.floor`).
`pathMatchScore` is f64 in the TS operation order (`(1000 - idx*2) - n*0.01 + bonus`, then `score - n*0.01`), so
results are bit-equal; the judge compares the 16 hex digits of the IEEE-754 bits.

## Structure (Lair → hand Rust → Pruv)

| Lair declaration | hand/searchmatch.rs and root.pruv | note |
|---|---|---|
| `CHOSEONG` | `cho_index(u16) -> Option<usize>` | run.py checks every table against the TS literals |
| `JONGSEONG` | `jong_at(usize) -> u16`, `jong_index(u16) -> Option<usize>` | |
| `COMPOUND` | `compound_row(u16) -> Option<usize>`, `compound_front`, `compound_back` | three parallel 11-row tables |
| `SYLLABLE_FIRST`, `SYLLABLE_LAST` | consts of the same names | u16 in the hand, i64 in root.pruv (Hangul arithmetic is i64 there) |
| `isSyllable` | `is_syllable(u16)` | |
| `choOf` | `cho_of(Option<u16>) -> Option<usize>` | `None` for a non-syllable and past the end |
| `jongOf` | `jong_of(u16) -> usize` | |
| `sameHead` | `same_head(u16, u16)` | |
| `sameLast` | `same_last(mine: u16, code: u16, next: Option<u16>)` | |
| `same` | `same(token, k: usize, code: u16, next: Option<u16>)` | |
| `plain` | `plain(token, k: usize)` | |
| (`charCodeAt` past the end) | `unit_at(text, at: usize) -> Option<u16>` | |
| `charIndex` | `char_index(..) -> Option<usize>` | |
| `indexOfToken` | `index_of_token(text, lo: usize, token) -> Option<usize>` | searches `text[lo..]` (the file name), offset from `lo`; the plain path compares a slice (`eq_range`) |
| `tokenScore` | `token_score(text, token) -> Option<i64>` | `Some` may be negative (see Intent) |
| `normalized` | `units`, and the lower-casing inside `search_tokens` | |
| `searchTokens` | `search_tokens`, `is_space(u8)` | |
| `matchScore` | `match_score` | |
| `pathMatchScore` | `path_match_score` | the file-name start is found by walking back from the end (`name`) |

`run.py` checks fns and types in file order and, per fn, the number of loops, reservations and pushes: structure
diff 0 (22 fns, no types). Language-forced spellings in root.pruv, same shape:

- a `[u16]` element reads as i64 (`u16(text[at])`) and `arr_push` takes i64;
- usize arguments to `subview` / `eq_range` are written `i64(a)` (LMAPAAG-G1);
- `search_tokens` has a proof-only local `first` (the token start, so the outer loop provably advances);
- `units` has the R-6q-6c stop (below), in both.

Two early exits in both ports, same results as the TS:

- `match_score` / `path_match_score`: a token with more units than the text is `None` up front. It misses both ways
  in the TS (no `indexOf` hit, and a scattered match needs one rising index per unit), and the check bounds the token
  by the text for the i64 sums: a contract cannot read a `Vec<String>` element's length (`type/foreign_owned_type`).
- `units` stops at `len(s)` units. A str never has more UTF-16 units than bytes, so this is never taken, but the
  verifier cannot count the pending low surrogate against the bytes (R-6q-6c), and the scores' bounds need
  `len(result) <= len(s)`.

Contracts that pin values: the table lookups (`Some` index below 19 / 28 / 11), indices in range for `jong_at` /
`compound_front` / `compound_back`, `is_syllable` exact, `cho_of` below 19, `jong_of` below 28 on a syllable,
`same_last` true ⇒ the text unit is a syllable, `unit_at` is `Some` exactly inside the text, `char_index`
(`from <= r < len`), `index_of_token` (a hit that fits: `lo + r + len(token) <= len(text)`), `token_score`
(−2^20 .. (2^20+1)·2^20), `units` (`len <= len(s)`), `is_space` exact (`\t\n\v\f\r `), `search_tokens`
(`len(result) <= len(query)`), `match_score` (no tokens ⇒ `Some(0)`, a `Some` is ≥ 0). Entry `requires`: up to 1000
tokens, text / path up to 2^20 bytes, query up to 2^30 bytes (i64 bounds; Lair search boxes and paths are far below).
Not written: per-token pins of `search_tokens` and of the `Vec<String>` parameters (LG-14 / `foreign_owned_type`).

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| no tokens ⇒ 0 (match and path) | intent | `Some(0)` / `Some(0.0)` |
| a token that misses ⇒ −1 for the whole query | intent | `None` |
| substring hit ⇒ `1000 - at`; else scattered `1 + streak` per unit | intent | same |
| a substring hit past unit 1000 scores negative, which `matchScore` then reads as a miss (−1) | accident | kept: `token_score` returns the negative `Some`, `match_score` keeps the `value < 0` test (pinned: `b`×1001 + `a`) |
| a choseong (`ㄱ`) matches any syllable with that initial | intent | same |
| last token syllable mid-composition: no final matches any final (`가` ~ `각`), compound front piece (`갑` ~ `값`), final moved on (`팿` ~ `패치`, `닭` ~ `달기`) | intent | same (`same_last`, every COMPOUND row pinned) |
| tokens are not lower-cased by `matchScore` (`A` vs `a` misses), the text is | intent (callers pass `searchTokens` output) | same |
| `pathMatchScore` prefers the file name (`+100` at its start), longer paths score less (`n * 0.01`) | intent | same, f64 |
| NFC only on non-ASCII text | intent | **KD-1**: NFC is a precondition (decomposed jamo stay as units) |
| `toLocaleLowerCase` (`İ` → `i̇`, `K` → `k`, `É` → `é`) | accident for these lookups | **KD-2**: ASCII `A-Z` only |
| `split(/\s+/)` with Unicode spaces (U+00A0, U+3000, U+FEFF, U+2028…) | accident | **KD-3**: ASCII `\t\n\v\f\r ` |

## Known differences (spec judge)

| id | case | TS | port |
|---|---|---|---|
| KD-1 | non-NFC text (decomposed Hangul, `e` + U+0301) | normalized to NFC first | taken as is (input must be NFC) |
| KD-2 | non-ASCII capitals | `toLocaleLowerCase` | unchanged |
| KD-3 | Unicode spaces in a query | split there | part of the token |

`judge.mjs` runs `match.ts` (the judged range) and `spec.ts`, the same text with three regex edits made by run.py on
the JS syntax (the NFC call removed, the locale lower-casing replaced by ASCII-only lower-casing, `\s` replaced by the
ASCII class), each with its asserted hit count; a case whose two columns differ is judged by spec and counted as KD.

## Gaps

- **L-LG13 / LG-27 lifted** (PLAN-203, PLAN-205 r1): all three entries build and run on rs/llvm; the ENTRIES cut and
  the wait code are gone.
- **f64:** `path_match_score -> Option<f64>` builds on both back ends. A bare `f64` result next to a `Vec<String>`
  param does not on rs/llvm (`codegen/unsupported_type`, LMAPBT-G1 family, PLAN-205 r2); the Rust shape does not
  need it. `f64(i)` casts and f64 `+ - *` in TS order give bit-equal results on all cases.
- **LG-19:** no NFC in the language; KD-1 is the port's precondition.
- **LG-5 / LG-6 shape:** the COMPOUND map is three parallel 11-row local tables (no const table of records / char map),
  checked against the TS literal by run.py.
- **KD-2:** no Unicode case mapping in the language.
- No per-element contracts on `Vec<String>` (`type/foreign_owned_type`, LG-14): token lengths are bounded by the text
  at runtime (early exit above).
- No `min` builtin (`type/unknown_fn`): written as a clamp, in both.

## Results

Compiler: local main 984c6bb9 + LMAP-ADE, `pruvc-rs/target/release/pruvc`.

- Cases (Mac and PC Linux, seed 1, 4000 random + boundaries + every COMPOUND row + 30 fixed): **4167 cases, 0
  unexplained differences** on rs/rust and rs/llvm (hand and Pruv). KD judged by spec: 278 (searchTokens 153,
  matchScore 49, pathMatchScore 76; the 4137 pre-fixed cases give 277, as before the re-pin).
- Tables: CHOSEONG 19, JONGSEONG 28, COMPOUND 11 rows equal the TS literals in root.pruv and hand.
- Structure: diff 0 (22 fns, 0 types).
- Mutants (rs/rust): **28/28 killed** — 7 rejected by the verifier, 21 detected by cases.
- Perf smoke (PC Linux, K=5 alternating processes x 9 rounds, time ratio Pruv / hand; "before" is the old i64 shape
  on the same runner; its rs/llvm `path` did not build):

| cell | rs/rust before | rs/rust | rs/llvm before | rs/llvm | allocs (hand) |
|---|---|---|---|---|---|
| match n=2000 | 1.002 | 1.026 | 0.786 | 0.876 | 5338 |
| match n=20000 | 1.006 | 1.005 | 0.787 | 0.873 | 53573 |
| path n=2000 | 1.026 | 1.037 | did not build | 0.951 | 5338 |
| path n=20000 | 1.029 | 1.042 | did not build | 0.930 | 53573 |
| tokens n=2000 | 0.990 | 0.952 | 1.046 | 1.046 | 21150 |
| tokens n=20000 | 0.980 | 0.979 | 1.041 | 1.060 | 211381 |

Memory: peak heap equal and max RSS 1.000x on every rs/rust cell and on rs/llvm `tokens`. On rs/llvm `match` / `path`
the counting allocator sees 0 Pruv allocations (the LLVM objects' `[u16]` buffers do not go through Rust's global
allocator), so only max RSS compares there: 1.000x. Cells over 1.0x: GAPS LMAPADE-P1..P6.

## How to run

```
python3 bench/l3/searchmatch/run.py                     # tables, structure, cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/searchmatch/run.py --only cases        # or mutants / perf; --seed, --random, --rounds, --k, --sizes
python3 bench/l3/searchmatch/run.py --lair-copy DIR     # DIR holds src/logic/search-match.ts at the commit above
```

Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to
`bench/l3/searchmatch/work/`. Perf on a PC Linux lane:
`bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/searchmatch/run.py --only perf --lair-copy DIR'`.
