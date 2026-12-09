# ghreview (LMAP-WF)

GitHub PR review readout and the AI check-log page from Lair `3a86c2288` (`/Users/spica4345/Projects/lair`):

| Piece | Lair lines |
|---|---|
| `stored_pr` | src/backend/github.ts `storedPr` pick 1324-1325 (`filter(number).sort(lastCheckedAt desc)[0]`) |
| `check_log_page` | github.ts `checkLogPage` 1333-1346, with src/backend/requests/ai-result.ts `AI_RESULT_BYTES` 5, `bytesOf` 7, `largestFit` 22-33, `isHigh/LowSurrogate` 35-36, `alignOffset` 38-41, `fitSlice` 64-76 |
| `read_threads` | github.ts `text` 420, `REVIEW_TEXT_CHARS` 1318, `cut` 1401-1404, `lineOf` 1405, the `readThreads` walk after `ghRun` 1415-1430 |
| `read_reviews` | ghJson's `JSON.parse` try/catch 170-171 and the `readPrReviews` review loop 1446-1451 |

The brief's line numbers are about two lines off the pinned file (`lineOf` 1407 → 1405, the walk 1415-1428 → 1415-1430,
the loop 1444-1447 → 1446-1451); run.py pins the real lines by sha256.

Not ported (host): `gitIdentity`, `store.findGithubPrs`, `ghRun` / `ghJson` and their failure `classify`,
`reasonText` / `unreadableWire` / `wire` / `wireLocal`, joining `errors`, the `aiCheckLog` cache, `readCheckLog`,
`maskRegistered`. The host passes the stored records, the masked log and the gh stdout text.

## Shape

- `stored_pr(prs: &[StoredPr] / Vec<StoredPr>, number) -> Option<usize>`: one walk keeping the first record with the
  greatest stamp (the stable sort keeps store order among ties); no sort, no copy.
- `check_log_page(check: &GhCheck, masked: &str, redactions: usize, truncated_by_limit: bool, offset: Option<i64>) -> String`:
  the `JSON.stringify` text of the page. The check head (`{"kind":"log","check":{..},"offset":`) is written once; one
  page writer (`page`) serves every `largestFit` probe and the final page. Units are counted from UTF-8; a probe cut
  inside a surrogate pair writes the lone unit as `\udxxx` (as JS) through `lead` / `tail`. Without an offset the page
  ends at the log end: `unit_back` walks UTF-8 bytes back from the end.
- `read_threads(stdout) -> ThreadsRead { read: Read { Unparsed, NoNodes, Nodes }, first_error: Option<String>, threads: Vec<Thread> }`,
  `Thread { path, line / original_line: Option<i64>, resolved, outdated, comments: Vec<Comment { author, body, truncated, url, created_at }> }`.
- `read_reviews(stdout) -> Option<Vec<Review { author, state, body, truncated, submitted_at, url: Option<String> }>>`
  (`None`: ghJson's `JSON.parse` threw).
- JSON in: one tape read (hand: the jsonkeep `Node` tape; Pruv: pkgs/json), member lookup keeps the last of repeated
  keys (as `JSON.parse`), strings are borrowed unless they hold an escape.

Copied read-only: the jsonkeep (LMAP-VP) string writer and tape walk via pageshrink (LMAP-VY, `dc7f4fa5`), ghwatch
(LMAP-VB) `cut_review` / `units_over` / `units_prefix` / `space_width` / `trim_start`, pageshrink `Search` /
`search_start` / `search_step` / `units` / `unit_cut` / `cut_from` / `high_surrogate` / `align_offset` / `fit_slice`
(Pruv: fit_slice calls this piece's page writer; pageshrink's `Cut {pos, inside}` is `Pos` here because `Cut` is
cut_review's record).

Pruv differences from hand (GAPS): closures are refused in module mode (LMAPVY-G1 / LMAPQL-G5) so `largest_fit` is the
`Search` value its callers drive and `fit_slice` calls `page` itself; `fit_slice` returns the body's end byte where hand
returns `&str` (K07); tape spans are re-checked at run time (LMAPVP-G2); the page facts travel as `page` arguments where
hand bundles them in `Log<'a>` (same values, no copy); `cut_review`'s `body` is moved out of the record with the
field restored by the next statement (`type/foreign_move` rule).

## Known differences (spec judge in judge.mjs)

- KD-1 `localeCompare` on `lastCheckedAt` is byte order on the domain (ASCII ISO stamps or missing / `''`); the
  judge asserts the `localeCompare` sign equals the byte order for every pair it compares.
- KD-2 `lineOf`: `Number.isInteger` of an integral number written as `5.0` / `5e0`, or past 2^53, is out of the domain;
  the port reads a plain integer token in the safe range (judge: `JSON.parse` reviver `context.source`).
- KD-3 `masked` is never empty (`readCheckLog` returns before `checkLogPage` on a blank log). Nesting stays within the
  pkgs/json limit (≤ 100 in cases) and input under 16 MiB.
- KD-4 no lone surrogate in any text (UTF-8 `str`).
- KD-5 `cut` at 4000 units never splits a surrogate pair (JS would keep a lone high surrogate; ghwatch KD).
- KD-6 a truthy `errors[0].message` is a string (a number would be stringified by the template).

## Run

```
python3 bench/l3/ghreview/run.py [--lair-copy DIR] [--seed 1 --random 10000] [--only cases|mutants|perf] [--k 3 --rounds 3]
```

`--lair-copy DIR` holds `src/backend/github.ts` and `src/backend/requests/ai-result.ts` from `3a86c2288` when no Lair
checkout is at `$LAIR_REPO` (default `~/Projects/lair`).

## Smoke (PC Linux, linuxrun slot 1, K=3 x 3 rounds, smoke only)

| cell | rs/rust | rs/llvm | note |
|---|---|---|---|
| stored_pr S | 1.251x (first run 1.555x) | 0.937x | rs/rust entry scans every `last_checked_at` per call (LMAPWF-P1) |
| stored_pr M | 2.508x (first run 1.615x) | 1.563x | same; rs/llvm inline word `str_cmp` vs `memcmp` (LMAPWF-P2) |
| check_log_page M / L | 1.047x / 1.036x (first run 0.964x / 0.958x) | 0.873x / 0.857x | allocs 30 324 vs 94 384 (hand) |
| read_threads M | 1.154x | 1.179x | tape records, span re-checks (LMAPWF-P4) |
| read_reviews M | 1.086x | 1.130x | peak heap 1.35x (LMAPWF-M1) |

Max RSS 1.004x / 1.001x. Rows in work/lgapplan/GAPS.md (LMAPWF-*).
