# actcatalog — LMAP-ER: the decision half of the app action catalog

Port of Lair `src/backend/app-action-catalog.ts` at commit **5ee126a9**: the lookup, summary choice, default base /
screen grade / effect, the outcome judge and `findAppActions` ranking. Written hand-first: `hand/actcatalog.rs` came
first, `root.pruv` has the same fns in the same order.

## Pieces

| Lair 5ee126a9 | Here | Notes |
|---|---|---|
| `getAppAction` (Map over the catalog, last duplicate wins) | `action_index(names, name)` | linear scan from the end, -1 absent; the WeakMap cache stays host |
| `appActionSummary` `??` chain | `summary_pick(ko, has_described, has_english, has_doc)` | 0 described, 1 english, 2 doc, 3 name; "" counts as present (`??`); the texts stay host |
| `VIEW_NAME` regex | `view_prefix(i)` table + `has_prefix` | no regex |
| `defaultAppActionBase` + the policy tables | `base_code(channel, kind, table_view)` | channel = its `CHANNEL_RANK` code (-1 unknown); the host says whether the channel table reads `view`; 0 read, 1 change |
| `screenGrade` | `screen_grade(channel, ai)` | -1 not screen, 0 closed, 1 view, 2 setting, 3 read, 4 change; a non-string `ai` is "" |
| `entryEffect` | `entry_effect(grade, host_effect)` | `appActionEffect` is another file: its effect is a host param |
| `OUTCOME_COMMON` | `outcome_word(i)` / `outcome_of_row(i)` / `common_outcome(outcome)` | outcomes 0 done, 1 accepted, 2 blocked, 3 conflict, 4 partial, 5 failed, 6 unknown |
| `SCREEN_CODES`, `PARTIAL_APP_ACTIONS` | `screen_code(i)` / `in_screen_codes`, `partial_action(i)` / `in_partial_actions` | table fns + scans |
| `countOf`, the error test, `judgeHistoryApp` / `judgeSaves` / `judgeProjectFiles` / `judgeBoards`, `judgeAppActionOutcome` | `count_class`, `error_failed`, `reset_failure`, `history_app_code`, `saves_code`, `project_files_code`, `boards_code`, `outcome_code` | the host reads the `unknown` record into 30 i64 fields (flags, number classes 0 not a number / 1 > 0 / 2 <= 0 / 3 NaN, array lengths or -1), five strings (`code`, `status`, `error`, `save.kind`, `outcome`; non-string "") and `results[].action`; the TS order is kept |
| `findAppActions` | `delim_len`, `fold`, `range_eq`, `find_in`, `is_seg_sep`, `segment_has`, `weigh`, `name_after`, `sorts_after`, `stable_order`, `find_order` | tokens / words as (start, end) ranges over the query, ASCII fold on compare, a stable merge sort (score desc, name asc), the empty-query channel round robin; returns entry indexes, the host builds the `found()` objects |

Not ported: `readCatalog` / `loadAppActionCatalog` / `isEntry` (fs, JSON, Promise), `describeAppAction` /
`englishAppAction` / `appActionEffect` (other files; the judge has stand-ins), the `found()` object build, the caller's
channel filter / offset (app-actions.ts).

## Contracts

Boundary contracts are exact (see `root.pruv`): `action_index` range, every `summary_pick` / `entry_effect` /
`count_class` / `error_failed` branch, `outcome_of_row` row bands, `screen_grade` -1 iff not screen, `outcome_code` is
`done` when `ok` is not false-like, `delim_len` per byte class, `fold`, `find_order` length <= limit (1 when limit < 1)
and indexes in range. None holds for an always-empty result where a hit is owed: that "a matching entry is returned at
all" cannot be written because the name / text elements of a `Vec<String>` cannot be read in a contract and a `str`
fn cannot be called there (LMAPDK-C1 / LMAPEI-C2), so it is pinned by the cases and the `find_always_empty` mutant
(killed by 1,090 cases).

## Intent / bug / accident

- Intent (kept): the last duplicate name wins; `??` keeps ""; `screen.*` with `ok === false` is blocked for the
  screen codes, unknown for `unconfirmed`, else failed; the outcome table is read only after the per-name judges;
  find weights per word (name segment 5, else inside the name 3; text 2; a key 1), the better of the whole token and its
  `-` words, +3 per hit, +1 described, score desc then name asc; an empty query takes channels in rank order round by round.
- **KD-1 (accident, judged by spec):** `OUTCOME_COMMON` is a plain object, so `outcome: 'toString'` (`constructor`,
  `__proto__`, `hasOwnProperty`, ...) reads an `Object.prototype` member instead of undefined. The port gives unknown;
  the spec judge reads the table with `Object.hasOwn`.
- **KD-2 (intent difference, judged by spec):** `query.toLowerCase()` / `entry.name.toLowerCase()` fold all of Unicode;
  the port folds ASCII (text and keys are lowercased by the host). The spec judge replaces those two with an ASCII fold.
- KD-3 (noted, not generated): the name tie-break compares UTF-16 units in TS and UTF-8 bytes via `name_after` calling `str_cmp` here (LMAPDR-G1); they differ only between a
  supplementary char and U+E000-U+FFFF at the first difference.
- Accident, not a KD: the empty-query comparator `a.name < b.name ? -1 : 1` is inconsistent for equal names; the
  generated catalogs have unique names.

## How to run

```
python3 bench/l3/actcatalog/run.py                    # cases, mutants, structure, perf (needs /Users/spica4345/Projects/lair at 5ee126a9)
python3 bench/l3/actcatalog/run.py --only cases       # or mutants / structure / perf
python3 bench/l3/actcatalog/run.py --lair-copy DIR    # DIR/src/backend/app-action-catalog.ts as it is at 5ee126a9
```

The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`. `run.py` writes
`work/lair/src/backend/app-action-catalog.ts`, asks `judge.mjs --print-cuts` for the 19 exact pieces it runs and
asserts each is a run of whole lines of that copy (LMAP-O), then the judge runs every case on the TS pieces and on the
spec (KD-1 / KD-2 edits) and prints `ts`, `spec` and the host line; both lanes must equal the spec.

## Results (2026-12-05, Mac)

- Cases: 5,148 (I 241, S 298, B 1,277, G 418, O 1,456, F 1,458), 0 unexplained differences on rs/rust and rs/llvm;
  judged by spec: KD-1 37, KD-2 49.
- Mutants: 21, all killed — 18 by cases, 3 rejected by the verifier (`summary_english_in_ko`, `outcome_value`,
  `count_class_zero`).
- Structure vs hand: 0 (33 fns in the same order; while / if / vec allocation counts equal per fn).

Perf, smoke, loaded (Mac, 1-min load ~3-15; median of 7; ratio Pruv / hand; allocs per round Pruv / hand):

| Cell | rs/rust ratio | rs/rust allocs | rs/llvm ratio | rs/llvm allocs |
|---|---|---|---|---|
| find_order L 1,000 queries / 400 actions | 0.870 | 25,758 / 25,808 | 0.872 | 23,858 / 25,808 |
| find_order L 1,000 queries / 4,000 actions | 0.873 | 31,814 / 31,864 | 0.869 | 29,914 / 31,864 |
| outcome_code L 100,000 | 1.058 | 0 / 0 | 1.162 | 0 / 0 |
| action_index L 100,000 | 1.113 | 0 / 0 | 1.349 | 0 / 0 |

No cell at 1.5x: smoke only, counted in REMEAS-n.

## Perf (PC Linux, REMEAS-4, K=5) — superseded by REMEAS-8 below

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 4.3-9.6 at run start (loaded: 2 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | find n=400 | 0.794 (0.791-0.800) | at or under hand |
| rs/rust | find n=4000 | 0.781 (0.774-1.459) | noise band (under median) |
| rs/rust | outcome n=100000 | 1.028 (1.005-1.154) | over hand in every run |
| rs/rust | index n=100000 | 0.974 (0.956-1.862) | noise band (under median) |
| rs/llvm | find n=400 | 0.794 (0.768-0.834) | at or under hand |
| rs/llvm | find n=4000 | 0.794 (0.589-0.811) | at or under hand |
| rs/llvm | outcome n=100000 | 1.077 (1.038-1.120) | over hand in every run |
| rs/llvm | index n=100000 | 1.487 (1.470-1.507) | over hand in every run |

## Perf (PC Linux, REMEAS-8, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main 6e47e545, perf mode of run.py with 15 rounds; WSL 1-min load 1.4-16.8 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | find n=400 | 0.783 (0.778-1.003) | noise band (under median) |
| rs/rust | find n=4000 | 0.771 (0.765-0.776) | at or under hand |
| rs/rust | outcome n=100000 | 1.013 (0.500-1.070) | noise band (over median) |
| rs/rust | index n=100000 | 0.979 (0.932-1.122) | noise band (under median) |
| rs/llvm | find n=400 | 0.831 (0.828-0.892) | at or under hand |
| rs/llvm | find n=4000 | 0.845 (0.519-0.848) | at or under hand |
| rs/llvm | outcome n=100000 | 1.059 (1.029-1.081) | over hand in every run |
| rs/llvm | index n=100000 | 1.401 (1.380-1.470) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.3-10.1 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | find n=400 | 0.791 (0.788-0.988) | at or under hand |
| rs/rust | find n=4000 | 0.774 (0.760-0.791) | at or under hand |
| rs/rust | outcome n=100000 | 1.024 (0.989-1.057) | noise band (over median) |
| rs/rust | index n=100000 | 0.985 (0.974-0.989) | at or under hand |
| rs/llvm | find n=400 | 0.840 (0.830-1.245) | noise band (under median) |
| rs/llvm | find n=4000 | 0.845 (0.754-0.850) | at or under hand |
| rs/llvm | outcome n=100000 | 1.076 (1.034-1.105) | over hand in every run |
| rs/llvm | index n=100000 | 1.388 (1.367-1.413) | over hand in every run |
