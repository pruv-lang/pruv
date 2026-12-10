# LMAP-FA: Lair `project-folders.ts` (extra project folders) in Pruv

This is a port of the decision half of Lair `src/backend/project-folders.ts` at commit **67a8cfa4**, in the LMAP-O judge
form. `run.py` takes the exact Lair lines (from `git show 67a8cfa4:...` in /Users/spica4345/Projects/lair, or from
`--lair-copy <dir>`): project-folders.ts 11-133 and the path-compare.ts lines it calls (76-108 `comparableForm` ..
`withinPath`). It asserts that each piece matches once, puts them after a small host prelude in `work/lair/lair.ts`, and
makes `spec.ts` from lair.ts plus the port's rules (KD rows). `judge.mjs` loads both copies twice in Node, once with
`process.platform` darwin and once linux (the case picks one). Every case is compared on four lanes: Node lair.ts, Node
spec.ts, hand Rust (`hand/projfolders.rs`), and Pruv (`root.pruv`) on rs/rust and rs/llvm.

The prelude stands in for what the lines import: posix `basename`, `WireError` / `wire` / `wireOf`, a lazy
`sensitiveFolderCheck`, and a per-case world for `realpathSync` (base real path or a throw) and `validateOutsideProject`
(per folder: a canonical path, or a missing / FOLDER_WORDING / other error; consent only clears the `tooWide` kind).
The harness runs the same host steps on the same world around the module's verdicts.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/projfolders.rs` |
|---|---|
| `PROJECT_FOLDER_LIMIT` (shared/project.ts) | `folder_limit()` = 8 |
| `FOLDER_ENGINES.includes(engine)` (115, 124) | `folder_engine(code)`: 1..7 the engines, 0 any other (host maps the string) |
| `folded(path)` (16) | `fold_key(p, fold)`: one builder, ASCII A-Z lowered (KD-1); `fold` = platform is darwin / win32 (host) |
| `inside(root, path)` (17) | copied `within_path` over two folded keys; `overlaps` = either way |
| `isMissing(error)` (20), `FOLDER_WORDING` (25), `asFolderError` (35) | host passes a kind per folder (0 ok, 1 missing, 2..7 wording key in table order, other = plain error); `folder_error_code(kind)` -> NOT_FOUND 4 / WORDING 5..10 / RETHROW 11 |
| `canonicalFolder` (46) consent | `consent_option(inherited, broad)`: 2 inherited, 1 human (broad), 0 none; the host calls `validateOutsideProject` with it |
| `settle(base, folders)` (52) | `settle(base_real, paths, pick, fold)` -> `[OK, kept indices..]` / `[TOO_MANY]` / `[SAME_AS_BASE, i]` / `[OVERLAP, i, j]`; `settle_folders` for the validate path |
| `validateProjectFolders` (74) | `is_stored` + `validate_folders(folders, stored, kinds)` -> `[OK]` / `[TOO_MANY]` / `[code, i]`; host builds the canonical column, then `settle_folders` |
| `checkRunFolders` (91) | `run_folder_check(base_real, stored, real, kinds, fold)` -> `[OK, u, u kept.., missing..]` / `[code, i(, j)]`; MOVED 12 when `real != stored` (byte compare) |
| `pinRunFolders` (122) | `pin_applies(engine, n)`, `pin_outcome(n_missing, omit, n_kept)` (0 undefined, 1 block, 2 folders), `pin_names` binds each path as a `ref str` view (`basename(p) \|\| p`, posix) |
| `projectFoldersMissingError` (131) | `missing_text(names)` binds each name as a `ref str` view (`names.join(', ')`); the WireError, key and code stay host |

Host, not ported: `realpathSync`, `process.platform`, `sensitiveFolderCheck`, `validateOutsideProject`, the WireError
objects and texts, win32 `basename` (KD-4).

Copied unchanged (cited, private fns included):
- `form.pruv` / `hand/form.rs` as `bench/l3/outfolder/` had them at its 590e20c4 pin (there from `bench/l3/pathcmp/`;
  outfolder now holds partview's Rust-shape pair, LMAP-AAU).
- `is_sep`, `seg_end`, `is_dotdot`, `norm_spans`, `push_spans`, `resolve_abs`, `base_end`, `base_start`, `within_path`
  from the i64 version of `bench/l3/outfolder/root.pruv` (lines 26-127, 250-277, 288-302) and
  `bench/l3/outfolder/hand/outfolder.rs` at outfolder's 590e20c4 pin (re-shaped since by LMAP-AAU).

Length caps (both hand and Pruv): `within_path` treats a path over 4,000,000 bytes as outside (`MAX_KEY`, copied);
`fold_key` keeps such a key as an unfolded copy (KD-5); `missing_text` leaves out names that would take the text past
1 GiB (`MAX_TEXT`). No case reaches them.

## Classification of the TS behaviour (each row is pinned by spec.ts cases)

| # | Behaviour | Class | Port |
|---|---|---|---|
| KD-1 | `toLowerCase()` on darwin / win32 lowers every Unicode letter | accident (APFS / NTFS fold is not JS toLowerCase either) | ASCII A-Z only; spec.ts lowers `[A-Z]` |
| KD-2 | `withinPath` resolves a relative path against `process.cwd()` | accident for this module (folders are absolute) | a relative path is outside; spec.ts returns false for a non-absolute root or path |
| KD-3 | darwin `comparableForm` compares in NFC | intent (darwin), LG-19 | no NFC (byte compare); spec.ts `comparableForm` returns the path |
| KD-4 | win32 `basename` / win32 path forms | intent (win32 host) | not judged (posix only) |
| KD-5 | a key over 4,000,000 bytes | port cap | kept unfolded; outside every scope anyway (not reached by cases) |

## Contracts (pinned so that they cannot hold for an always-empty result)

- `folder_limit`: `== 8`; `folder_engine`: `result == (1 <= code <= 7)`; `pin_applies`: exact.
- `folder_error_code`: ok <=> OK, missing -> NOT_FOUND, 2..7 -> kind + 3, other -> RETHROW, never a settle code.
- `consent_option`: exact (three implications).
- `fold_key`: `len(result) == len(p)`.
- `settle`: `1 <= len <= len(pick) + 1`, head is OK / TOO_MANY / SAME_AS_BASE / OVERLAP, TOO_MANY alone, an error has
  at most 3 entries, every index is inside `paths`. `settle_folders`: the same over `canonicals`.
- `is_stored`: empty stored `==> false`.
- `validate_folders`: `len 1..2`, more than 8 folders `==> [TOO_MANY]`, a 1-entry result is OK / TOO_MANY, a 2-entry
  result is an error with an index inside `folders`.
- `run_folder_check`: `1 <= len <= len(stored) + 2`, every entry after the head `<= len(stored)`.
- `pin_outcome`: block exactly when missing and not omitted, folders only with some kept, `0..2`.
- `pin_names`: same length; `missing_text`: empty names `==> ""`.

## Pruv shape

Builders use `s = string_push_str(move s, t)` / `string_push_char` and `out = vec_push::<T>(move out, x)` after
`vec_reserve`. `pin_names` and `missing_text` bind `vec_get` results as `ref str` views.
`pin_names` checks character boundaries before passing `subview` directly to `string_from`. Results are i64 code vectors
with indices into the host's columns; no owned String is copied for a verdict. The hand Rust has the same fns in the same order; `run.py` checks this ("structure").

## Results

seed 1, `--random 3000`, 2026-12-05:
- structure: 26 fns in root.pruv and in the hand, same names in the same order.
- cases (PC Linux lane): 3,328 (N missing text 8, V validateProjectFolders 1,269, C checkRunFolders 1,023,
  P pinRunFolders 1,028; darwin and linux). 0 unexplained differences for hand and Pruv on rs/rust and rs/llvm.
  lair.ts != spec.ts (KD-1..KD-3) on 185 cases (V 85, C 59, P 41).
- mutants (PC Linux lane) 12/12 killed: `engine_range` and `wording_shift` rejected by ensures; `fold_z_left_out` (6
  cases), `dedup_off` (203), `limit_off_by_one` (130), `base_one_way` (274), `pair_one_way` (84), `stored_skip_off`
  (136), `moved_off` (51), `missing_kept_first` (25), `join_no_space` (5), `name_whole_path` (3) detected by cases.
- perf: smoke, loaded (Mac, 1-min load about 19-24, 5 rounds), Pruv / hand. rs/rust: settle_folders M 1,000 sets of 8
  1.02x, run_folder_check L 100,000 0.98x, pin_names L 100,000 1.06x. rs/llvm: 1.20x, 1.27x, 1.12x. All under 1.5x:
  smoke only, counted in REMEAS-2.

## How to run

```
python3 bench/l3/projfolders/run.py                    # structure + cases + mutants + perf smoke
python3 bench/l3/projfolders/run.py --only cases       # Node judge vs hand vs Pruv on rs/rust and rs/llvm
python3 bench/l3/projfolders/run.py --only mutants
python3 bench/l3/projfolders/run.py --only perf        # smoke, loaded (cells fixed in harness.rs)
python3 bench/l3/projfolders/run.py --lair-copy <dir>  # a directory holding src/backend/{project-folders,path-compare}.ts
python3 bench/l3/projfolders/run.py --hand-only --only cases   # dev: judge the hand alone
bash work/gate/linuxrun.sh -C <worktree> -- 'python3 bench/l3/projfolders/run.py --only cases --lair-copy <dir in tree>'
```
The PC lane has no Lair checkout: put an untracked copy of the two files inside the worktree and pass `--lair-copy`.

## Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 6.6-19.8 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | settle_folders 1000 | 1.016 (0.909-1.052) | noise band (over median) |
| rs/rust | run_folder_check 100000 | 0.993 (0.929-1.037) | noise band (under median) |
| rs/rust | pin_names 100000 | 0.932 (0.800-1.086) | noise band (under median) |
| rs/llvm | settle_folders 1000 | 1.300 (1.101-1.514) | over hand in every run |
| rs/llvm | run_folder_check 100000 | 1.376 (1.180-2.648) | over hand in every run |
| rs/llvm | pin_names 100000 | 0.991 (0.562-1.055) | noise band (under median) |

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 1.1-1.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | settle_folders 1000 | 1.014 (0.943-1.028) | noise band (over median) |
| rs/rust | run_folder_check 100000 | 1.009 (0.881-1.015) | noise band (over median) |
| rs/rust | pin_names 100000 | 0.944 (0.902-0.973) | at or under hand |
| rs/llvm | settle_folders 1000 | 1.176 (1.167-1.188) | over hand in every run |
| rs/llvm | run_folder_check 100000 | 1.193 (1.179-1.213) | over hand in every run |
| rs/llvm | pin_names 100000 | 0.999 (0.956-1.019) | noise band (under median) |
