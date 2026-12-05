# LMAP-ET — project naming and registration (Lair `project-relocate/rename.ts`, `requests/projects.ts`)

Lair commit `5ee126a9` (`5ee126a958311a31422253cae5e9825457c8e12a`). The decision half only; the host keeps NFC,
the file system, path joins, the workspace / broad-scope / canonical-path answers (sibling modules, LMAP-EP / EQ / ED /
EO), wire texts, ids, dates and every record write.

| Piece | Lair file:line | Here |
|---|---|---|
| `NAME_MAX_BYTES` | `src/backend/project-relocate/rename.ts:12` | `pub fn name_max_bytes() -> i64` (constant as fn, LMAPAL-G2) |
| `validateRenameName` | `src/backend/project-relocate/rename.ts:19` | `pub fn trim_lo`, `trim_hi` (+ `is_ws`) give the trim view; `pub fn rename_code(name, current, reserved) -> i64` (+ `is_sep`, `is_forbidden`, `fn control_width`, `fn ascii_lower`) |
| `planRenameTarget` | `src/backend/project-relocate/rename.ts:49` | `pub fn rename_target_code(name_code, real_dir, holds_workspace, holds_data, in_data, ids, id, contains, other, to_exists, broad) -> i64` |
| `projectName` | `src/backend/requests/projects.ts:38` | `pub fn name_cut(path, start, end) -> i64` + `pub fn project_name(path) -> String` (+ `name_max_units`) |
| `outsideProjectOf` | `src/backend/requests/projects.ts:49` | `pub fn outside_pick(...) -> i64` (project k, history P + k, or -1) |
| `addProject` | `src/backend/requests/projects.ts:62` | `pub fn add_code(paths: Vec<String>, path) -> i64` (1 alreadyRegistered) + `limit_ok` |
| `ensureProject` | `src/backend/requests/projects.ts:73` | `pub fn ensure_pick(paths, within, path) -> i64` (index or -1) + `limit_ok` |
| `registerProject` limit | `src/backend/requests/projects.ts:80` | `pub fn limit_ok(count, max) -> bool` |
| `removeProjectRecord` | `src/backend/requests/projects.ts:99` | `pub fn remove_plan(...) -> Vec<i64>` (+ `fn key_copy`) |

Not ported (host): `normalize('NFC')` (LG-19), `lstatSync`, `canonicalPath`, `samePath`, `inside` / `within`,
`broadKind`, `realFolderName` (all as flags or masks), `basename` / `dirname` / `join` / `isAbsolute` in rename and
outside checks, `newProject` (`randomUUID`, `Date`), `projectFolder`, `relinkedTo` / `saveProject` / `commitWorktree`,
`rescope` / `changed` / `snapshot`, `removeProject`, `dropSourceFiles`, `activeRun` promises, `stop`,
`cleanParticipantHomes`, `forgetBrowser`, the `structuredClone` / `delete` record edits and the wire texts.

Files: `hand/projname.rs` (hand Rust, written first), `root.pruv` (the port, same structure), `harness.rs` (host glue,
cases + perf), `judge.mjs` (Node judge on the exact Lair lines), `run.py` (runner), `pruv.json`.

## Entries

- `rename_code`: 0 ok, else the first failing check in TS order: 1 empty, 2 dot, 3 separator, 4 control, 5 forbidden,
  6 trailing, 7 tooLong, 8 reserved, 9 same, 10 caseOnly. The host passes NFC text and the view
  `input[trim_lo..trim_hi]`; `reserved` is `realFolderName(name) !== name` from workspace.ts.
- `rename_target_code`: the name code, else 11 notDirectory, 12 appFolder, 13 containsProject, 14 otherProject,
  15 exists, 16 broad. `real_dir` = lstat is a directory and its canonical path is the same; `holds_workspace` /
  `holds_data` = the root is `from` or under it; `in_data` = `from` is under the data folder; `contains[k]` /
  `other[k]` = some path of project k (path + folders) is `from` / `to` or under it; the self skip (`other.id ===
  project.id`) is in Pruv.
- `project_name`: posix basename (the whole path when it is empty), the first 255 UTF-16 units, controls
  (U+0000-001F, U+007F-009F, U+2028/9) as U+FFFD, `'프로젝트'` when empty. `name_cut` counts units from UTF-8 lead
  bytes (4-byte lead 2, other lead 1); a control is one unit before and after the replacement.
- `remove_plan`: `[-1]` when the project is not registered; else one flag per session (1 member, +2 unlinked when not
  temporary, +4 stopped when it runs as a person with an active run), then the people in `Set` order as refs (session
  index, or S + k for home person k). The seen set is a `HashSet<String>` with an owned key copy (LMAPDO-G1).
- `Vec<String>` elements and str-param fns cannot appear in contracts (LMAPDK-C1, LMAPEI-C2): `add_code`,
  `ensure_pick`'s path compare, the self skip and the dedup are held by cases and mutants (LMAPDT-G2).

## Intent / bug / accident

| Row | TS | Port | Kind |
|---|---|---|---|
| KD-1 | `.trim()` also strips Unicode spaces (U+00A0, U+3000, U+FEFF, U+2000.., U+2028/9 ...) | ASCII whitespace only (TAB LF VT FF CR SP); a U+2028/9 at an end becomes a control refusal. Spec judge: `replace(/^[\t\n\v\f\r ]+\|[\t\n\v\f\r ]+$/g, '')` | intent (a folder name with a leading NBSP is a real, different name; the byte walk stays one pass) |
| KD-2 | `toLowerCase()` folds every script (`É`/`é`, `Σ`/`σ`, `ß` vs `SS` lengths) | ASCII letters only. Spec judge: `s.replace(/[A-Z]/g, ...)` | intent (macOS / Windows case-insensitive matching is not JS `toLowerCase`; the check is a guard, the disk rename answers the rest) |
| KD-3 | `name.slice(0, 255)` keeps a lone high surrogate when the cut falls inside a pair | the whole char is left out. Spec judge: `cut(name, 255)` | accident (a broken char in a project name) |

Every case where `lair.ts` and `spec.ts` differ is a KD case; the port is compared with the spec there.

## How to run

```
PRUVC_RS=<pruvc> python3 bench/l3/projname/run.py                 # cases, mutants, perf (needs /Users/spica4345/Projects/lair at 5ee126a9)
PRUVC_RS=<pruvc> python3 bench/l3/projname/run.py --only cases    # or mutants / perf
python3 bench/l3/projname/run.py --random 4000                    # random cases per kind (default 20000)
python3 bench/l3/projname/run.py --lair-copy DIR                  # DIR/src/backend/... at 5ee126a9
```

The PC Linux lane has no Lair repo: use `work/gate/linuxrun.sh` with `--lair-copy`, or run on the Mac. run.py asserts
the 2 pieces (188 lines) by sha256 at 5ee126a9, writes `work/lair/lair.ts` and `spec.ts` (a stub header for the
imports + the exact lines), builds rs/rust and rs/llvm, and compares hand and Pruv against the judge.

## Results (2026-12-05, Mac)

- Cases: 110000 (`R20000 T20000 P20000 O10000 A10000 E10000 D20000`), 0 unexplained differences on rs/rust and
  rs/llvm; TS != spec: 3430 (KD-1 R2330 T153, KD-2 R664 T19, KD-3 P264).
- Mutants: 15/15 killed (7 by the verifier: 6 `ensures`, 1 `invariant_preserved`; 8 by cases).
- Structure: the same 16 pub fns in the same order as hand, the same loops and branch order.
- Perf: smoke, loaded (load average 3-28). rs/rust 0.93-1.02, rs/llvm 0.94-1.04; all below 1.5x, smoke only,
  counted in REMEAS-n.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | rename_code n=100000 | 0.997 (0.993-1.003) | noise band (under median) |
| rs/rust | project_name n=100000 | 0.883 (0.880-0.897) | at or under hand |
| rs/rust | ensure_pick n=1000 | 0.989 (0.987-1.030) | noise band (under median) |
| rs/llvm | rename_code n=100000 | 1.074 (1.056-1.078) | over hand in every run |
| rs/llvm | project_name n=100000 | 1.005 (1.001-1.018) | over hand in every run |
| rs/llvm | ensure_pick n=1000 | 1.079 (1.042-1.110) | over hand in every run |
