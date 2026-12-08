# LMAP-UD — document archive, chunker and BM25 search (Lair `documents/archive.ts`, `chunker.ts`, `search.ts`)

Lair commit `5144fa1c7`. From `src/documents/archive.ts`: the chunk row layout of `writeArchive`, the range filter of
`readChunks`, `under` / `isRootEnded`, `dropArchiveCaches` and the `evict` decisions; all of `chunker.ts` (`splitText`,
`chunkPage`, `chunkLines` / `chunkBlocks` = `groupNumbered`, `chunkImage`); from `search.ts` the `buildIndex` posting build and
the `scoreIndex` BM25 sum. `VERSION_PATTERN` is `versions.ts:33` (`/^[0-9a-f]{64}$/`), pinned in `run.py`.

## Entries (`hand/docstore.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `chunk_rows(&[ChunkIn])` | `rows.push({n, chars, o, b, ocr})` | `Vec<ChunkRow>` (`chars` = UTF-16 units, `o` / `b` = UTF-8 offset / length) |
| `read_span(&[ChunkRow], from, to)` | the filter and `first` / `last` span of `readChunks` | `Span { start, end, first, rows }` |
| `root_ended(path, roots, sep)` | `isRootEnded` over the host's `endedRoots` | `bool` |
| `drop_caches(paths, root, sep)` | `dropArchiveCaches` for one cache Map | indices of the paths to delete (the host sums both caches) |
| `evict_plan(&[Entry], now, limit, pinned, keep)` | the scan + eviction loop of `evict` | `EvictPlan { acts (Skip / RemoveStale / Count), remove }` |
| `group_numbered(&[Item], max, kind)` | `groupNumbered` (`chunkLines` / `chunkBlocks`) | `Vec<Draft { kind, from, to, text }>` |
| `chunk_page(page, text, max)` / `chunk_image(text, max)` | `chunkPage` / `chunkImage` (`splitText` inside) | `Vec<Draft>` |
| `average(total, count)` | `Math.max(total / i, 1)` | `f64` |
| `build_index(&[Doc])` | `buildIndex` over the token lists | `Index { count, total, lens, terms: Vec<Term { token, list: Vec<Posting> }> }` |
| `query_hits(&[Term], query)` | the `new Set(tokenize(query))` walk and `df = list.length / 2` | `Vec<Hit { slot, df }>` |
| `term_score(tf, len, avg, idf)` / `score_index(avg, lens, terms, &[IdfHit])` | the BM25 sum of `scoreIndex` | `f64` / `Vec<Score { cell, score }>` (first-touch order) |

Not ported (host): every fs / JSON call, the `tables` / `indexes` / `endedRoots` collections and their size limits, `touch`,
`readMeta`, the extraction of the text, `tokenize` (Unicode script classes `\p{Script=Hangul}` …), `Math.log` (Pruv has no `ln`; the
host computes `idf = ln(1 + (count - df + 0.5) / (df + 0.5))` per hit and passes the bits in), the sort of the final score list.
`rs/llvm` has no `score_index` / `term_score` / `IdfHit` / `Score` (an `f64` record result has no C ABI, LG-26): `run.py` cuts
`root.pruv` at the marker comment for the llvm build and compares the hit lists only on that lane.
A record in a `Vec` cannot be changed in place (MAIN-RI1): `build_index` keeps flat working lists (cell / tf / slot per posting)
and groups them with a counting pass, `evict_plan` returns indices, `read_span` returns row indices.

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1); `for c in s.chars()` where it walks characters.

## Known differences

* KD-1 — `trim()`: JS trims the Unicode white space set (U+00A0, U+3000, U+FEFF, U+2003, U+2028 …); the port and the spec variant
  trim ASCII white space (9..13, 32) only (`chunker.ts` four `.trim()` calls).
* KD-2 — `Object.fromEntries(terms)` puts integer-like keys (`"1"`, `"10"`) first in ascending order; the port keeps first-seen order.
  Lair reads `terms` by key only, so only the `buildIndex` row order differs.
* KD-3 — `index.terms[token]` finds inherited keys: a query token `constructor` / `toString` that is no term reads
  `Object.prototype`'s member. The port treats it as absent.
* KD-4 — bounds of the verified helpers: texts and sums are capped at 2^40, row / term / posting lists at 1 000 000 000 / 1 099 511 627 000
  (a longer input is cut, never reached by a real archive); `splitText` needs `max >= 2` (Lair passes 800-ish).
* KD-5 — `mtimeMs` is an integer here (the host rounds); a lone surrogate cannot occur in UTF-8 text.

## Checks

`python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR]` — `--lair-copy DIR` is a folder holding
`src/documents/{archive,chunker,search,versions}.ts` at the pinned commit (lanes without the Lair repo); the repo never stores them.
`judge.mjs` runs Node over the exact Lair lines (`work/lair/` is built per run from `git show`).
