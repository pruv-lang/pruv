# LMAP-EB — approval-card target names (Lair `app-action-names.ts`)

Lair commit `38275d93`.

| Piece | Lair file:line | Here |
|---|---|---|
| `WORK_FOLDERS_MAX` | `src/backend/app-action-names.ts:27` | `pub fn work_folders_max() -> i64` (10) |
| `CARD_IDS_MAX` | `src/backend/app-action-names.ts:30` | `pub fn card_ids_max() -> i64` (20) |
| `text` | `src/backend/app-action-names.ts:32` | `pub fn text(t: str) -> bool` (the host passes "" for a non-string) |
| `actionTargetNames`, branch choice | `:38`–`:76` | `pub fn action_kind(name) -> i64` (README "Kinds") + `fn boards_prefix` |
| `args.key.split('/')[0]` | `:67` | `pub fn secret_server(key) -> i64` (byte end before the first `/`) |
| `key.startsWith('paneSet:')`, `slice` | `:73` | `pub fn pane_set_id(key) -> i64` (8 or -1) + `pub fn pane_byte` |
| `ENGINE_LABELS[args.to] ?? args.to` | `:62`, `src/shared/contracts.ts:478-480` | `pub fn engine_code(raw) -> i64` + `pub fn engine_label(code, raw) -> String` |
| `` `${found.name} — ${found.path}` `` | `:46` | `pub fn project_label(name, path) -> String` |
| `boardIds` (`Set`, insertion order) | `:77`–`:82` | `pub fn board_ids(board, from, to, card_boards) -> Vec<String>` + `fn add_id` |
| `found.get(id) ?? ''` | `:85` | `pub fn board_names(order, found) -> Vec<String>` |
| `[...new Set(names.map(trim).filter(Boolean))]` | `:88` | `pub fn target_names(names) -> Vec<String>` + `fn is_space`, `fn add_trimmed` |

The insertion-ordered set is `bench/l3/lib/ordset` (`mod ordset;`, built with `--lib bench/l3/lib`); the hand keeps a
`HashSet` plus the order `Vec`. Not ported: the `AppActionNameProbes` interface and the twelve probe calls (store,
schedules, projects, folders, sessions, MCP, pane sets, boards: the host's), `noteTitle` of `./store`, and the reading
of `args` (any JSON).

Files: `hand/actnames.rs` (hand Rust, written first), `root.pruv` (the port, same pub fns in the same order),
`harness.rs` (the host: reads a case line, calls the probes in the TS order and the fns between them; perf),
`judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

The host reads `args` and passes text: a string as is, any other value as "" (so `text` is `len > 0`). Arrays are read
as lists of their elements' text (`rows[i].rowId`, `choices[i].key`, `ids[i]`, `cardIds[i]`); `server` is an object when
`typeof === 'object'` and not null (an array counts). `direction` is 1 `send`, 2 `import`, 0 other. The host calls the
probes in the TS order with the TS arguments; the fns decide branches, caps, labels, ids and the final list.

## Kinds

`action_kind`: 0 none; 1 `notes.note-save`; 2 `notes.note-delete`; 3 `request.schedule-link`;
4 `request.set-session-project`; 5 `request.migrate-work-run`; 6 `request.migrate-undo-run`;
7 `request.import-summary-start` / `-decide`; 8 `request.mcp-login`; 9 `request.secret-store`; 10 `request.mcp-save`;
11 `request.transfer-pane-sets-inspect`; 12 `request.transfer-pane-sets`; 13 `boards.*` (other) and
`app.board-capture-screen` / `-record` / `-add-image`; 14 `boards.board-save-text`; 15 `boards.board-attach`.
Engine codes: 0 codex .. 9 cursor (the `ENGINE_LABELS` order), 10 `none` (retired, label ""), -1 not a key.

## Contracts (pinned boundaries)

`work_folders_max == 10`, `card_ids_max == 20`; `text == (len > 0)`; `action_kind` in 0..15 and 0 under 7 bytes;
`secret_server` in 0..len, no `/` before it, `/` at it; `pane_set_id` is 8 or -1, -1 under 8 bytes, 8 only when every
byte matches `paneSet:`; `engine_code` -1..10, -1 outside 3..8 bytes; `engine_label` lengths for codex (5), copilot
(14), none (0), unknown (the raw text); `project_label` length = name + path + 5 (the em dash is 3 bytes);
`board_ids` at most cards + 3; `board_names` one name per id; `target_names` at most one per input.

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `item.trim()` strips JS white space (NBSP, U+3000, U+2028, BOM, …) | ASCII trim (tab, LF, VT, FF, CR, space). Spec judge: `item.trim()` → `asciiTrim(item)` | accident (names are titles and paths; no Unicode tables in the port) |
| KD-2 | `to` = an `Object.prototype` key (`toString`, `constructor`, `__proto__`, `hasOwnProperty`, `valueOf`) finds the inherited value, pushes a non-string, and `.trim()` throws | only own keys are labels; the raw text otherwise. Spec judge: `Object.hasOwn(ENGINE_LABELS, args.to) ? … : args.to` | bug |
| — | `none` maps to "" and is then filtered out | kept | intent |
| — | `projectId` "" still calls the project probe (`typeof === 'string'`, not `text`) | kept (host) | accident, kept |
| — | an MCP label "" is pushed (`??` keeps "") and then filtered: no fallback to the id | kept | accident, kept |
| — | `paneSet:` with an empty id, and non-string `ids` elements, count in `ids.length` (no package fallback) | kept (host counts them; `text` skips them later) | accident, kept |
| — | `cardBoards` results are added to the board set unchecked ("" included) | kept | intent (probe output trusted) |
| — | secret key `/x` gives server "", so no probe is called | kept | intent |

Every case where `lair.ts` and `spec.ts` differ is a KD-1 or KD-2 case (a TS throw is KD-2); the port is compared with
the spec there.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/actnames/run.py                  # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 38275d93)
PRUVC_RS=<pruvc> python3 bench/l3/actnames/run.py --only cases     # or mutants / perf
python3 bench/l3/actnames/run.py --random 4000                     # random cases (default 30000)
python3 bench/l3/actnames/run.py --lair-copy DIR                   # DIR/src/{shared/contracts.ts,backend/app-action-names.ts} at 38275d93
```

On the PC Linux lane use `work/gate/linuxrun.sh` with `--lair-copy` (no Lair repo there; exit 90–93 = no lane, run on
the Mac). run.py asserts each judged block occurs exactly once at 38275d93, writes `work/lair/lair.ts` and `spec.ts`,
builds rs/rust and rs/llvm, and compares every case line of hand and Pruv against the judge (names and the probe call
log). rs/llvm refuses the root: `String` map values run on llvm since LG-MAP-L3, but `bench/l3/lib/ordset` keeps a native
`HashSet<String>` / `HashMap<String, String>` in a record field, which llvm has no layout for yet; run.py records that
refusal and keeps the llvm cells off the gate (LMAPVALF-L1).

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 29.3-39.7 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | target_names M calls 1000 | 1.004 (0.969-1.113) | noise band (over median) |
| rs/rust | target_names L calls 100000 | 0.955 (0.934-0.965) | at or under hand |
| rs/rust | board_names L calls 10000 | 1.023 (0.982-1.030) | noise band (over median) |

## Perf (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 2.5-3.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | target_names M calls 1000 | 0.917 (0.879-0.989) | at or under hand |
| rs/rust | target_names L calls 100000 | 0.966 (0.907-1.007) | noise band (under median) |
| rs/rust | board_names L calls 10000 | 1.035 (1.018-1.125) | over hand in every run |
