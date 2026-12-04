# memsimilar (LMAP-CF)

Port of Lair `src/backend/memory-similarity.ts` at commit **cabeafa5** (`/Users/spica4345/Projects/lair`): is a
memory candidate close to one already stored? Character-bigram containment, no AI call, no disk.

| Pieces | TS | Pruv (`root.pruv`) and hand Rust (`hand/memsimilar.rs`), same shape |
|---|---|---|
| constants | `MIN_SHARED = 4`, `MIN_CONTAINMENT = 0.4` | `min_shared() -> 4`, `min_containment_num() -> 2`, `min_containment_den() -> 5` |
| bigrams | `bigrams(text): Set<string>` | `bigrams(flat: str) -> HashSet<i64>` (private: a root entry cannot return a set) |
| candidate grams | iterates `wanted` (a Set) | `distinct_bigrams(flat: str) -> Vec<i64>` (sets cannot be iterated, R-6e-27) |
| find | `findSimilarMemory(candidate, existing): T \| undefined` | `pub find_similar_memory(candidate: str, texts: Vec<String>) -> i64` (index or -1) |

The host prepares the flat text (normalizeMemoryText, NFC, `toLowerCase`, keep only `\p{L}\p{N}`); the ports take it
as is. A pair of code points is one key `a * 2097152 + b` (2^21 > 0x10FFFF). The 0.4 float test is in integers:
`shared * 5 >= size * 2`; every score has denominator `size`, so `score > bestScore` is `shared > best_shared` (from 0)
in both. The WeakMap cache `gramsOf` stays on the host (one set per item per call here, as TS with fresh rows). The host
turns the index back into the row or `undefined`.

| File | |
|---|---|
| `root.pruv`, `pruv.json` | the Pruv port |
| `hand/memsimilar.rs` | hand Rust, the shape reference |
| `judge.mjs` | Node judge: exact Lair lines (LMAP-O form), host prep, expected index |
| `harness.rs` | `cases <file>` prints `hand|pruv` per case; `perf <rounds> <n>` times both lanes |
| `run.py` | cases (fixed boundaries + random, judged), mutants, smoke perf |

Run (Linux lane, the Lair repo not needed there):

```
mkdir -p /tmp/x/src/backend /tmp/x/src/shared                                     # once, any dir
git -C ~/Projects/lair show cabeafa5:src/backend/memory-similarity.ts > /tmp/x/src/backend/memory-similarity.ts
git -C ~/Projects/lair show cabeafa5:src/shared/common-memory.ts > /tmp/x/src/shared/common-memory.ts
python3 bench/l3/memsimilar/run.py --only cases   --lair-copy /tmp/x
python3 bench/l3/memsimilar/run.py --only mutants --lair-copy /tmp/x
python3 bench/l3/memsimilar/run.py --only perf
```

Without `--lair-copy` run.py reads the files with `git show` from `/Users/spica4345/Projects/lair`. The compiler is
`$PRUVC_RS` or the default of `bench/l3/json/run_a2.py`.

## Judge

`judge.mjs` cuts `normalizeMemoryText` (src/shared/common-memory.ts), the two constants, `bigrams`, `gramsOf` and
`findSimilarMemory` out of the cabeafa5 copy; run.py checks each cut is a run of consecutive Lair lines (7 pieces, 34
lines). Host prep is the first line of `bigrams` (`const flat = ...`) wrapped in a judge function. Per case the judge
runs `findSimilarMemory` on the raw texts and again on the host-prepared flat texts (fresh row objects each time) and
stops if they differ; the flat texts go to both ports as UTF-8 hex. Fixed cases cover: fewer than 4 grams, exactly
4 shared, containment exactly 2/5 and just below (4/11), later better item, ties (first wins), repeated grams, empty
candidate / list / items, and prep inputs (spaces, line breaks, U+2028, controls, punctuation, upper case, NFD é and
Hangul jamo, Turkish İ, ß, final sigma, emoji, Arabic-Indic and fullwidth digits, lone surrogates).

## Behaviour split (intent / bug / accident)

- Intent: share of the candidate's distinct bigrams found in an item, at least 4 shared and at least 0.4; the highest
  share wins, the first on ties; under 4 distinct candidate grams there is no match.
- Accident (kept): bigrams cross word boundaries because spaces and punctuation are dropped before pairing
  (`a b` and `ab` are the same); the early `size < 4` return is implied by `shared >= 4` (kept, mutant
  `early_return_le` shows it is still the boundary); `score > bestScore` from 0 never rejects a passing item first.
- Bug: none found.

## Known differences (KD)

None in the ports. Unicode work is on the host and does not reach the ports: KD-2 (Unicode `toLowerCase`), LG-19
(NFC), LMAPCF-G1 (`\p{L}\p{N}` filter). memtext (LMAP-R) holds normalizeMemoryText.

## Results (PC Linux lane, 2026-12-05)

| Check | rs/rust | rs/llvm |
|---|---|---|
| verify + compile | ok | ok (LG-MAP-L: `bigrams -> HashSet<i64>` fn result, LMAPCF-G3 closed) |
| cases (3038: 38 fixed + 3000 random, seed 1; 1616 with a match) | 0 unexplained differences, hand and Pruv | 0 unexplained differences (Mac, 2026-12-05) |
| mutants (Mac) | 7/7 detected: no_min_shared 106, containment_strict 9, containment_3_5 139, tie_last_wins 263, early_return_le 95, no_dedupe 51, key_sum 185 cases | 7/7 detected, same counts |

Contracts: `-1 <= result < len(texts)`, `len(candidate) <= 4 ==> -1`, `len(texts) == 0 ==> -1`, gram counts bounded
by the text length. These are also true for an always -1 body (proof weakness, as in memtext): the judge and the
mutants carry the match behaviour.

## Structure vs hand

| | hand | Pruv |
|---|---|---|
| fns | min_shared, min_containment_num, min_containment_den, bigrams, distinct_bigrams, find_similar_memory | same |
| loops | `for c in chars` x2, `while i < texts.len()`, `while k < wanted.len()` | same |
| sets / vecs | one `HashSet<i64>` per item, one set + one `Vec<i64>` for the candidate | same |

Structure diff = 0.

## Perf (smoke only, counted in REMEAS-n)

rs/rust, 9 candidates per round (4 hits, 3 misses, 2 short), memories of 20-200 code points (Hangul, ASCII, digits),
median of 9, allocations equal (3852 / 385589 per round):

| Cell | PC Linux ratio Pruv / hand | Mac (load ~40) | rs/llvm, PC Linux (LG-MAP-L) |
|---|---|---|---|
| M 100 memories | 1.043 | 2.06, then 0.98-0.99 on rerun | 1.081 (allocs 4561 / 3852) |
| L 10,000 memories | 1.022 | 1.90, then 0.75 on rerun | 1.076 (allocs 455598 / 385589) |

The Mac 2x was load noise (load average ~40): the generated Rust is line for line the hand Rust, and the PC Linux run
and the Mac reruns are ~1.0. rs/llvm (LG-MAP-L) is under 1.5x; the extra allocations are the host set boxes. Smoke
only, counted in REMEAS-n.
