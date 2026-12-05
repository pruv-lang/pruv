# LMAP-DG: command table and menu ids

Port of the pure table half of Lair `src/shared/commands.ts` (commit `125f84be`):

| Lair source | Port (`root.pruv`, same fns in `hand/cmdtable.rs`) |
|---|---|
| `COMMAND_TABLE` (182 rows, line 51) | `command_count()`, `command_id(i)`, `command_group(i)`, `command_runs(i)`, `command_target(i)`, `command_web(i)`, `command_ai(i)`, `command_key_owner_renderer(i)`, `command_has_menu_label(i)`, `command_guest_hidden(i)` |
| `COMMAND_GROUP_ORDER` (7 groups, line 9) | `group_order_count()`, `group_order_at(k)`, `group_name(g)` |
| `COMMAND_INFO` (line 300) lookup | `command_index(id)`: the table index, -1 when not an own key |
| `APP_COMMANDS` / `MAIN_COMMANDS` (lines 303 / 305) | `commands_run_by(runs)`: indices in table order |
| `MENU_LAYOUT` (line 325) with FILE / EDIT / VIEW / WINDOW (316-323), `menuCommandIds` (337) | `menu_command_ids(mode)`: indices in first-seen walk order |

Codes: group = index in `COMMAND_GROUP_ORDER` (go 0 ... help 6); runs screen 0 / main 1; target window 0 / data 1; ai
view 0, setting 1, read 2, change 3, closed 4 (`ScreenCommandAi` order); menu mode local 0 / remote 1.

The `as const` object table is parallel code-indexed tables, one fixed local per field. The `MenuEntry` union is a flat
i64 entry code table: >= 0 a command index, -1 `'-'`, -2 / -3 sub menu start / end (the sub items sit in place),
-10 - r `role:` r. The Set is a first-seen `Vec<i64>` with a contains check. Constants are fns (LMAPAL-G2). Not ported:
bind key lists, menuLabel text keys, i18n names.

`command_index` follows the callers' `Object.hasOwn` guard, so inherited keys (`toString`, `__proto__`, ...) give -1.
`src/renderer/shortcuts.ts:381` uses `id in COMMAND_INFO`, which is true for them. That is a known difference (KD-1),
and the judge counts it.

Contracts pin the counts, the code ranges, the first entries of both run lists, the run list order, and the menu result
shape: non-empty, bounded, in range, pairwise distinct. Id membership cannot be written as a contract because
`string_eq` is not usable in contracts (LMAPBZ-C1). The judge covers it instead.

`hand/cmdtable.rs` and `root.pruv` are generated from one template pair, so the tables match each other. Every entry is
also checked against Lair by the judge.

## Pieces the judge runs

`run.py` builds `work/lair/commands.ts` from the Lair checkout, or from `--lair-copy DIR`. It asserts:

- `src/shared/commands.ts` whole: 348 lines, sha256 `763f0459a4685221`.
- Line 5 (`import { CAPTURE_DEFAULT_KEYS } from './keybindings';`) is exactly as written. It is replaced by a stub
  object, because it only feeds bind key lists, which are not ported, and Node cannot load the extensionless path. Line 4
  is a type-only import that Node strips.

`judge.mjs` answers each case from the file's own exports (`COMMAND_TABLE`, `COMMAND_GROUP_ORDER`, `COMMAND_INFO` via
`Object.hasOwn`, `APP_COMMANDS`, `MAIN_COMMANDS`, `menuCommandIds`).

## Run

```
python3 bench/l3/cmdtable/run.py                 # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 bench/l3/cmdtable/run.py --only cases    # or mutants / perf
python3 bench/l3/cmdtable/run.py --lair-copy DIR # DIR holds src/shared/commands.ts at 125f84be
```

Set `PRUVC_RS` to a release pruvc. Node 22.6+ is needed for type stripping.

Cases: the count, the group order, all 182 rows, both run lists, both menu modes, and `command_index` over:

- every id
- one-byte-off near misses (changed, dropped, added)
- prefix-only ids, case changes, trailing space / NUL
- inherited Object keys and odd names (menu codes, union words)
- `--random` (default 4000) random names

Perf cells (smoke only): `command_index` over M = 10,000 and L = 1,000,000 calls, drawn from all ids plus about one
unknown in four. `menu_command_ids` runs over M = 10,000 and L = 1,000,000 calls, with the two modes alternating. Hand
and Pruv are timed in alternating rounds.

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.5-5.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | index M | 1.088 (1.061-1.111) | over hand in every run |
| rs/rust | menu M | 0.900 (0.895-0.912) | at or under hand |
| rs/rust | index L | 1.089 (1.081-1.096) | over hand in every run |
| rs/rust | menu L | 0.898 (0.885-0.901) | at or under hand |
| rs/llvm | index M | 1.073 (1.058-1.106) | over hand in every run |
| rs/llvm | menu M | 0.856 (0.846-0.886) | at or under hand |
| rs/llvm | index L | 1.079 (1.062-1.092) | over hand in every run |
| rs/llvm | menu L | 0.867 (0.864-0.869) | at or under hand |
