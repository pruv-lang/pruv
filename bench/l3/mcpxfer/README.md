# LMAP-EZ — MCP server transfer decisions (Lair `transfer/mcp.ts`)

Lair commit `67a8cfa4`.

| Piece | Lair file:line | Here |
|---|---|---|
| `MAX_LABEL` | `src/backend/transfer/mcp.ts:25` | `pub fn max_label() -> i64` |
| `copyTitle` | `src/backend/transfer/i18n.ts:3` | `pub fn copy_title(title, computer, en) -> String` + `push_from`, `is_space`, `is_lead`, `cp_end`, `trim_lo`, `trim_hi` |
| `copyServerLabel` | `mcp.ts:151` | `pub fn copy_server_label(label, computer, en, taken: Vec<String>) -> String` + `cp_count`, `title_extra`, `label_room`, `digits`, `copy_name`, `taken_has`, `copy_label_in` |
| `TOKEN_SHAPE` | `:87` | `token_shape` + `is_word`, `in_class`, `run8`, `starts_at`, `unit_size`, `bearer_tail`, `is_gh_kind`, `is_xox_kind` |
| `SECRET_NAME` | `:89` | `secret_name` + `fold_eq`, `fold_at` |
| `hasSecretArg` | `:95` | `pub fn has_secret_arg(args: Vec<String>) -> bool` + `eq_at`, `secret_pair` |
| `commandFound` | `:53` | `pub fn command_mode(command, win) -> i64`, `pub fn command_candidates(command, win, pathext, path) -> Vec<String>`, `pub fn command_found(mode, answers) -> bool` + `is_sep`, `is_letter`, `ends_with_ext`, `part_end`, `push_variants`, `normalize_string`, `join_path` |
| `definitionOf` | `:72` | `pub fn engine_index(name) -> i64` (the host builds the engine mask), `pub fn scope_project(name, names) -> i64`, `pub fn find_str` |
| `collectMcp` | `:111` | `pub fn collect_pick(sel, ids, secret) -> Vec<i64>` + `fail_code`; `pub fn need_line(label, name) -> String` |
| `validateMcp` | `:129` | `pub fn validate_ok(labels, slugs) -> bool` |
| `sameKey` | `:142` | `pub fn same_def(a_..., b_...) -> bool` + `same_list`, `count_of`, `same_multiset` |
| `previewMcp` | `:164` | `pub fn existing_index`, `pub fn preview_state`, `pub fn preview_copies`, `pub fn preview_warn` |
| `applyMcp` | `:205` | `pub fn apply_action(sel, def) -> i64`, `pub fn apply_counts(actions, saved) -> Vec<i64>` |

Not ported (host): `executableOnDisk` (fs), `process.env.PATH` / `PATHEXT` / `process.platform` defaults,
`readMcpServers`, `projectOfScope`, `randomUUID`, `mcpSave`, `transferError`, the item object spreads, choice lists and
key texts. Entries take per-field columns (LMAPAM-P1).

Files: `hand/mcpxfer.rs` (hand Rust, written first), `root.pruv` (the port, same structure; extra `own` / `push_text` are
hand's `to_owned` / `push_str`), `harness.rs` (cases + perf), `judge.mjs` (Node judge), `run.py` (runner), `pruv.json`.

## Entries

- `copy_title(title, computer, en)`: `title (computer에서)` / `title (from computer)`.
- `copy_server_label(label, computer, en, taken)`: the label clipped to the room left by the title (40 code points
  total, the machine clipped to 12 and trimmed, `PC` when empty), then ` 2` .. ` 99` while taken; after 99 the last try
  is returned even if taken (TS cap, kept). `taken` goes into a local `HashSet<String>`.
- `has_secret_arg(args)`: any arg whose text has a token shape, or whose name part (before the first `=` at index > 0)
  matches the secret words (ASCII case folded) and has a value (`=` with text after it, or a `-` flag followed by an
  arg not starting with `-`).
- `command_mode`: 0 absolute (posix `/`; win32 a separator or `X:` + separator), 1 has a separator (found), 2 PATH
  search. `command_candidates`: the paths `commandFound` probes, in order (each PATH folder, quotes stripped, joined by
  the Node v26.4.0 `normalizeString` rule, then the PATHEXT variants on win32). `command_found(mode, answers)`: mode 1,
  or any answer 1.
- `collect_pick(sel, ids, secret)`: `[0, picks...]` with pick `k` kept and `-1 - k` excluded as secret, `[1]` missing
  server (also an empty selection), `[2]` nothing kept. Status-prefixed `Vec<i64>` because `Result<Vec<i64>, i64>` is
  not accepted.
- `same_def`: kind, target, args (stdio only, in order), engine mask, policy, confirmWrites, project flag and name, env
  and header names as multisets: the `JSON.stringify` key compare without building it.
- `preview_state`: 0 new / 1 identical / 2 same-name; `preview_copies`: the copy title column, the taken set seeded with
  local + manifest labels and growing with each copy; `preview_warn`: stdio, not identical, command not found.
- `apply_action(sel, def)`: choice codes 0 absent, 1 create, 2 copy, 3 skip, 4 overwrite, 5 append, 6 other ->
  0 skip / 1 save create / 2 save copy / 3 write-failed. `apply_counts(actions, saved)`: `[create, copy, skip, 0, 0]`.

Over-long texts (2^30 bytes and more) are a run-time guard, not a pub `requires`: a `Vec<String>` element length in a
runtime-checked pub contract does not compile ("type str has no contract representation", LMAPBC-G1 / LG-14).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| I-1 | numbered copies ` 2` .. ` 99`, the label clipped so the title stays within 40 code points | same | intent |
| I-2 | the manifest labels are taken too, so a copy never takes another incoming row's label | same | intent |
| I-3 | a secret stdio server is excluded, not sent; nothing left -> `transfer-invalid-mcp` | same | intent |
| A-1 | after 99 tries the 99th name is returned even if taken | same | accident, kept |
| A-2 | `--token -v`: a flag followed by a dash arg is not a secret pair | same | intent (kept) |
| KD-1 | clip `trim()` strips Unicode spaces (U+00A0, U+3000, U+2028 ...) | ASCII TAB..CR + SPACE | accident: spec judge = ASCII trim |
| KD-2 | `\s+\S{4,}` after Bearer are Unicode classes | ASCII | accident: spec judge = ASCII classes |
| KD-3 | `toLowerCase()` of PATHEXT and the probed path is Unicode (`ẞ`, `İ`) | ASCII lower | accident: spec judge = ASCII lower |
| KD-4 | win32 `join` UNC / device root (`\\srv\share`) and the CVE-2024-36139 `.\` prefix before a first segment holding `:` | the plain normalize rule | accident: spec judge = `win32.join` with the folder's `\\` read as one root separator and no `.\` guard prefix |

Judge copy (`run.py lair_copy`): `mcp.ts` at `67a8cfa4` with the `import type` lines dropped, `MCP_ENGINE_IDS` written in
from `shared/mcp-engines.ts` + `ACP_ENGINE_IDS` (`shared/contracts.ts`), `copyTitle` inlined from `i18n.ts`,
`readMcpServers` = identity over already-read rows, `projectOfScope` as in `mcp-registry.ts`, and one export line.
`spec.ts` = the same with KD-1..4 swapped in. A case may differ from TS only where the spec copy differs from TS.

## Run

```
python3 bench/l3/mcpxfer/run.py --only cases      # 5416 cases, rs/rust and rs/llvm
python3 bench/l3/mcpxfer/run.py --only mutants    # 20 string edits of root.pruv
python3 bench/l3/mcpxfer/run.py --only structure  # fn names / order, loops and set inserts per fn
python3 bench/l3/mcpxfer/run.py --only perf       # smoke
```

Needs the Lair repo at `/Users/spica4345/Projects/lair` (or `--lair-copy` with the four files), Node >= 22.6 (type
stripping), `pruvc-rs`.

Results (2026-12-05, Mac): cases 5416 on rs/rust and rs/llvm, 0 unexplained differences; spec-judged (TS != spec) T 285,
H 35, M 171, X 27, P 4. Mutants 20/20 killed (9 rejected by the verifier, 11 detected by cases). Structure diff 0
(58 fns).

## Perf (smoke, loaded; Mac load ~10-17; median of 9 rounds; ratio Pruv / hand)

| Cell | rs/rust | rs/llvm | Note |
|---|---|---|---|
| `has_secret_arg` L 100,000 arg lists | 0.897 | 1.075 | smoke only, counted in REMEAS-2 |
| `copy_server_label` M 1,000 labels over 200 taken | 1.041 | 0.826 | smoke only, counted in REMEAS-2 |
| `same_def` L 100,000 pairs | 1.007 | 1.425 | smoke only, counted in REMEAS-2 |

Allocations equal per round on rs/rust; `copy_server_label` on rs/llvm 195,200 vs 208,200 (fewer in Pruv).

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 3.9-8.4 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | secret n=100000 | 0.986 (0.977-0.992) | at or under hand |
| rs/rust | label n=1000 | 0.995 (0.986-1.008) | noise band (under median) |
| rs/rust | same n=100000 | 1.075 (1.067-1.091) | over hand in every run |
| rs/llvm | secret n=100000 | 1.137 (1.120-1.139) | over hand in every run |
| rs/llvm | label n=1000 | 0.554 (0.540-0.560) | at or under hand |
| rs/llvm | same n=100000 | 1.129 (1.117-1.135) | over hand in every run |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 4.2-25.5 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | secret n=100000 | 1.080 (0.993-1.130) | noise band (over median) |
| rs/rust | label n=1000 | 0.803 (0.486-1.226) | noise band (under median) |
| rs/rust | same n=100000 | 0.827 (0.651-1.113) | noise band (under median) |
| rs/llvm | secret n=100000 | 1.141 (1.110-1.316) | over hand in every run |
| rs/llvm | label n=1000 | 0.530 (0.411-0.791) | at or under hand |
| rs/llvm | same n=100000 | 1.071 (1.009-1.228) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-1.3 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | secret n=100000 | 0.979 (0.974-0.981) | at or under hand |
| rs/rust | label n=1000 | 0.982 (0.980-0.995) | at or under hand |
| rs/rust | same n=100000 | 1.077 (1.053-1.082) | over hand in every run |
| rs/llvm | secret n=100000 | 1.139 (1.113-1.152) | over hand in every run |
| rs/llvm | label n=1000 | 0.545 (0.537-0.561) | at or under hand |
| rs/llvm | same n=100000 | 1.128 (1.101-1.134) | over hand in every run |
