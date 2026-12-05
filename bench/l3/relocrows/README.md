# LMAP-EO — store relocation row rules (Lair `store-relocate.ts`)

Lair commit `590e20c4`, file `src/backend/store-relocate.ts` (the decision half, lines 36-286; `path-compare.ts` and
`project-relocate/map.ts` are read as they are at that commit).

| Piece | Lair file:line | Here |
|---|---|---|
| `PathMap` (`createPathMap`) | `src/backend/project-relocate/map.ts` | `pub fn map_path` + its private fns, copied unchanged from `bench/l3/paths` (LMAP-paths) |
| `withinPath` | `src/backend/path-compare.ts` | `fn within_path` (posix `resolve` from the copied `resolve_abs` + `fn within_key`, `allowSame` true, the `bench/l3/pathcmp` test shape) |
| `mapText` | `store-relocate.ts:41` | `pub fn map_text` (Some = the new text) |
| `mapPathItems` | `:51` | `pub fn map_items` (new list) + `pub fn items_changed` (the boolean); `keep_copies` = the `mode !== 'copy'` filter |
| `mapTurnPaths` | `:62` | `pub fn map_turn` (changed mask: 1 key, 2 dir, 4 attachments, 8 resultFiles, 16 documents) |
| `mapDelegationPaths` | `:76` | `pub fn map_delegation` (mask: 1 write.root, 2 write.dirs) |
| `mapCompactionPaths` | `:85` | `items_changed` over `restart.documents` (host) |
| `mapSessionHead` | `:94` | `pub fn map_session_head` (1-3 texts) + `map_items` for the lists |
| `needles` | `:107` | `pub fn needles(from, nfc, nfd)` (1..9 forms, linear dedup) |
| `narrow` | `:114` | `pub fn narrow_sql(n)` (the SQL text; the params are the needles) |
| `insideKey` | `:120` | `pub fn inside_key` |
| `moveKeys` loop body | `:123` | `pub fn move_key` (Some(next) = move then drop the old key) |
| `relocateRows` project id check | `:153` | `pub fn project_check` (0 ok, 1 mismatch) |
| project_sources filter | `:163` | `pub fn source_path` |
| settings / checkpoints / gaps conflicts and unreadable records | `:190-237` | `pub fn table_verdict` |
| ruleTargets | `:276-284` | `pub fn rule_targets_code` |

Not ported (host): `DatabaseSync` and every prepare / SELECT / UPDATE / DELETE / INSERT, `JSON.parse` /
`JSON.stringify`, `RelocateWriters`, `rewriteRecords`' row loop (a parse failure or non-object record is just not
passed), object spreads, the `WireError` texts (the host maps codes to them), `String.prototype.normalize` (LG-19: the
host passes `nfc` / `nfd` of `from`). The redesign list (one line per TS artefact) is in the bundle NOTES.

Files: `hand/relocrows.rs` (hand Rust, written first), `root.pruv` (the port, same functions in the same order),
`harness.rs` (cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

| Entry | Host passes | Returns |
|---|---|---|
| `map_text(from, to, value)` | a string field | `Some(next)` only when the map changes it |
| `map_items(from, to, paths, modes, keep_copies)` | per item `modes` 0 other mode, 1 `'copy'`, 2 not an object / `path` not a string | the new paths (copies kept when `keep_copies`, mode 2 kept) |
| `items_changed(..same..)` | | `mapPathItems`' boolean |
| `map_turn(from, to, key_is_str, key, dir_is_str, dir, att, att_modes, files, file_modes, docs, doc_modes)` | attachments / documents with `keep_copies`, resultFiles without | mask 0..31 |
| `map_delegation(from, to, root_is_str, root, dirs, dir_modes)` | `write.root`, `write.dirs` | mask 0..3 |
| `map_session_head(from, to, project_path, has_folder, root, has_path, path)` | | `[projectPath]`, `+ root`, `+ path` |
| `needles(from, nfc, nfd)` | `from`, its NFC and NFD | the `LIKE` / `instr` needles in TS order, deduped |
| `narrow_sql(n)` | needle count | `instr(lower(record), lower(?)) > 0` joined with ` OR ` |
| `inside_key(from, key)` / `move_key(from, to, key)` | a string key (non-string: host false / skip) | bool / `Some(next)` when it moves |
| `project_check(project_id, input_project_id)` | | 0 / 1 |
| `source_path(from, to, mode, path_is_str, path)` | mode 0 `'reference'`, 1 `'copy'`, 2 other | `Some(next)` |
| `table_verdict(table, next_exists, record_bad)` | per moving key (in TS order): the target row exists, the record is unreadable; table 0 worktree_settings, 1 checkpoints, 2 checkpoint_gaps | 0 go, 1 settings conflict, 2 archive conflict, 3 unreadable record |
| `rule_targets_code(has_input, has_row, record_state, n_keys)` | record_state 0 object, 1 non-object, 2 parse threw | 0 untouched, 1 set, 2 delete, 3 rethrow, 4 unreadable |

Contracts pin: `map_text` is None for a non-absolute value or `from`; the mask ranges and "nothing passed ⇒ 0";
`map_session_head` length by `has_folder` / `has_path`; `1 <= len(needles) <= 9`; `len(narrow_sql(n)) == 38n - 4`
(0 for n 0); `table_verdict` all clear ⇒ 0, checkpoints any conflict ⇒ 2 (whole table first, as TS checks every key
before any record), gaps never 1 / 3, settings first conflict ⇒ 1; every `rule_targets_code` case; `project_check`,
`source_path` and `move_key` cases. Results built from `Vec<String>` elements cannot be named in a contract
(LMAPDK-C1 / LMAPEI-C3) and `map_path` / `string_eq` cannot be called there (LMAPEI-C2, LMAPBZ-C1): `map_items`,
`needles` contents, escapes and dedup are pinned by cases + mutants.

## Intent / bug / accident

The spec judge (`spec_relocrows.ts`) is the TS block with one change: `withinPath(a, b)` is false unless both start
with `/`, and the map is the identity for a non-absolute `from`.

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | a relative or empty `from` / key resolves against `process.cwd()` in `withinPath` and `createPathMap` | not inside, no change | accident (Lair always passes absolute folders); spec judge, 333 cases |
| KD-2 | `needles` keeps Set insertion order, NFC / NFD forms only when they differ | same order, linear dedup (n <= 9: hand Rust writes `contains`) | intent |
| KD-3 | checkpoints: every key's conflict is checked before any record is read | `table_verdict` table 1 | intent (all-or-nothing archive move) |
| KD-4 | worktree_settings: conflict before the record read (193 before 195) | same order | intent |
| KD-5 | a `ruleTargets` row whose JSON does not parse rethrows the `SyntaxError` | code 3 | accident, kept (host rethrows) |
| KD-6 | `JSON.stringify` escapes lower-case `\u00xx` and `\b \f \n \r \t` | same | intent |

GAPS:
- G1: the ported fns require texts up to 1,000,000 bytes (the `map_path` bound); `map_items` / `item_after` keep a longer
  item unchanged (hand Rust the same, `MAX_TEXT`). TS has no bound. No case exceeds it; the host must not pass more.
- LG-19: NFC / NFD come from the host (`normalize`); the judge runs as linux (darwin NFC step of `withinPath`:
  LMAPC-G3).
- Structure vs hand Rust: same functions, order, loops and allocation spots, with three language-shaped differences:
  hand calls `.is_some()` where Pruv has `text_changes` (`is_some` is contract-only); hand writes the needle forms inline
  where Pruv has `needle_form` / `sep_form` / `escaped_form` (a `Vec<String>` element can only be passed straight to a
  callee, LMAP-DX); hand `needles` has no length guard (Pruv `requires`).

## How to run

```
python3 bench/l3/relocrows/run.py                    # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 590e20c4)
python3 bench/l3/relocrows/run.py --only cases       # or mutants / perf
python3 bench/l3/relocrows/run.py --random 3000      # random cases on top of the edge set (default 3000, --seed 1)
python3 bench/l3/relocrows/run.py --lair-copy DIR    # DIR holds src/backend/{store-relocate.ts,path-compare.ts,project-relocate/map.ts} at 590e20c4
```

The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`; `cargo` must be on `PATH`. `run.py` checks
lines 36-286 of the Lair file against a pinned sha256, writes them after a preamble standing in for the imports
(types, `WireError` / `wire`, the real `withinPath` and `createPathMap` from the copied files), and exports `mapText`,
`mapPathItems`, `needles`, `narrow`, `insideKey`, `moveKeys`. The judge (`node judge.mjs <abs copy> <abs cases.json>`)
runs `relocateRows` on a fake `DatabaseSync` that answers the block's SQL exactly, so table verdicts, rule targets,
project checks and source filters come from the real function.

## Results (2026-12-05, release pruvc from e57 16c466de, Mac)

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

## Perf (PC Linux, REMEAS-2, K=5)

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
