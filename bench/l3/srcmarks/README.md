# Source marks

Benchmark of the pure parts of Lair `src/renderer/composer-sources.ts` (commit `c324aeda`, lines 9-130): the per-conversation table of where each pending attachment came from (tab copy, selection, element pick), the prune by live ids / live conversations, the "changed / closed" mark a tab notification puts on a tab copy, and the chip key text. Hand Rust and the Pruv core have the same structure.

| Entry | Input -> result |
|---|---|
| `has_any` | `Sources` -> `bool` (false = the host unwatches tab notifications) |
| `set_source` | table, session, attachment, kind, tab id, url, title -> table (replaces the same attachment, which moves to the end of its session, mark cleared) |
| `drop_source` | table, session, attachment -> table |
| `prune_sources` | table, session, live attachment ids -> table (other sessions untouched) |
| `prune_closed` | table, live session ids -> table |
| `tab_change` | table, tab id, closed, url, title -> `TabChangeOut { rows, changed }` (only `Tab` rows of that tab that are not `Closed`: closed -> Closed, url/title differ -> Changed, else unmarked) |
| `source_key` | table, session, attachment -> `kind\|tabId\|title\|url\|mark`, or `""` |

Host side (not ported): the fake-able `tabAttachBridge().onTab` subscription (watch on first row / unwatch when `has_any` is false), `scheduleRender` (when `changed`), `sourceOf` / `markOf` (field reads), the mention tab supply and viewers.

Redesign: the nested `Map<session, Map<attachment, Entry>>` plus `copiesByTab` index becomes one `Sources { rows: Vec<SourceRow> }` table in insertion order; `tab_change` scans the rows instead of using the per-tab index (measured: `tab_change`, 50 rows per tab and 1 row per tab). Row order across sessions differs from the nested Map, so the judge compares per-session attachment order and keys, not the flat order.

Shape differences from hand Rust (GAPS `LMAPRX-G1`, `LMAPRX-G2`, `LMAPRO-G1`, `LMAPRQ-G1`): the mark is an enum with an `Unmarked` variant in Pruv (hand: `Option<SourceMark>`); the live id list travels in `LiveIds { ids }`; `find_row` returns `Option<i64>` (hand `Option<usize>`); compaction moves the row fields with `replace` (no record swap; hand `swap`); `tab_change` returns the rows in a flat record.

## Run

From the Pruv worktree root (Node needs `node:module.stripTypeScriptTypes`):

```sh
python3 bench/l3/srcmarks/run.py cases --lair-copy /path/to/pinned-lair
python3 bench/l3/srcmarks/run.py mutants --lair-copy /path/to/pinned-lair
python3 bench/l3/srcmarks/run.py perf --rounds 9 --rss
```

`--lair-copy` defaults to `_lair` in this folder (a copy of `src/renderer/composer-sources.ts` at `c324aeda`: `git show c324aeda:src/renderer/composer-sources.ts` in the Lair repo; not committed). The judge compares the pinned lines with the copy and runs them unchanged in a node vm with a fake tab bridge and `scheduleRender`. Cases are op scripts (set, drop, prune, prune closed, tab change, key) on a fresh table: boundaries, the mark sequence, replace order, prune boundaries and 660 scripts in total with colliding small pools, empty and non-ASCII texts. 32 mutants run on both back ends. Perf cells: `set_source` (2000 rows), `set_grow`, `prune_sources`, `prune_move`, `tab_change` (50 rows per tab), `tab_change_few` (1 per tab), `prune_closed`, `source_key`.
