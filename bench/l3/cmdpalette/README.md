# LMAP-SV · command palette

Pure decision logic of Lair's command palette, ported from `src/renderer/palette.ts` at Lair commit `6fc47362c`.

## Redesign

| Lair original | Shape here |
| --- | --- |
| localStorage, JSON, `unknown` values | The host parses into `RawRecent {is_str, s}` and `RawCount {id, is_int, n}`. One filter each keeps known string ids (first 50) and known positive integer counts. Count ids are unique, as keys of a JS object are. |
| per-command count record | `Vec<Count {id, n}>`. |
| remember recent, bump count | `remember_recent` puts the id first, drops its duplicates, stops at 50. `bump_count` builds a new Vec in the old order (MAIN-RI1). |
| `recent.indexOf` inside the sort comparator | `Freq {id, n, recent_at}`: the position is computed once (50 when missing), then a stable sort by count desc, position asc. |
| `used` Set | Linear contains over the chosen ids (command lists are under 200). |
| session sort and slice | Stable sort by score desc, then host-converted `updated_ms` desc; stop at 8. |
| entries with `run` closures | Rows `TopRow {section, id}` and per-group count rows; the host attaches labels and closures. |
| palette state and command info | `PState` and `Group` enums. The host passes group, visibility and score per command row. |
| empty-notice and first selection | `first_select` returns `Sel::Nothing` or `Sel::At`. Pruv returns the position as i64. |
| indexOf, regex, max, callbacks | Slice walks; host scores are `Option<i64>`; the better valid of two scores is the sort key; ties keep input order. |

## Source and entries

| `src/renderer/palette.ts` | Entries |
| --- | --- |
| 68-76, 79-99 | `read_recent`, `read_counts`, `remember_recent`, `bump_count` |
| 133-156 | `session_picks`, `set_picks` |
| 212-218, 242-248 | `legacy_filter`, `matching` |
| 250-295 | `top_entries`, `browse_counts`, `render_entries` |
| 319-324, 378-379 | `first_select`, `key_move` |

`top_entries` takes the visible command ids in registration order and the recent list in filtered stored order. The host aggregates the per-group browse counts; `browse_counts` adds the legacy row count to `go`. A repeated recent id inside one section is kept, like the source's placement filter. Ids already shown by an earlier section are dropped before the cap.

`render_entries` takes the rows `top_entries` built on the empty top screen and otherwise combines commands, sets, legacy and session rows in source order. Hidden shortcuts apply only for an empty query inside a group. If `first_select(back, true, state)` is `Nothing`, the host shows the empty notice.

## NOTES

| Item | Detail |
| --- | --- |
| LMAPPLAN93-G1 (sv1) | Hand session picks take a borrowed slice and `Option<&str>`. Pruv takes borrowed rows plus `has_current: bool` and `current: str` and builds an owned local sort-key Vec, avoiding the llvm-rejected `take Vec<Sess>` plus `Option<String>`. |
| LMAPPLAN93-G2 (sv4/sv8 to sv7) | Hand takes `RawCount.value: CountVal`. Pruv rows use `is_int: bool` and `n: i64`; the harness builds both shapes. `TopIn` is the sv2 shape and the stable comparator sort follows sv3. |
| LMAPSB-G2 (sv5 to sv6) | Pruv `Sel::At` carries i64. Position math is usize on both sides and converts at the Pruv entry. |
| LMAPKF-C1 / LMAPJR-V1 | The verifier tracks length and permutation for comparator sorts (R-6z2-5). Order and tie stability are checked by oracle cases. Reading elements of a public `Vec<String>` result in a contract is rejected by the type checker, so exact ids, whole filter/compose policy and the first-action index at arbitrary positions are checked by cases. |
| Input range | Dates become valid `updated_ms` on the host; invalid dates are not generated. Command ids and count keys come from the host command table; stored object keys are unique. Scores are optional integers from the matcher. Count bumps beyond JS precision and browse totals beyond usize are outside the compared range and saturate. |

Left to the host: DOM, labels, icons, translations, command run closures, storage reads and writes, JSON parsing, date parsing, rows derived from app availability and window state, legacy item construction and IPC, key event wiring, focus. Match scoring is `bench/l3/searchmatch`.

## Run

```sh
python3 bench/l3/cmdpalette/run.py --only structure
python3 bench/l3/cmdpalette/run.py --only cases --lair-copy .briefs/lair --seed 1 --random 4000
python3 bench/l3/cmdpalette/run.py --only mutants --lair-copy .briefs/lair --seed 1 --random 4000
python3 bench/l3/cmdpalette/run.py --only perf --lair-copy .briefs/lair --rounds 9
```

`PRUVC_RS` selects the compiler. Node's `node:module.stripTypeScriptTypes` is required. Without `--lair-copy` the pinned source is read with `git show`. `judge.mjs` runs consecutive cut lines of the source and prints spec answer, Lair answer and input packet tab-separated; there are no known differences (KD) in the valid input range.

Perf cells: `read_counts-S` (0-256 rows), `session_picks-S` (0-2,000 rows), `matching-S` (180 rows), `top_entries-grid` (counts and recent rows 0-50 each). Records median round time, Rust allocations per round and max RSS of a fresh process. Record-Vec cells on rs/llvm are off-gate (GAPFIX-3C / LMAPRV-P1 / GAPFIX3C-N1).
