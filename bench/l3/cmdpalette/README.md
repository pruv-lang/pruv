# LMAP-SV · command palette

Pure decision logic of Lair's command palette, ported from `src/renderer/palette.ts` at Lair commit `dc75b4738`.

## Redesign

| Lair original | Shape here |
| --- | --- |
| localStorage, JSON, `unknown` values | The host parses into `RawRecent {text: Option<String>}` (a stored non-string is `None`) and `RawCount {id, value: CountVal}` (`Int(n)` or `Other`). One filter each keeps known string ids (first 50) and known positive integer counts. Count ids are unique, as keys of a JS object are. |
| per-command count record | `Vec<Count {id, n}>`. |
| remember recent, bump count | `remember_recent` puts the id first, drops its duplicates, stops at 50. `bump_count` builds a new Vec in the old order (MAIN-RI1). |
| `recent.indexOf` inside the sort comparator | `Freq {id, n, recent_at}`: the position is computed once (50 when missing), then a stable sort by count desc, position asc. |
| `used` Set | Linear contains over the chosen ids (command lists are under 200). |
| session sort and slice | `session_picks(rows, current: Option<String>)`: stable sort by score desc, then host-converted `updated_ms` desc; stop at 8. |
| entries with `run` closures | Rows `TopRow {section, id}` and per-group count rows; the host attaches labels and closures. |
| palette state and command info | `PState` and `Group` enums. The host passes group, visibility and score per command row. |
| empty-notice and first selection | `first_select` and `key_move` return `Sel::Nothing` or `Sel::At(usize)`; `key_move` takes `active: Option<usize>`. |
| indexOf, regex, max, callbacks | Slice walks; host scores are `Option<i64>`; the better valid of two scores is the sort key; ties keep input order. |

## Source and entries

| `src/renderer/palette.ts` | Entries |
| --- | --- |
| 67-77, 80-100 | `read_recent`, `read_counts`, `remember_recent`, `bump_count` |
| 134-157 | `session_picks`, `set_picks` |
| 213-219, 243-249 | `legacy_filter`, `matching` |
| 251-296 (288-293 inside) | `top_entries`, `browse_counts`, `render_entries` |
| 320-325, 379-380 | `first_select`, `key_move` |

`top_entries` takes the visible command ids in registration order and the recent list in filtered stored order. The host aggregates the per-group browse counts; `browse_counts` adds the legacy row count to `go`. A repeated recent id inside one section is kept, like the source's placement filter. Ids already shown by an earlier section are dropped before the cap.

`render_entries` takes the rows `top_entries` built on the empty top screen and otherwise combines commands, sets, legacy and session rows in source order. Hidden shortcuts apply only for an empty query inside a group. If `first_select(back, true, state)` is `Nothing`, the host shows the empty notice.

## NOTES

| Item | Detail |
| --- | --- |
| Language-forced difference | Sort comparators return i64 in Pruv (SPEC R-6z2-5 spelling for `vec_sort_by`); hand returns `Ordering`. |
| Closed | LMAPPLAN93-G1 (`Option<String>` current), LMAPPLAN93-G2 (`CountVal`), LMAPSB-G2 (`Sel::At(usize)`); shapes first checked in the LMAP-AAT planning repro (`work/lmapplan173/repro/r1_cmdpalette.pruv`, main tree). |
| LMAPKF-C1 / LMAPJR-V1 | The verifier tracks length and permutation for comparator sorts (R-6z2-5). Order and tie stability are checked by oracle cases. Reading elements of a public `Vec<String>` result in a contract is rejected by the type checker, so exact ids, whole filter/compose policy and the first-action index at arbitrary positions are checked by cases. |
| Input range | Dates become valid `updated_ms` on the host; invalid dates are not generated. Command ids and count keys come from the host command table; stored object keys are unique. Scores are optional integers from the matcher. Count bumps beyond JS precision and browse totals beyond usize are outside the compared range and saturate. |

Left to the host: DOM, labels, icons, translations, command run closures, storage reads and writes, JSON parsing, date parsing, rows derived from app availability and window state, legacy item construction and IPC, key event wiring, focus. Match scoring is `bench/l3/searchmatch`.

## Run

```sh
python3 bench/l3/cmdpalette/run.py --only structure
python3 bench/l3/cmdpalette/run.py --only cases --seed 1 --random 4000
python3 bench/l3/cmdpalette/run.py --only mutants --seed 1 --random 4000
python3 bench/l3/cmdpalette/run.py --only perf --rounds 9
```

`PRUVC_RS` selects the compiler. Node's `node:module.stripTypeScriptTypes` is required. The pinned source is read with `git -C $LAIR_REPO show` (default `~/Projects/lair`), or from `--lair-copy DIR` (`python3 work/gapfix14c7/prep_lair_copy.py bench/l3/cmdpalette` builds one at `dc75b4738`). `run.py` asserts every judged range by line number and sha256 and hands the ranges to `judge.mjs`, which runs those lines and prints spec answer, Lair answer and input packet tab-separated; there are no known differences (KD) in the valid input range.

Perf cells: `read_counts-S` (0-256 rows), `session_picks-S` (0-2,000 rows), `matching-S` (180 rows), `top_entries-grid` (counts and recent rows 0-50 each). Records median round time, allocations per round, peak heap and max RSS of a fresh process.
