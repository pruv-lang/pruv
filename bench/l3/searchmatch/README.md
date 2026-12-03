# bench/l3/searchmatch — LMAP-X: search match (choseong, composing last syllable, path scores)

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e** (657ef63e1320da98ee1498670afb17dae220bfff), file
`src/logic/search-match.ts` (read with `git show 657ef63e:src/logic/search-match.ts`). Hand Rust first
(`hand/searchmatch.rs`), then the Pruv port (`root.pruv`) with the same structure. Node runs the exact Lair lines as
the output judge only (`judge.mjs`; run.py asserts every judged block of the file once, line by line, and writes them
to `work/lair/match.ts`).

## Pieces

| Lair (657ef63e) | Ported | Backends |
|---|---|---|
| `CHOSEONG`, `JONGSEONG`, `COMPOUND` | local tables in `cho_index`, `jong_at`, `compound_row` / `compound_front` / `compound_back` (11 rows, LG-5 / LG-6 shape) | rs/rust + rs/llvm |
| `normalized` | `units(s, lower)`: UTF-16 units, ASCII `A-Z` lowered (KD-1, KD-2) | rs/rust + rs/llvm |
| `sameLast`, `same`, `charIndex`, `indexOfToken`, `tokenScore` | same fns, same loops (`same_last`, `same`, `char_index`, `index_of_token`, `token_score`) | rs/rust + rs/llvm |
| `searchTokens` | `pub fn search_tokens(query: str) -> Vec<String>` (LG-27 result) | rs/rust; rs/llvm waits |
| `matchScore` | `pub fn match_score(tokens: Vec<String>, text: str) -> i64` (R-6f-9 entry) | rs/rust; rs/llvm waits |
| `pathMatchScore` | `pub fn path_match_score(tokens: Vec<String>, path: str) -> f64` (f64 result, compared exactly) | rs/rust; rs/llvm waits |

**Unit (decided once):** scoring works on UTF-16 code units, the unit of `charCodeAt`, `indexOf` and `length` in the
TS. Text and each token become `[u16]` once per call (`units`, a `for u in s.encode_utf16()` loop); positions are i64
unit indices, so `1000 - at`, `idx * 2` and `n * 0.01` are the TS numbers. A unit past the end (`charCodeAt` NaN) is
`-1` (`unit_at`), which no syllable's initial equals, as NaN never does. `searchTokens` only splits on and lower-cases
ASCII bytes, so it walks the UTF-8 bytes; the pieces are the same strings. Hangul arithmetic is i64 (`/ 588`, `/ 28`,
`% 28` on non-negative values, the same as `Math.floor`). `pathMatchScore` is f64 in the TS operation order
(`(1000 - idx*2) - n*0.01 + bonus`, then `score - n*0.01`), so results are bit-equal; the judge compares the 16 hex
digits of the IEEE-754 bits.

## Structure (hand Rust → Pruv)

| hand/searchmatch.rs | root.pruv | note |
|---|---|---|
| `cho_index`, `jong_at`, `jong_index`, `compound_row`, `compound_front`, `compound_back` | same, same local `[i64; N]` tables | run.py checks every table against the TS literals |
| `is_syllable`, `cho_of`, `jong_of`, `same_head` | same | `cho_index`, `is_syllable`, `cho_of` are `pub` (pub contracts call them) |
| `same_last`, `same`, `plain`, `unit_at`, `char_index`, `index_of_token`, `token_score` | same fns, same loops | `index_of_token(text, lo, token)` searches `text[lo..]` (the file name) and returns the offset from `lo`; the plain path is `eq_range` |
| `units`, `is_space` | same | |
| `search_tokens`, `match_score`, `path_match_score` | same, after the ENTRIES line | run.py cuts the file at that line for rs/llvm |

`run.py` prints the fn lists: 22 fns each, same names in the same order (structure diff 0). Differences inside fns:
`search_tokens` has a proof-only local `first` (the token start, so the outer loop provably advances);
`same_last` writes the two `if split >= 0` expressions of the hand as `let mut` + `if`; the scattered gap
`min(found - at, 10)` is `let mut gap` + `if gap > 10` in both (Pruv has no `min`).

Two early exits in both ports, same results as the TS:

- `match_score` / `path_match_score`: a token with more units than the text is `-1` up front. It misses both ways in
  the TS (no `indexOf` hit, and a scattered match needs one rising index per unit), and the check bounds the token by
  the text for the i64 sums: a contract cannot read a `Vec<String>` element's length (`type/foreign_owned_type`).
- `units` stops at `len(s)` units. A str never has more UTF-16 units than bytes, so this is never taken, but the
  verifier cannot count the pending low surrogate against the bytes (R-6q-6c), and the scores' bounds need
  `len(result) <= len(s)`.

Contracts that pin values: the tables (`cho_index` in −1..19, `jong_index` −1..28, `compound_row` −1..11, indices in
range for `jong_at` / `compound_front` / `compound_back`), `is_syllable` exact, `cho_of` −1..19, `jong_of` 0..28 on a
syllable, `same_last` true ⇒ the text unit is a syllable, `unit_at` −1..65535, `char_index` (−1 or `from <= r < len`),
`index_of_token` (−1 or a hit that fits: `lo + r + len(token) <= len(text)`), `token_score` (−2^20 ..
(2^20+1)·2^20), `units` (`len <= len(s)`), `is_space` exact (`\t\n\v\f\r `), `search_tokens` (`len(result) <=
len(query)`), `match_score` (no tokens ⇒ 0, result ≥ −1). Entry `requires`: up to 1000 tokens, text / path up to 2^20
bytes, query up to 2^30 bytes (i64 bounds; Lair search boxes and paths are far below).
Not written: per-token pins of `search_tokens` and of the `Vec<String>` parameters (LG-14 / `foreign_owned_type`).

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| no tokens ⇒ 0 (match and path) | intent | same |
| a token that misses ⇒ −1 for the whole query | intent | same |
| substring hit ⇒ `1000 - at`; else scattered `1 + streak` per unit | intent | same |
| a substring hit past unit 1000 scores negative, which `matchScore` then reads as a miss (−1) | accident | kept (pinned: `b`×1001 + `a`) |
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

`judge.mjs` runs `match.ts` (the Lair lines) and `spec.ts` (the same lines with
`return text.replace(/[A-Z]+/g, u => u.toLowerCase());` for `normalized` and `split(/[\t\n\v\f\r ]+/)`, each edit
asserted once); a case whose two columns differ is judged by spec and counted as KD.

## Gaps

- **LG-27 / R-6f-9 have no LLVM half:** on rs/llvm the full file stops at `codegen/unsupported_type` "host entry
  crate::search_tokens has owned collections in its signature, which have no C ABI". run.py asserts that exact error,
  cuts `root.pruv` at the ENTRIES line and builds the core (tables, `same_last` … `token_score`, `units`); the three
  entries' cells are reported as waiting (L-LG13).
- **LG-19:** no NFC in the language; KD-1 is the port's precondition.
- **LG-5 / LG-6 shape:** the COMPOUND map is three parallel 11-row local tables (no const table of records / char map),
  checked against the TS literal by run.py.
- **f64:** no LG-20 row needed: `f64(i)` casts and f64 `+ - *` in TS order give bit-equal results on all cases.
- **KD-2:** no Unicode case mapping in the language.
- No per-element contracts on `Vec<String>` (`type/foreign_owned_type`, LG-14): token lengths are bounded by the text
  at runtime (early exit above).
- No `min` builtin (`type/unknown_fn`): written as a clamp.

## Results

Compiler: this branch (`lair/task-d199` head e4b96267: 4077, c383, e498 and 3d48 @ 14697eaa merged),
`pruvc-rs/target/release/pruvc`.

- Cases (Mac, seed 1, 4000 random + boundaries + every COMPOUND row): **4137 cases, 0 unexplained differences** on
  rs/rust and rs/llvm (hand and Pruv). KD judged by spec: 277 (searchTokens 152, matchScore 49, pathMatchScore 76).
  rs/llvm: all 4137 Pruv cells wait (entries; the core compiles and links there).
- Tables: CHOSEONG 19, JONGSEONG 28, COMPOUND 11 rows equal the TS literals in root.pruv and hand.
- Mutants (rs/rust): **26/26 killed** — 5 rejected by the verifier (3 `ensures`, 1 `overflow`, 1
  `invariant_preserved`), 21 detected by cases (1–713 cases each).
- Perf (PC Linux lane, median of 9, ratio Pruv / hand, allocations per round equal on every cell):

| cell | rs/rust | rs/llvm | allocs |
|---|---|---|---|
| match M (2000 long paths, 1..12 tokens) | 1.023 | wait | 5338 |
| match L (20000) | 0.930 | wait | 53573 |
| path M | 1.055 | wait | 5338 |
| path L | 0.991 | wait | 53573 |
| tokens M (searchTokens of 2000 queries) | 1.048 | wait | 21150 |
| tokens L | 0.939 | wait | 211381 |

## How to run

```
python3 bench/l3/searchmatch/run.py                     # tables, structure, cases on rs/rust + rs/llvm, mutants, perf
python3 bench/l3/searchmatch/run.py --only cases        # or mutants / perf; --seed, --random, --rounds, --sizes
python3 bench/l3/searchmatch/run.py --lair-copy DIR     # DIR/src/logic/search-match.ts at 657ef63e
```

Needs `pruvc-rs/target/release/pruvc`, rustc, Node 22.13+ (type stripping). Output goes to
`bench/l3/searchmatch/work/`. Perf on a PC Linux lane:
`bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/searchmatch/run.py --only perf --rounds 9 --sizes 2000,20000'`.
