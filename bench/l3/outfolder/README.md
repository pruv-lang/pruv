# LMAP-EL: Lair `output-folder.ts` (output folder decisions) in Pruv

This is a port of the decision half of Lair `src/backend/output-folder.ts` at commit **dc75b4738**, in the LMAP-O judge
form (re-pinned and re-shaped by LMAP-AAU, 2026-12-10). `run.py` reads the Lair lines from `$LAIR_REPO` (default
`~/Projects/lair`) or from `--lair-copy <dir>` and checks each range by number and sha256:

| file | lines |
|---|---|
| src/backend/output-folder.ts | 12-25, 65-66, 70-79, 86-124, 134-159 |
| src/backend/path-compare.ts | 33-48 (`comparePaths` / `samePath`), 76-108 (`comparableForm` .. `withinPath`) |
| src/backend/chat-folder.ts | 13, 15 |
| src/backend/project-folders.ts | 115 |
| src/backend/worktrees.ts | 24 |
| src/shared/contracts.ts | 135 |

It puts them after a small host prelude in `work/lair/lair.ts` and makes `spec.ts` from lair.ts plus the port's rules
(KD rows). `judge.mjs` runs both copies in Node. Every case is compared on four lanes: Node lair.ts, Node spec.ts, hand
Rust (`hand/outfolder.rs`), and Pruv (`root.pruv`) on rs/rust and rs/llvm.

The prelude stands in for what the lines import: posix `join` / `basename` / `resolve`, a settable `process.platform`
(darwin; spec.ts linux), the wire texts `PROBLEM` / `missingProblem`, and a per-case fs world for `real` (realpath),
`sound` and `mkdir`. The constants are the Lair lines themselves. The harness runs the same host steps on the same
world between the module's verdicts.

## Pieces

Types: `Engine` (ENGINE_IDS order, as `bench/l3/threadslot`), `RequestMode { Research, Plan, Execute }`,
`RootScope { Output, Worktree }`, `Verdict { Go, Skip, Problem, Missing, Path, Ask }`,
`Stage { ChatRoot, Base, Parent, Folder, Caught }`, `Span` (copied).

| Lair (TS) | Pruv `root.pruv` / hand `hand/outfolder.rs` |
|---|---|
| `FOLDER_ENGINES.includes(engine)` | `folder_engine(Option<Engine>)`: false for Gemini, Copilot, Cursor and an engine the host does not know (None) |
| `createdAt.slice(0, 10)` / `sessionId.slice(0, 8)` | `utf16_cut(s, units: usize) -> usize`: UTF-16 units counted from UTF-8 lead bytes (KD-1) |
| `outputFolderPath(root, id, createdAt)` | `output_folder_path`: one builder `Lair Outputs/<c10> <s8>`, then the copied `join` |
| `basename(a) === basename(b)` | `base_end` / `base_start` / `same_base` (byte ranges, no new strings) |
| `withinPath(a, b, true)` (posix) | `within_path`: copied `resolve_abs` + copied `form::within_key` (platform Other); absolute only (KD-2), no NFC (KD-3) |
| `overlaps` | `overlaps` |
| `saveRootScope(settings, path)` | `save_root_scope(output_root, worktree_root, path) -> Option<RootScope>`, `scope_path(scope, root)` the scope text |
| `applies(input)` | `applies(off, workspace, mode, engine, temporary, terminal, assistant, participant)` |
| `inChatFolders` | `in_chat_folders` |
| `prepareOutputFolder(input)` | staged `Verdict`s: `root_verdict(.., chat_root: Option<bool>)` (chat folders; project = root and no answer -> `Ask`, the host calls `isChatFolderRoot`), `keep_previous`, `prepare_verdict(stage, ..)` (`Caught` = the catch -> `Problem`), `overlap_verdict` (data -> `Problem`; project / origin / extras -> `Skip`; keep -> `Path`). The host does realpath / sound / mkdir between stages, reads the previous folder by `previous_output_index`, takes `base = outputRoot ?? root` and the parent as `scope_path(RootScope::Output, base)`, and keeps the texts |
| `runFoldersOf(execution)` | `run_folders(folders, output) -> Option<Vec<String>>` (one entry; no execution: the host answers undefined) |
| `delegationBase(session, target)` | `delegation_base_own(previous, id, createdAt, target)`; the host picks the previous folder or the project path |
| `previousOutputFolder(session)` | `previous_output_index(folders) -> Option<usize>` over the turns' outputFolder texts ('' = none) |

Wire form of the cases (the host's job): engine numbers 1 claude, 2 codex, 3 agy, 4 qwen, 5 opencode, 6 grok,
7 kiro, 9 gemini, 10 copilot, 11 cursor, any other = unknown (None); modes 0 research, 1 plan, 2 execute, any other
= not execute. An empty optional text runs twice, as None and as `Some("")`, and both must answer the same.

Copied unchanged (cited in each file, private fns included), at main f07ff331:
- `form.pruv` / `hand/form.rs` from `bench/l3/partview/` (`within_key`, `same_path`, `PathPlatform`).
- `is_sep`, `seg_end`, `Span`, `is_dotdot`, `norm_spans`, `push_spans`, `resolve_abs`, `normalize`, `join` from
  `bench/l3/paths/root.pruv` (lines 10-31, 76-203) and `bench/l3/paths/hand/paths.rs`.

`withinPath` itself is composed here from the two copied pieces for absolute paths. `within_path` treats a path over
4,000,000 bytes as outside (`MAX_KEY`, the copied `normalize` bound) in both hand and Pruv.

## Classification of the TS behaviour (each row is pinned by spec.ts cases)

| # | Behaviour | Class | Port |
|---|---|---|---|
| KD-1 | `slice(0, 10)` / `slice(0, 8)` count UTF-16 units; a cut inside a 4-byte char keeps a lone high surrogate (written as U+FFFD) | accident (ids and ISO stamps are ASCII) | the split char is left out; spec.ts cuts with `cut16` (drops a trailing high surrogate) |
| KD-2 | `withinPath` resolves a relative path against `process.cwd()` | accident for this module (all its paths are absolute) | a relative path is outside; spec.ts returns false for a non-absolute root or path |
| KD-3 | darwin `comparePaths` / `comparableForm` compare in NFC | intent (darwin), LG-19 | no NFC (byte compare); spec.ts runs as linux. Same as pathcmp KD-2 |
| KD-4 | `outputRoot ?? root`: a set but empty `outputRoot` is the base, and its missing message falls back to PROBLEM | intent (as written) | same: `prepare_verdict` gives `Problem` for `Some("")` |
| KD-5 | `previous && ...`, `folder ?`, `projectOrigin ?`: '' is the same as absent | intent | `None` and `Some("")` answer the same |
| KD-6 | `sound(previous)` runs only after the basename check | intent (no fs call for another folder) | `keep_previous(previous, expected, sound)`; the host may check sound only after a true answer with `sound = true` |

Spec edits are anchored to Lair lines by number and sha256: KD-1 output-folder.ts:24, KD-2 path-compare.ts:106.

## Contracts (pinned so that they cannot hold for an always-empty result)

- `folder_engine`: `result ==> is_some(engine)`; `applies`: `result ==>` every condition but the engine list.
- `utf16_cut`: `result <= len(s)`, `result <= units * 3`, and `units >= 2 * len(s) ==> result == len(s)`.
- `within_path`: a non-absolute root or path `==> !result`.
- `save_root_scope`: `is_some(result) ==>` an absolute path.
- `root_verdict`: `Go` / `Skip` / `Ask`, `Ask` only when the answer is not given.
- `keep_previous`: `result ==> sound && is_some(previous)`.
- `prepare_verdict`: every stage's result as implications.
- `overlap_verdict`: `Go` / `Skip` / `Problem` / `Path`, `Path ==> keep`, `Go ==> !keep`.
- `run_folders`: a non-empty list `==> is_some(result)`.
- `delegation_base_own`: `result ==> previous set and target absolute`.
- `previous_output_index`: `some_val(result) < len`, an empty list `==> None`.

## Pruv shape

Builders use `s = string_push_str(move s, t)` and `out = vec_push::<String>(move out, x)` after `vec_reserve`;
`subview` (guarded by `is_char_boundary`) and `vec_get` results are only passed as direct call args. `run.py --only
structure` compares types and fns of both files with the hand in order, and per fn the loops, pushes and fresh strings:
0 differences. Language-forced, in the copied code: `windows_form` pushes the upper-cased drive letter in two
branches; `normalize` returns a text chosen by value from two places; `fold_eq` / `eq_ignore_ascii_case` exist only in
`form.pruv` (std in the hand).

## Results (LMAP-AAU, 2026-12-10)

Mac, seed 1, `--random 3000`:
- structure: 40 fns and 8 types, 0 differences.
- cases: 6,597 (6,143 boundary and random + 454 fixed: every U+0000-U+001F in each text field, empty and `/`-only
  roots, empty / one / all-empty lists, every engine and mode number, a 4-byte char around each cut, every verdict and
  stage). 0 unexplained differences for hand and Pruv on rs/rust and rs/llvm. lair.ts != spec.ts (KD rows) on 143.
- mutants (PC Linux) 9/9 killed: `utf16_pair_one_unit` rejected by a loop invariant, `base_missing_as_problem` and
  `caught_goes` by ensures; `engine_gemini_in` (2 cases), `engine_kiro_out` (577), `base_end_no_trim` (79),
  `chat_parent_text` (124), `origin_check_off` (73), `prev_index_first` (195) detected by cases.
- perf smoke (PC Linux WSL, one run of 9 rounds, Pruv / hand; not counted perf). The `previous_output_index 1000`
  cells run in microseconds, so their ratios are rough.

| cell | back end | time | allocs | peak heap | max RSS | gap row |
|---|---|---:|---:|---:|---:|---|
| output_folder_path 1e5 | rs/rust | 1.018 | 1.000 | 1.000 | 1.000 | LMAPAAU-P1 |
| prepare_verdict 1e5 | rs/rust | 1.472 | 1.000 | 1.000 | 1.000 | LMAPAAU-P2 |
| previous_output_index 1000 | rs/rust | 0.130 | 1.000 | 1.000 | 1.000 | |
| previous_output_index 10000 | rs/rust | 0.943 | 1.000 | 1.000 | 1.000 | |
| delegation_base_own 1e5 | rs/rust | 1.025 | 1.000 | 1.000 | 1.000 | LMAPAAU-P3 |
| output_folder_path 1e5 | rs/llvm | 1.044 | 1.021 | 1.360 | 1.000 | LMAPAAU-P4 |
| prepare_verdict 1e5 | rs/llvm | 1.484 | 1.000 | 1.000 | 1.000 | LMAPAAU-P5 |
| previous_output_index 1000 | rs/llvm | 1.393 | 1.000 | 1.000 | 1.000 | LMAPAAU-P6 |
| previous_output_index 10000 | rs/llvm | 0.964 | 1.000 | 1.000 | 1.000 | |
| delegation_base_own 1e5 | rs/llvm | 1.091 | 1.161 | 1.058 | 1.000 | LMAPAAU-P7 |

## How to run

```
python3 bench/l3/outfolder/run.py                    # structure + cases + mutants + perf smoke
python3 bench/l3/outfolder/run.py --only structure
python3 bench/l3/outfolder/run.py --only cases       # Node judge vs hand vs Pruv on rs/rust and rs/llvm
python3 bench/l3/outfolder/run.py --only mutants
python3 bench/l3/outfolder/run.py --only perf        # smoke: time, allocs, peak heap, max RSS (cells in harness.rs)
LAIR_REPO=<lair checkout> python3 bench/l3/outfolder/run.py
python3 bench/l3/outfolder/run.py --lair-copy <dir>  # a directory holding the judged files at dc75b4738
python3 bench/l3/outfolder/run.py --hand-only --only cases   # dev: judge the hand alone
```

For the PC lane, `work/gapfix14c7/prep_lair_copy.py bench/l3/outfolder` writes `bench/l3/outfolder/gapfix14c7_lair/`
(not committed); then run with `--lair-copy gapfix14c7_lair` under `work/gate/linuxrun.sh`.

## Perf before the re-shape (2026-12-05, PC Linux, REMEAS-3, K=5, pin 590e20c4)

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 1.0-1.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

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
