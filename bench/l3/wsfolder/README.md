# LMAP-EP — workspace folder decisions (Lair `workspace.ts`)

Lair commit `5ee126a9`, file `src/backend/workspace.ts` lines 11–281 (the decision half). `form.pruv` and
`hand/form.rs` are copied unchanged from `bench/l3/pathcmp` (LMAP pathcmp, Lair `path-compare.ts`, which is
byte-identical at 5ee126a9 and 657ef63e); this folder never edits them.

| Piece | Lair file:line | Here |
|---|---|---|
| `within` | `src/backend/workspace.ts:12` | `pub fn within` (host passes both `insideKey` values, `''` for null) |
| `problemOf` | `:38` | `fn problem_of_err` (host errno code → problem) |
| `directory` | `:55` | `fn directory` (+ `pub fn is_absolute`, node:path `isAbsolute` as a byte check) |
| `validateWorkspace` | `:65` | `pub fn workspace_code` |
| `rootFixed` + `sessionPathWithin` | `:80`, `:90` | `pub fn session_path_code` (root band 21..26) |
| `pathWithinProject` / `delegationFolder` / `folderWithin` | `:117`, `:125`, `:129` | `pub fn folder_within_code` (mine / delegation only picks the lock key) |
| `outsideProblem` | `:147` | `pub fn outside_problem` |
| `validateOutsideProject` | `:156` | `pub fn outside_code` |
| `checkFolderRoot` | `:166` | `pub fn folder_root_code` (+ `fn volume_path`, `fn lower`) |
| `realFolderName` | `:207` | `pub fn real_folder_name` (+ `fn dropped`, `fn filtered`, `fn reserved_prefix`) |
| `createRealFolder` (name loop) | `:220` | `pub fn next_folder_name(flags)` + `pub fn candidate_name(base, number)` |
| `sessionFolderProblem` | `:256` | `pub fn session_problem` |
| `folderLockReason` / `folderLock` (key choice) | `:261`, `:268` | `pub fn lock_key(code, mine, no_workspace)` |

Host side (not ported): the fs calls (`canonicalPath`, `statSync`, `hasLinkPieceSync`, `mkdirSync`, `lstatSync`,
`realpathSync`, `os.homedir`), `parse` / `join` / `basename` / `insideKey`, broad-scope (`inside`, `checkBroad`,
`systemFolderOf`, `resolved`; LMAP-EQ ports it), `sensitiveFolderCheck`, NFC (LG-19), every message, `wire` key and
i18n text, the `where` record, `rememberFolderRoot` and the second `checkFolderRoot` / verify step of
`createRealFolder`. Pruv returns codes; `broad-scope.ts`, `rename.ts` and `requests/projects.ts` are not copied.

Files: `hand/wsfolder.rs` (hand Rust, written first), `root.pruv` (the port, same functions in the same order),
`form.pruv` + `hand/form.rs` (pathcmp, unchanged), `harness.rs` (cases + perf), `judge.mjs` (Node judge on the exact
Lair lines), `run.py` (runner), `pruv.json`.

## Verdicts

- 0 ok.
- Session folder (`folderWithin`, FolderProblem `session = true`): 1 missing, 2 not a folder (missing + `where.file`),
  3 denied, 4 other, 5 moved, 6 moved case only, 7 outside.
- Plain FolderProblem (`directory`, `validateWorkspace`, `validateOutsideProject`, `checkFolderRoot`): 11 missing, 12 not
  a folder, 13 denied, 14 other.
- App root (`rootFixed` in `sessionPathWithin`): 21..24 as 11..14, 25 rootChanged, 26 rootCaseMismatch.
- WireError: 31 folder.absoluteRequired, 32 homeNotAllowed, 33 `checkBroad` refused (the host rethrows its own error),
  34 folderRoot.absoluteRequired, 35 parentLinked, 36 linkPath, 37 tooWide, 38 systemFolder, 39 secret, 40 dataFolder.
- `next_folder_name`: 1..1000 the number the loop stops at (made or failed), 0 folderRootTooManySame.
- `lock_key`: 0 text only, 1 lock.noWorkspace, 2 caseDiffers, 3 moved, 4 notDir, 5 missing, 6 denied, 7 other, 8 outside.

## Entries

Platform 0 win32, 1 darwin, else other (pathcmp). Host errno codes: 0 none, 1 ENOENT, 2 ENOTDIR, 3 EACCES, 4 EPERM,
5 any other or no code. `err` is the errno of the first failing call of `canonicalPath` then `statSync`.

| Entry | Host passes | Returns |
|---|---|---|
| `within(root_key, cand_key, platform)` | the two `insideKey` values | bool |
| `workspace_code(path, platform, err, is_dir, is_root, canon_key, home_key)` | `is_root` = `canonical === parse(canonical).root`, keys of canonical and canonical home | 0, 11..14, 31, 32 |
| `folder_within_code(root_key, path, canonical, platform, err, is_dir, link_err, linked, canon_key)` | `linked` / `link_err` from `hasLinkPieceSync(path)` | 0..7, 31 |
| `session_path_code(root, root_canonical, root_err, root_is_dir, root_is_root, root_canon_key, home_key, root_link_err, root_linked, path, canonical, platform, err, is_dir, link_err, linked, canon_key)` | root facts then path facts | 0..7, 21..26, 31, 32 |
| `outside_code(path, platform, err, is_dir, broad_ok)` | `broad_ok` = `checkBroad` did not throw | 0, 11..14, 31, 33 |
| `folder_root_code(path, platform, err, is_dir, parent, parent_ok, parent_link_err, parent_linked, parent_canonical, path_link_err, path_linked, canonical, is_root, inside_home, system, sensitive, data_overlap)` | `parent = parse(path).dir`, `parent_ok` = parent canonical + stat a folder; `canonical` = the folder's, or `join(parentCanonical, basename)` when missing | 0, 11..14, 34..40 |
| `real_folder_name(name)` | NFC text | `String` |
| `next_folder_name(flags)` / `candidate_name(base, number)` | mkdir results of numbers 1.. (0 made, 1 EEXIST, 2 other error) | the stop number / `base` or `base-number` |
| `session_problem(code)`, `outside_problem(code)`, `lock_key(code, mine, no_workspace)` | the verdict code; `mine` = `name === SESSION_FOLDER` (where kept) | bool / key |

Contracts pin each code to its cause (`result == 0 ⇒` absolute, no error, a folder, not root / home, ...; `== 32 ⇒`
root or home inside; `== 7 ⇒` outside), the code ranges, the `volume_path` shape, the `real_folder_name` result never
empty, no dropped char and no trailing `.` / ` `, `candidate_name` = base (+ `-` digits), `next_folder_name` in 0..=1000
with every earlier flag EEXIST and `lock_key` in 0..=8.

## Intent / bug / accident

The spec column (`pc-spec.ts`) is `path-compare.ts` with the two pathcmp rows applied; `workspace.ts` itself has no
row: every other TS behaviour is kept.

| Row | TS | Port | Kind | Cases (rs/rust = rs/llvm) |
|---|---|---|---|---|
| KD-1 | `comparePaths` folds with Unicode `toLowerCase()` (`É`/`é`, `İ`) | ASCII fold (pathcmp `form.pruv`) | accident, as pathcmp KD-1 | 12 |
| KD-2 | darwin `comparePaths` / `samePath` normalize NFC both sides | bytes as given; the host passes NFC (LG-19) | gap LG-19, as pathcmp KD-2 | 8 |
| — | `realFolderName` reserved regex `/…/i` without `u` | ASCII fold | exact (no row: without `u` the `i` flag folds ASCII only here; `Kon` is checked) | 0 |
| — | `folded()` then `/^\/volumes…/` | ASCII fold on the raw canonical | exact (no non-ASCII char lowercases into `volumes` or `/`) | 0 |
| — | `checkFolderRoot` ENOENT: `!parent \|\| parent === path \|\| !parentOk` | same | intent | 0 |

## Judge

`run.py` takes lines 11–281 of `workspace.ts` at 5ee126a9 (sha256 pinned), puts a preamble in place of the imports
(lines 1–9: fake fs, `homedir`, node:path by case platform, broad-scope stubs, `wire` / `WireError`), and rewrites line 29
(the `FolderProblem` constructor with parameter properties, which Node's strip-only TypeScript refuses) to the same
fields assigned in the constructor; the line is asserted exactly first. `path-compare.ts` (sha256 pinned) is copied
three times: as written (`withinPath` / `insideKey`, and the TS column), without line 40's darwin NFC (KD-2 column) and
that plus ASCII case at line 43 (spec column). `judge.mjs` prints the harness line (the host facts, made by the same
calls the TS makes) and the three verdicts; hand and Pruv must equal the spec column.

## How to run

```
python3 bench/l3/wsfolder/run.py                    # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 5ee126a9)
python3 bench/l3/wsfolder/run.py --only cases       # or mutants / perf
python3 bench/l3/wsfolder/run.py --random 4000      # random cases on top of the edge set (default)
python3 bench/l3/wsfolder/run.py --lair-copy DIR    # DIR/src/backend/{workspace,path-compare}.ts as at 5ee126a9
```

The compiler is `PRUVC_RS` or the worktree `pruvc-rs/target/release/pruvc`; Node ≥ 22 (strip-only TypeScript).

## Results (2026-12-05, Mac, release pruvc from e57)

- Cases: 5162 (1162 edge + 4000 random, seed 1); every verdict above reached in the spec column (V 7, O 7, R 12, F 9,
  S 16, lock 9, M made / failed / tooMany). rs/rust 0 and rs/llvm 0 unexplained differences, hand and Pruv; KD-1 12,
  KD-2 8 judged by spec.
- Mutants: 28/28 killed (17 detected by cases, 11 rejected by the verifier: `ensures` 10, `invariant_preserved` 1).
  Dropping `parent == path` from `folder_root_code`'s ENOENT check is an equivalent mutant (a path equal to its
  `parse().dir` is a root; its own canonical failed, so the parent's fails too and `parent_ok` is false) and is not in
  the list.
- Structure vs hand: 0 differences (table below).

| Function | Types / ownership | Loops | Allocation |
|---|---|---|---|
| codes (`directory` .. `folder_root_code`, `lock_key`, `session_problem`, `outside_problem`) | `str` / i64 / bool in, i64 / bool out | none | none |
| `volume_path` | `str` → bool | one byte walk | none |
| `dropped`, `reserved_prefix` | code / borrowed text → bool / i64 | none | none |
| `filtered` | `str` → `String` | one `chars()` loop | one `with_capacity(len + 1)`, push, truncate |
| `real_folder_name` | `str` → `String` | none | one `filtered` (+ one more for a reserved name, or the `"folder"` literal) |
| `candidate_name` | `str`, i64 → `String` | none | one `with_capacity(len + 6)` |
| `next_folder_name` | `[i64]` → i64 | one index loop | none |

Not structure: Pruv spells ASCII case folding with a `fn lower(b)` byte helper where hand uses
`eq_ignore_ascii_case` (`volume_path`, `reserved_prefix`: the same compares on the same bytes), and `lock_key` is an
`if` chain in Pruv where hand has a `match` (same order, same values).

Perf (smoke, loaded; Mac, load average 2.8–15; median of 9 alternating rounds, ratio = Pruv / hand):

| Cell | rs/rust | rs/llvm | allocs Pruv / hand |
|---|---|---|---|
| `real_folder_name` L (100,000 names, up to 255 bytes) | 0.988 | 1.295 | 102617 / 102617 |
| `folder_within_code` L (100,000 darwin path pairs, up to 200 bytes) | 2.773 | 2.626 | 0 / 0 |
| `next_folder_name` M (1,000 calls, up to 1,000 taken) | 1.008 | 1.026 | 0 / 0 |

`real_folder_name` and `next_folder_name`: smoke only, counted in REMEAS-n. `folder_within_code` L ≥ 1.5x on both back
ends: the cause is `form.pruv`'s `eq_ignore_ascii_case`, a `fold_eq` byte loop on i64 where hand calls std
`eq_ignore_ascii_case` (1 in 16 pairs differ only by case and are compared in full). With that one function's
generated body swapped for the std call, rs/rust read 0.97 (12.5 vs 12.9 ns per call); removing the entry's length /
`requires` checks changed nothing. Hand and Pruv split at the same place on both back ends, inside the copied pathcmp
code (pathcmp `compare` read 1.20 / 1.44 there). Filed as LMAPEP-P1 (NOTES); the cell stays off the gate.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | name L n=100000 | 0.988 (0.985-0.990) | at or under hand |
| rs/rust | within L n=100000 | 1.777 (1.719-1.792) | over hand in every run |
| rs/rust | next M n=1000 | 1.012 (0.988-1.078) | noise band (over median) |
| rs/llvm | name L n=100000 | 1.166 (1.165-1.174) | over hand in every run |
| rs/llvm | within L n=100000 | 1.773 (1.712-1.809) | over hand in every run |
| rs/llvm | next M n=1000 | 1.000 (0.966-1.042) | noise band (under median) |
