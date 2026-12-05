# LMAP-EL: Lair `output-folder.ts` (output folder decisions) in Pruv

This is a port of the decision half of Lair `src/backend/output-folder.ts` at commit **590e20c4**, in the LMAP-O judge
form. `run.py` takes the exact Lair lines (from `git show 590e20c4:...` in /Users/spica4345/Projects/lair, or from
`--lair-copy <dir>`): output-folder.ts 12-25, 65-66, 70-79, 86-124, 134-159 and the path-compare.ts lines they call
(33-48 `comparePaths` / `samePath`, 76-108 `comparableForm` .. `withinPath`). It asserts that each piece matches once,
puts them after a small host prelude in `work/lair/lair.ts`, and makes `spec.ts` from lair.ts plus the port's rules
(KD rows). `judge.mjs` runs both copies in Node. Every case is compared on four lanes: Node lair.ts, Node spec.ts, hand
Rust (`hand/outfolder.rs`), and Pruv (`root.pruv`) on rs/rust and rs/llvm.

The prelude stands in for what the lines import: posix `join` / `basename` / `resolve`, a settable `process.platform`
(darwin; spec.ts linux), the constants (`CHAT_FOLDER_PARENT` 'Lair Chats', `LEGACY_CHAT_FOLDER_PARENT` 'Lair 대화',
`FOLDER_ENGINES`, `WORKTREE_FOLDER` '.lair-worktrees'), the wire texts `PROBLEM` / `missingProblem`, and a per-case fs
world for `real` (realpath), `sound` and `mkdir`. The harness runs the same host steps on the same world between the
module's verdicts.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/outfolder.rs` |
|---|---|
| `FOLDER_ENGINES.includes(engine)` | `folder_engine(code)`: 1 claude, 2 codex, 3 agy, 4 qwen, 5 opencode, 6 grok, 7 kiro; 0 = any other (host) |
| `mode === 'execute'` | `mode_execute()` = 2 (REQUEST_MODES order) |
| `createdAt.slice(0, 10)` / `sessionId.slice(0, 8)` | `utf16_cut(s, units)`: UTF-16 units counted from UTF-8 lead bytes (KD-1) |
| `outputFolderPath(root, id, createdAt)` | `output_folder_path`: one builder `Lair Outputs/<c10> <s8>`, then the copied `join` |
| `basename(a) === basename(b)` | `base_end` / `base_start` / `same_base` (byte ranges, no new strings) |
| `withinPath(a, b, true)` (posix) | `within_path`: copied `resolve_abs` + copied `form::within_key` (platform Other); absolute only (KD-2), no NFC (KD-3) |
| `overlaps` | `overlaps` |
| `saveRootScope(settings, path)` | `save_root_scope(output_root, worktree_root, path)` -> 0 none / 1 output / 2 worktree, `scope_path(code, ..)` the scope text |
| `applies(input)` | `applies(off, workspace, mode, engine, temporary, terminal, assistant, participant)` |
| `inChatFolders` | `in_chat_folders` |
| `prepareOutputFolder(input)` | staged verdicts GO 0 / SKIP 1 / PROBLEM 2 / MISSING 3 / PATH 4 / ASK 5: `root_verdict` (chat folders, project = root -> ASK the host's `isChatFolderRoot`), `keep_previous`, `prepare_verdict(stage, ..)` (STAGE_CHAT_ROOT 0, STAGE_BASE 1, STAGE_PARENT 2, STAGE_FOLDER 3, other = the catch -> PROBLEM), `overlap_verdict` (data -> PROBLEM; project / origin / extras -> SKIP; keep -> PATH). The host does realpath / sound / mkdir between stages, reads the previous folder by `previous_output_index`, takes `base = outputRoot ?? root` and the parent as `scope_path(1, base, '')`, and keeps the texts |
| `runFoldersOf(execution)` | `run_folders_some` (flag entry, LG-11) + `run_folders` |
| `delegationBase(session, target)` | `delegation_base_own(previous, id, createdAt, target)`; the host picks the previous folder or the project path |
| `previousOutputFolder(session)` | `previous_output_index(folders)` over the turns' outputFolder texts ('' = none) |

Copied unchanged (cited, private fns included):
- `form.pruv` / `hand/form.rs` from `bench/l3/pathcmp/` (`within_key`, `same_path`, `PathPlatform`).
- `is_sep`, `seg_end`, `is_dotdot`, `norm_spans`, `push_spans`, `resolve_abs`, `normalize`, `join` from
  `bench/l3/paths/root.pruv` (lines 10-31, 77-200) and `bench/l3/paths/hand/paths.rs`.

`withinPath` itself is not on main as one fn (pathcmp left it out: `resolve` reads the cwd); here it is composed from
the two copied pieces for absolute paths. `within_path` treats a path over 4,000,000 bytes as outside (`MAX_KEY`, the
copied `normalize` bound) in both hand and Pruv.

## Classification of the TS behaviour (each row is pinned by spec.ts cases)

| # | Behaviour | Class | Port |
|---|---|---|---|
| KD-1 | `slice(0, 10)` / `slice(0, 8)` count UTF-16 units; a cut inside a 4-byte char keeps a lone high surrogate (written as U+FFFD) | accident (ids and ISO stamps are ASCII) | the split char is left out; spec.ts cuts with `cut16` (drops a trailing high surrogate) |
| KD-2 | `withinPath` resolves a relative path against `process.cwd()` | accident for this module (all its paths are absolute) | a relative path is outside; spec.ts returns false for a non-absolute root or path |
| KD-3 | darwin `comparePaths` / `comparableForm` compare in NFC | intent (darwin), LG-19 | no NFC (byte compare); spec.ts runs as linux. Same as pathcmp KD-2 |
| KD-4 | `outputRoot ?? root`: a set but empty `outputRoot` is the base, and its missing message falls back to PROBLEM | intent (as written) | same: the host passes `has_output_root`, `prepare_verdict` gives PROBLEM for '' |
| KD-5 | `previous && ...`, `folder ?`, `projectOrigin ?`: '' is the same as absent | intent | '' = absent everywhere |
| KD-6 | `sound(previous)` runs only after the basename check | intent (no fs call for another folder) | `keep_previous(previous, expected, sound)`; the host may check sound only after a true answer with `sound = true` |

## Contracts (pinned so that they cannot hold for an always-empty result)

- `folder_engine`: `result == (code >= 1 && code <= 7)`; `mode_execute`: `result == 2`; `applies`: exact.
- `utf16_cut`: `0 <= result <= len(s)`, and `units >= 2 * len(s) ==> result == len(s)`.
- `within_path`: a non-absolute root or path `==> !result`.
- `save_root_scope`: `0..2`; 1 or 2 only with that root set and an absolute path. `scope_path`: '' for codes other than 1 / 2.
- `root_verdict`: GO / SKIP / ASK, ASK only when the answer is not given.
- `keep_previous`: `result ==> sound && len(previous) > 0`.
- `prepare_verdict`: every stage's result as implications (exact).
- `overlap_verdict`: GO / SKIP / PROBLEM / PATH, `PATH ==> keep`, `GO ==> !keep`.
- `run_folders_some`: exact; `run_folders`: exact length (+1 when output is set).
- `delegation_base_own`: `result ==> previous and target absolute`.
- `previous_output_index`: `-1 <= result < len`, an empty list `==> -1`.

## Pruv shape

Builders use `s = string_push_str(move s, t)` and `out = vec_push::<String>(move out, x)` after `vec_reserve`;
`subview` (guarded by `is_char_boundary`) and `vec_get` results are only passed as direct call args. The hand Rust has
the same fns in the same order; `run.py` checks this ("structure").

## Results

Mac, 2026-12-05, seed 1, `--random 3000`:
- structure: 30 fns in root.pruv and in the hand, same names in the same order.
- cases: 6,143 (A applies 314, O outputFolderPath 205, I withinPath 1,225, S saveRootScope 480, R runFoldersOf 12,
  V previousOutputFolder 157, D delegationBase 750, P prepareOutputFolder 3,000 on an fs world). 0 unexplained
  differences for hand and Pruv on rs/rust and rs/llvm. lair.ts != spec.ts on 134 cases (O 41 KD-1; I 80, S 4, D 9
  KD-2 / KD-3). P outcomes: skip 1,859, problem 815, path 315, missing 11.
- mutants 7/7 killed: `engine_range` and `base_missing_as_problem` rejected by ensures, `utf16_pair_one_unit` by a loop
  invariant; `base_end_no_trim` (79 cases), `chat_parent_text` (123), `origin_check_off` (72), `prev_index_first` (195)
  detected by cases.
- perf: smoke, loaded (Mac 1-min load about 24-38, 5 rounds), Pruv / hand. rs/rust: output_folder_path L 100,000
  0.99x, prepare_verdict L 100,000 1.03x, previous_output_index M 1,000 / L 10,000 sessions x 200 turns 1.02x / 0.94x,
  delegation_base_own L 100,000 0.99x. rs/llvm: 1.08x, 1.00x, 1.42x / 0.98x, 1.23x. All under 1.5x: smoke only,
  counted in REMEAS-n.

## How to run

```
python3 bench/l3/outfolder/run.py                    # structure + cases + mutants + perf smoke
python3 bench/l3/outfolder/run.py --only cases       # Node judge vs hand vs Pruv on rs/rust and rs/llvm
python3 bench/l3/outfolder/run.py --only mutants
python3 bench/l3/outfolder/run.py --only perf        # smoke, loaded (cells fixed in harness.rs)
python3 bench/l3/outfolder/run.py --lair-copy <dir>  # a directory holding src/backend/{output-folder,path-compare}.ts
python3 bench/l3/outfolder/run.py --hand-only --only cases   # dev: judge the hand alone
bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/outfolder/run.py --only cases'   # PC Linux lane
```

## Perf (PC Linux, REMEAS-3, K=5)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.0-1.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | output_folder_path 100000 | 1.019 (1.009-1.058) | over hand in every run |
| rs/rust | prepare_verdict 100000 | 1.039 (0.996-1.152) | noise band (over median) |
| rs/rust | previous_output_index 1000 | 1.001 (0.997-1.046) | noise band (over median) |
| rs/rust | previous_output_index 10000 | 0.983 (0.894-1.052) | noise band (under median) |
| rs/rust | delegation_base_own 100000 | 1.018 (0.973-1.082) | noise band (over median) |
| rs/llvm | output_folder_path 100000 | 1.056 (1.043-1.076) | over hand in every run |
| rs/llvm | prepare_verdict 100000 | 0.973 (0.946-1.007) | noise band (under median) |
| rs/llvm | previous_output_index 1000 | 1.566 (1.294-1.959) | over hand in every run |
| rs/llvm | previous_output_index 10000 | 1.176 (1.133-1.220) | over hand in every run |
| rs/llvm | delegation_base_own 100000 | 1.133 (1.123-1.229) | over hand in every run |
