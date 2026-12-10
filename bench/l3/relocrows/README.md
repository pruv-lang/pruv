# LMAP-EO / LMAP-ZJ — store relocation row rules (Lair `store-relocate.ts`)

Lair commit `dc75b4738`, file `src/backend/store-relocate.ts` (the decision half, lines 36-285; `path-compare.ts` and
`project-relocate/map.ts` are read as they are at that commit). LMAP-ZJ moved the pin from `590e20c4`: the only Lair
change is that `moveKeys` no longer has the `browser_risk_modes` table, which is the host's table list, so no port
output changed. The same bundle re-ported hand Rust and Pruv in Rust shape.

| Piece | Lair file:line | Here |
|---|---|---|
| `PathMap` (`createPathMap`) | `src/backend/project-relocate/map.ts` | `pub fn map_path` + its private fns, from `bench/l3/paths` (LMAP-paths, its `i64` form), re-shaped here to `usize` and `Vec<Span>` |
| `withinPath` | `src/backend/path-compare.ts` | `fn within_path` (posix `resolve` from `resolve_abs` + `fn within_key`, `allowSame` true, the `bench/l3/pathcmp` test shape) |
| `mapText` | `store-relocate.ts:41` | `pub fn map_text` (Some = the new text) |
| `mapPathItems` | `:51` | `pub fn map_items` (new list) + `pub fn items_changed` (the boolean); `keep_copies` = the `mode !== 'copy'` filter |
| `mapTurnPaths` | `:62` | `pub fn map_turn` -> `TurnChanges` |
| `mapDelegationPaths` | `:76` | `pub fn map_delegation` -> `DelegationChanges` |
| `mapCompactionPaths` | `:85` | `items_changed` over `restart.documents` (host) |
| `mapSessionHead` | `:94` | `pub fn map_session_head` (1-3 texts) + `map_items` for the lists |
| `needles` | `:107` | `pub fn needles(from, nfc, nfd)` (1..9 forms, linear dedup) |
| `narrow` | `:114` | `pub fn narrow_sql(n)` (the SQL text; the params are the needles) |
| `insideKey` | `:120` | `pub fn inside_key` |
| `moveKeys` loop body | `:123` | `pub fn move_key` (Some(next) = move then drop the old key) |
| `relocateRows` project id check | `:153` | `pub fn project_matches` |
| project_sources filter | `:163` | `pub fn source_path` |
| settings / checkpoints / gaps conflicts and unreadable records | `:190-236` | `pub fn table_verdict` |
| ruleTargets | `:275-283` | `pub fn rule_target` |

Not ported (host): `DatabaseSync` and every prepare / SELECT / UPDATE / DELETE / INSERT, the list of key tables,
`JSON.parse` / `JSON.stringify`, `RelocateWriters`, `rewriteRecords`' row loop (a parse failure or non-object record is
just not passed), object spreads, the `WireError` texts (the host maps verdicts to them), `String.prototype.normalize`
(LG-19: the host passes `nfc` / `nfd` of `from`).

Files: `hand/relocrows.rs` (hand Rust, written first), `root.pruv` (the port, same functions in the same order),
`harness.rs` (cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

| Entry | Host passes | Returns |
|---|---|---|
| `map_text(from, to, value)` | a string field | `Some(next)` only when the map changes it |
| `map_items(from, to, items, keep_copies)` | `Item { path, mode: ItemMode { Other, Copy, NotPath } }` | the new paths (copies kept when `keep_copies`, `NotPath` kept) |
| `items_changed(..same..)` | | `mapPathItems`' boolean |
| `map_turn(from, to, key, dir, att, files, docs)` | `key` / `dir` as `Option<String>`; attachments / documents are mapped with copies kept, resultFiles without | `TurnChanges { key, dir, attachments, result_files, documents }` |
| `map_delegation(from, to, root, dirs)` | `write.root` as `Option<String>`, `write.attempts[].place.dir` items | `DelegationChanges { root, dirs }` |
| `map_session_head(from, to, project_path, root, path)` | `root` None without a chatFolder, `path` None when absent | `[projectPath]`, `+ root`, `+ path` |
| `needles(from, nfc, nfd)` | `from`, its NFC and NFD | the `LIKE` / `instr` needles in TS order, deduped |
| `narrow_sql(n)` | needle count (`usize`) | `instr(lower(record), lower(?)) > 0` joined with ` OR ` |
| `inside_key(from, key)` / `move_key(from, to, key)` | a string key (non-string: host false / skip) | bool / `Some(next)` when it moves |
| `project_matches(project_id, input_project_id)` | | bool (false: the host throws) |
| `source_path(from, to, mode, path)` | `SourceMode { Reference, Copy, Other }`, `path` None when not a string | `Some(next)` |
| `table_verdict(table, keys)` | `Table { WorktreeSettings, Checkpoints, CheckpointGaps }`; per moving key in TS order `KeyFacts { next_exists, record_bad }` | `None` go, `Some(TableStop { SettingsConflict, ArchiveConflict, Unreadable })` |
| `rule_target(has_input, has_row, record, n_keys)` | `RecordState { Object, NotObject, ParseThrew }` | `RuleTarget { Untouched, Set, Delete, Rethrow, Unreadable }` |

Contracts pin: `map_text` is None for a non-absolute value or `from`; an absent field or empty list is never
"changed", and nothing is for a non-absolute `from`; `map_session_head` length by `root` / `path`;
`1 <= len(needles) <= 9`; `len(narrow_sql(n)) == 38n - 4` (0 for n 0); `table_verdict` all clear ⇒ None, checkpoints
any conflict ⇒ `ArchiveConflict` (whole table first, as TS checks every key before any record), gaps never
`SettingsConflict` / `Unreadable`, settings first conflict ⇒ `SettingsConflict`; every `rule_target` case;
`project_matches`, `source_path` and `move_key` cases. Results built from `Vec<String>` elements cannot be named in a
contract (LMAPDK-C1 / LMAPEI-C3) and `map_path` / `string_eq` cannot be called there (LMAPEI-C2, LMAPBZ-C1):
`map_items`, `needles` contents, escapes and dedup are pinned by cases + mutants. The old mask range ensures
(`0..31`, `0..3`, `0..3`) have no counterpart: the results are records and enums.

## Structure vs hand Rust

| Functions (same order in both files) | Difference |
|---|---|
| `is_sep`, `seg_end`, `is_dotdot`, `Span`, `norm_spans`, `push_spans`, `resolve_abs`, `normalize`, `join`, `map_path`, `within_key`, `within_path` | none |
| `ItemMode`, `Item`, `map_text`, `text_changes`, `field_changes`, `item_moves`, `item_after`, `item_changed`, `map_items`, `items_changed` | none |
| `TurnChanges`, `map_turn`, `DelegationChanges`, `map_delegation`, `map_session_head` | none |
| `swap_sep`, `hex_digit`, `json_escaped`, `SepForm`, `sep_form`, `has_form`, `add_form`, `add_forms`, `escaped_form`, `needles`, `narrow_sql` | none |
| `inside_key`, `move_key`, `project_matches`, `SourceMode`, `source_path` | none |
| `Table`, `KeyFacts`, `TableStop`, `archive_verdict`, `settings_verdict`, `gaps_verdict`, `table_verdict`, `RecordState`, `RuleTarget`, `rule_target` | none |

Only the spelling differs: Pruv walks slices with `while` + `vec_get` where hand writes `for`, and guards a `str`
slice with `is_char_boundary` where hand slicing checks it itself.

## Intent / bug / accident

The spec judge (`spec_relocrows.ts`) is the TS block with one change: `withinPath(a, b)` is false unless both start
with `/`, and the map is the identity for a non-absolute `from`.

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | a relative or empty `from` / key resolves against `process.cwd()` in `withinPath` and `createPathMap` | not inside, no change | accident (Lair always passes absolute folders); spec judge, 333 cases |
| KD-2 | `needles` keeps Set insertion order, NFC / NFD forms only when they differ | same order, linear dedup (n <= 9: hand Rust writes `contains`) | intent |
| KD-3 | checkpoints: every key's conflict is checked before any record is read | `archive_verdict` | intent (all-or-nothing archive move) |
| KD-4 | worktree_settings: conflict before the record read (193 before 195) | same order | intent |
| KD-5 | a `ruleTargets` row whose JSON does not parse rethrows the `SyntaxError` | `RuleTarget::Rethrow` | accident, kept (host rethrows) |
| KD-6 | `JSON.stringify` escapes lower-case `\u00xx` and `\b \f \n \r \t` | same | intent |

GAPS:
- G1: the ported fns take texts up to 1,000,000 bytes (the `map_path` bound); a longer item or field is kept unchanged
  and counts as not changed (hand Rust the same, `MAX_TEXT`). TS has no bound. No case exceeds it.
- LG-19: NFC / NFD come from the host (`normalize`); the judge runs as linux (darwin NFC step of `withinPath`:
  LMAPC-G3).
- A lone surrogate cannot reach the port (UTF-8 `str`): the host's job.

## How to run

```
python3 bench/l3/relocrows/run.py                    # cases, mutants, perf (Lair repo at $LAIR_REPO, default ~/Projects/lair; pin dc75b4738)
python3 bench/l3/relocrows/run.py --only cases       # or mutants / perf
python3 bench/l3/relocrows/run.py --random 3000      # random cases on top of the edge and fixed sets (default 3000, --seed 1)
python3 bench/l3/relocrows/run.py --lair-copy DIR    # DIR holds src/backend/{store-relocate.ts,path-compare.ts,project-relocate/map.ts} at dc75b4738
```

The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`; `cargo` must be on `PATH`. `run.py` checks
lines 36-285 of the Lair file against a pinned sha256, writes them after a preamble standing in for the imports
(types, `WireError` / `wire`, the real `withinPath` and `createPathMap` from the copied files), and exports `mapText`,
`mapPathItems`, `needles`, `narrow`, `insideKey`, `moveKeys`. The judge (`node judge.mjs <abs copy> <abs cases.json>`)
runs `relocateRows` on a fake `DatabaseSync` that answers the block's SQL exactly, so table verdicts, rule targets,
project checks and source filters come from the real function.

## Results (LMAP-ZJ, 2026-12-10, Lair dc75b4738, compiler from main dc22156d)

- Cases: 6409 (the 5458 of LMAP-EO's generator at seed 1 plus 951 fixed: control characters and other special texts in
  every text field, empty lists, absent fields, every table and record state). rs/rust 0 and rs/llvm 0 unexplained
  differences, hand and Pruv; 333 KD-1 cases (ts ≠ spec).
- Mutants: 19/19 killed.

Perf smoke (`run.py --only perf`, PC Linux, main dc22156d + this port, 9 rounds, load 0.4-0.5; ratio = Pruv / hand;
every cell above 1.0 has a GAPS row LMAPZJ-P1..P7; max RSS is 1.000 except rs/llvm `needles` 1.005):

| cell | rs/rust time | rs/rust allocs / peak heap | rs/llvm time | rs/llvm allocs / peak heap |
|---|---|---|---|---|
| items L 10000 | 1.107 | 1.089 / 1.050 | 0.958 | 1.003 / 1.046 |
| needles L 100000 | 0.970 | 1.000 / 1.000 | 1.022 | 1.000 / 1.000 |
| movekey L 100000 | 1.083 | 1.046 / 1.216 | 1.001 | 1.049 / 1.155 |
| narrow M 1000 | 0.994 | 1.000 / 1.000 | 0.873 | 1.000 / 1.000 |
| verdict L 100000 | 1.017 | 0 vs 0 / 1.000 | 1.567 | 100 vs 0 / 781 |

rs/llvm `verdict`: the generated binding copies `&Vec<KeyFacts>` into a new view Vec on every call (200000 B).

## Results at 590e20c4 (history: 2026-12-05, release pruvc from e57 16c466de, Mac, the i64 shape)

- Cases: 5458 (edge + 3000 random, seed 1; D319 G332 H294 I293 K1471 N359 P40 R309 S300 T1464 U277), every code of every
  entry hit. rs/rust 0 and rs/llvm 0 unexplained differences, hand and Pruv; 333 KD-1 cases (ts ≠ spec).
- Mutants: 17/17 killed (9 rejected by `ensures`, 8 detected by cases).
- Structure vs hand: the three language-shaped differences above, none in loops or allocation spots.

Perf (smoke, loaded; Mac, load average 20-60; median of 9 alternating rounds, ratio = Pruv / hand):

| Cell | rs/rust | rs/llvm |
|---|---|---|
| `map_items` L (10,000 lists of 20 paths, ≤ 200 B) | 1.113 | 1.038 |
| `needles` L (100,000) | 1.035 | 1.229 |
| `move_key` L (100,000) | 1.053 | 1.111 |
| `narrow_sql` M (1,000) | 1.007 | 1.142 |

All under 1.5x: smoke only, counted in REMEAS-n. A first run showed `narrow_sql` rs/llvm 1.97x with 2 allocs per call:
the harness copied the `PruvOwned<u8>` result into a `Vec` inside the timed loop; the lane now reads its length only.

## Perf at 590e20c4 (history: PC Linux, REMEAS-2, K=5, the i64 shape)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | items L n=10000 | 1.089 (1.064-1.098) | over hand in every run |
| rs/rust | needles L n=100000 | 1.057 (1.038-1.064) | over hand in every run |
| rs/rust | movekey L n=100000 | 1.099 (1.089-1.109) | over hand in every run |
| rs/rust | narrow M n=1000 | 1.013 (0.986-1.018) | noise band (over median) |
| rs/llvm | items L n=10000 | 1.061 (1.053-1.072) | over hand in every run |
| rs/llvm | needles L n=100000 | 1.049 (1.031-1.060) | over hand in every run |
| rs/llvm | movekey L n=100000 | 1.072 (1.068-1.101) | over hand in every run |
| rs/llvm | narrow M n=1000 | 0.836 (0.834-0.899) | at or under hand |
