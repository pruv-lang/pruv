# LMAP-AE: citations (Lair `src/shared/evidence.ts` at 657ef63e)

Pieces ported: `parseCiteKey`, `citeKey`, `excludedRanges`, `findCitations`, `uniqueCitations`, with the
helpers `findClose` and the `GROUP` / `ONE` regexes (as loops). `CITE_PATTERN_SOURCE` is a fixed judge input:
it is not ported, and `judge.mjs` pins its value so a changed pattern in a later Lair shows up.

| file | what |
|---|---|
| `hand/citations.rs` | hand Rust, written first |
| `root.pruv`, `pruv.json` | the Pruv port, same structure as hand, contracts with exact boundary pins |
| `judge.mjs` | Node judge: runs the exact TS lines cut from the Lair copy (LMAP-O form, types stripped) |
| `harness.rs` | `cases <file>` prints `hand|pruv` per case; `perf <rounds> <n>` times both lanes |
| `run.py` | cases (boundaries + random, judged), mutants, perf |

Run (Linux lane, the Lair repo not needed there):

```
git -C ~/Projects/lair show 657ef63e:src/shared/evidence.ts > /tmp/x/src/shared/evidence.ts   # once, any dir
python3 bench/l3/citations/run.py --only cases   --lair-copy /tmp/x
python3 bench/l3/citations/run.py --only mutants --lair-copy /tmp/x
python3 bench/l3/citations/run.py --only perf
```

Without `--lair-copy` run.py reads the file with `git show` from `/Users/spica4345/Projects/lair`.
Text is UTF-16 code units (`&[u16]` / `[u16]`, LMAP-X): offsets and lone surrogates match JS.

## Behaviour split (intent / bug / accident)

- Intent: a group `[S<s>-<c>, S<s>-<c>, ..]` with optional whitespace; entries with s or c = 0 are dropped but the
  group still matches; groups overlapping fenced code, inline code or a link/image `[..](..)` are skipped; matches in
  text order, one hit per entry; `uniqueCitations` keeps the first occurrence of each (s, c); `citeKey` = `S<s>-<c>`.
- Accident (kept exactly): `\s` and `trim()` are the JS whitespace set (incl. U+FEFF, U+3000, U+2028; not U+0085,
  U+200B, U+180E); `\d{1,6}` is ASCII only and a 7-digit number fails the whole group; a fence opens on a line
  starting with 0-3 spaces then 3+ backticks or tildes (any info string), closes on the same mark at least as long
  with only whitespace after it, and an unclosed fence runs to the end; inline code needs a closing run of the same
  length and an unmatched run is skipped whole; the link pattern does not nest (`[^\]\n]*`) and takes a leading `!`;
  CRLF works because `\r` is whitespace for the fence close and part of the line otherwise.
- Bug: none found that changes output. (`inFence` in the inline pass also sees inline ranges pushed earlier; the
  scan has already moved past them, so it has no effect.)
- Known differences: none, so no spec judge.

## Structure (hand vs Pruv)

S = same structure. All 21 functions and 4 records are S: `js_space`, `spaces_only`, `digit`, `digit_end`, `number`,
`skip_space`, `pair_at`, `parse_cite_key`, `parse_trimmed`, `cite_key`, `in_ranges`, `find_close`, `link_end`,
`merge_runs`, `excluded_ranges`, `group_end`, `overlaps`, `has_open`, `find_citations`, `listed`, `unique_citations`,
records `CiteRef`, `CiteMatch`, `Span`, `Pair`. Same loops, same allocation spots (one `String` with capacity 16 in
`cite_key`; result `Vec`s grown by push), borrowed `&[u16]` / `[u16]` inputs, `&text[..end]` = `subview(text, 0, end)`.
The stable sort is a three-way merge of the three already-sorted runs (fences, inline code, links) in both.
`merge_runs` reserves `len(ranges)` once in both lanes (`out.reserve(n)` / `vec_reserve::<Span>`; LG-29 lowered it on rs/llvm).
Dedupe is a linear scan (`listed`) in both.

## Results (PC Linux lane, 2026-12-04, branch pruvc)

- Cases: 9426 (P 3122, K 3040, X 1065, F 1084, U 1115), seed 1, 3000 random rounds.
  rs/rust: 0 unexplained differences (hand and Pruv). rs/llvm: 0 unexplained differences, Pruv `K` printed `wait`
  (runs since LG-LLVM-3, 0 unexplained differences).
- Mutants of root.pruv: 16, all killed (2 rejected by the verifier: `digits_7` call_requires, `parse_allow_zero`
  ensures; 14 detected by cases). `< best` -> `<= best` in `merge_runs` is equivalent (no ties reach it) and was
  replaced by `merge_links_last`.
- Perf (median of 9 rounds, ratio Pruv/hand; allocations equal in every cell; lane not fully quiet: load 6.7 on 20
  cores, a mutant run in another slot):

| backend | piece | n=10000 | n=200000 |
|---|---|---|---|
| rs/rust | ranges | 0.911 | 0.998 |
| rs/rust | find | 0.957 | 0.991 |
| rs/rust | unique | 0.953 | 0.979 |
| rs/llvm | ranges | 0.981 | 0.975 |
| rs/llvm | find | 0.980 | 1.029 |
| rs/llvm | unique | 0.974 | 1.033 |

  LG-LLVM-3 rerun with the reserve restored in both lanes (2026-12-04, PC Linux lane, median of 9, allocations equal:
  ranges 8/8 and 12/12, find 16/16 and 24/24, unique 18/18 and 26/26):

| backend | piece | n=10000 | n=200000 |
|---|---|---|---|
| rs/rust | ranges | 0.851 | 0.962 |
| rs/rust | find | 0.879 | 0.987 |
| rs/rust | unique | 0.906 | 0.974 |
| rs/llvm | ranges | 1.065 | 1.001 |
| rs/llvm | find | 0.978 | 1.010 |
| rs/llvm | unique | 1.000 | 0.972 |

  `unique` costs the same as `find` (10.8 ms vs 10.6 ms at n=200000), so the linear dedupe shows no real cost: no LG-16.

## Gaps

- LG-25 (LG-LLVM-3): rs/llvm lowers `string_push_int`, so `cite_key` (K) runs on both back ends (no wait).
- LG-29 (LG-LLVM-3): rs/llvm lowers `vec_reserve::<Span>`, so both lanes reserve again in `merge_runs`.
- Vec-of-record results (`Vec<Span>`, `Vec<CiteMatch>`, `Vec<CiteRef>`) and `Option<CiteRef>` work on both back ends:
  no LMAP-E per-field drivers needed.
