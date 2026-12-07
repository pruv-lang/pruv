# Delegation fold

Benchmark of the pure parts of Lair `src/renderer/delegation-result.ts` (commit `c324aeda`): the result-area test, the result-text cache (LRU, 50 entries / 2,000,000 chars), the auto-read pick of the newest 3 items, the "fold long text" test, the display text of a `sh -c '...'` command, and the counting / grouping pass over a worker activity list. Hand Rust and the Pruv core have the same structure.

| Entry | Input -> result |
|---|---|
| `has_result_area` | `DelegFacts` -> `bool` |
| `cache_get` | cache, key -> `CacheGot { rows, chars, hit }` (a hit moves the row to the newest end) |
| `cache_put` | cache, key, chars -> `CachePut { rows, chars, evicted }` (replace, append, drop oldest while over 50 rows or 2,000,000 chars; keeps the last row) |
| `auto_read` | `Vec<DelegFacts>` -> indexes of the newest 3 result-area items (ties keep the earlier item) |
| `is_long` | text -> more than 1200 UTF-16 units or more than 12 lines (`\n` only) |
| `display_target` | text -> inner command of `zsh/bash/sh [-xc] '...'` without its one pair of quotes, else the text |
| `group_activity` | `Vec<ActFacts>` -> `ActOut { rows, counts, failed }` (per-kind counts, failed count, run rows `{at, n}`) |

Host side (not ported): the cache text itself (kept by the host under the key; the core returns the evicted keys), `WeakMap` memo, `Date.parse` (the host passes `at`), the DOM building and i18n text.

Redesign: `Map` insertion-order LRU -> `Vec` oldest first with a compaction cut; the `SHELL_WRAP` regex -> a hand byte matcher (UTF-8 whitespace table), checked against the regex itself in Node; `text.length` UTF-16 -> units counted from UTF-8; `best.splice` -> bounded insertion in a 3-long Vec; `Record<string, number>` counts -> Vec by kind index; DOM flush -> `RunRow` records.

Shape differences from hand Rust (GAPS `LMAPRY-G1`, `LMAPRY-G2`, `LMAPRY-G3`): see the rows. In short, `ref [u8]` is not a parameter (helpers take `str`), counts and auto-read use `Vec<i64>` (hand `Vec<u32>` / `Vec<usize>`), no vec insert / repeat, `find_key` returns `Option<i64>`.

## Run

From the Pruv worktree root (Node needs `node:module.stripTypeScriptTypes`):

```sh
python3 bench/l3/delegfold/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/delegfold/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/delegfold/run.py perf --rounds 9 --rss
```

`--lair-copy` defaults to `_lair` in this folder: copies of `src/renderer/delegation-result.ts`, `src/shared/turn-diff.ts`, `src/shared/schedule-lists.ts` at `c324aeda` (`git show c324aeda:<path>` in the Lair repo; not committed). The judge compares the pinned lines with the copy and runs them unchanged in a node vm (only the DOM helpers are faked). 5191 cases (cache 519, auto-read 748, is-long 628, display 2649, group 647); 56 mutants run on both back ends. Perf cells: `cache_put`, `auto_read`, `display_target`, `group_activity`, `is_long` (`PRUV_N` sets the list size, default 5000).
