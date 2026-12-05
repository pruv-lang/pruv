# LMAP-FF: Lair `transfer/skills.ts` (skill package checks and plan) in Pruv

This is a port of the decision half of Lair `src/backend/transfer/skills.ts` at commit **efbc399e** (src/ is the same
as 67a8cfa4 and 5ee126a9), in the LMAP-O judge form. `run.py` takes the exact Lair lines, from
`git show efbc399e:...` in /Users/spica4345/Projects/lair or from `--lair-copy <dir>`:

- skills.ts 39-47: `SECRET_FILE` .. `secretFile`
- skills.ts 51-58: `skillContentHash`
- skills.ts 224-256: `validateSkills` and its doc line
- skills.ts 269-331: `occupied` .. `planSkills`
- folder.ts 169-172: `entryPathValid`

It checks each piece's sha256 and puts the pieces after a host prelude in `work/lair/lair.ts`. It then makes
`spec.ts`, which is lair.ts plus the port's rules (the KD rows).

`judge.mjs` loads both copies in Node. Each case is compared on four lanes: Node lair.ts, Node spec.ts, hand Rust
(`hand/xferskills.rs`), and Pruv (`root.pruv`) on rs/rust and rs/llvm.

The prelude stands in for what the lines import:

- `createHash`: its "digest" is the joined text, because sha256 is host.
- The schema bounds, and `plainFileName` (schema.ts, unchanged).
- `destForEnginePath`.
- A per-case world for `lstatSync`, `lstat` and `folderHash`. A path is occupied when it is a key; it carries a dir
  flag, an mtime and a folder hash.

`judge.mjs` adds a registry: a list function, or none. Its scopes can throw, and it has the Claude account homes.
`harness.rs` runs the same host steps on the same world around the module's verdicts:

- the joins per location code;
- occupied paths;
- registry answers;
- `plainFileName`;
- the content-hash compare.

run.py passes the NFC and NFKD texts from Python.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/xferskills.rs` |
|---|---|
| `entryPathValid` (folder.ts 169) | `entry_path_valid`, copied unchanged from bench/l3/xfernames (root.pruv lines 6-39, hand lines 8-31) and cited there |
| `SECRET_FILE`, `ENGINE_HOME_DIR`, `AUTH_NAME`, `secretFile` (39-47) | `lower`, `eq_fold`, `has_fold`, `has_line_end`, `secret_name`, `engine_home`, `secret_file(rel)`: ASCII-folded byte checks per path segment. A name holding a line end never matches (`.` has no `s` flag). No `u` flag, so no non-ASCII fold maps to ASCII; exact. |
| `skillContentHash` sort (54) | `utf16_less` (a byte compare loop in UTF-16 unit order, LMAPDR-G1), `sort_order` (a stable merge sort of indices), `hash_order(paths)` |
| `skillContentHash` lines (55) | `append`, `hash_text(kinds, paths, bytes, shas)` builds the joined text in `hash_order`. The host takes the sha256. |
| `new Map(blobs)` / `sha.get` (62, 227) | `find_last`, `blob_index(names, blob_names)`: index of the last blob of a name, -1 for none or `''` |
| `validateSkills` (224-256) | `alnum`, `skill_folder_name`, `utf16_len`, `fold_ascii`, `has_prefix`, `parent_bad`, `skill_problem`, `skills_problem(...)`: 0 or a problem code 1..13. TS throws one error, so the judge sees ok / bad. Records are per-field columns (skill index per entry), and `hash_ok[s]` is the host's content-hash answer. |
| `locations` (272) | `location_kinds(engines, project, n_accounts)`: a code per place (1 project-claude, 2 project-codex, 3 claude home, 4 codex home, 5+k account k). The host joins the paths and answers `occupied`. |
| `registeredName` (279) | `name_queries(has_list, project, n_projects)`: (scope, includeGlobal) pairs. The host answers each one (a throw is false). `registered(answers)` returns true if any answer is true. |
| `copySkillFolderName` (289) | `safe_computer` (host NFKD text; one byte pass, trims, the 32 clip), `is_taken`, `copy_folder_name(folder, computer, taken, reserved)` |
| `planSkills` (299-331) | `project_of`, `skill_title`, `skill_bytes`, `plan_states(...)` (0 new, 1 identical, 2 same-name, 3 blocked no-engine, 4 blocked bad-name), `owned`, `plan_names(folders, states, computer, taken_skill, taken_names)` (reserved = folded folder names plus each copy) |

The host keeps these (brief):

- `fileSha`, `folderHash`, `skillName`, `collectSkills`, `listSkillCandidates`, `applySkills`;
- `lstatSync` / `occupied`, `destForEnginePath`, `claudeConfigDir`, `homedir`;
- the engine and registry answers, sha256, `plainFileName`;
- NFC / NFKD (LG-19).

Structure: root.pruv and the hand have the same 35 fns in the same order (`run.py` checks it). The helpers `append` and
`owned` exist in both because a `Vec<String>` element can only be a direct fn argument (LMAPFA-G1). Entries take
per-field parameters (LMAPAM-P1). Constants are private (LMAPAL-G2). Dedup by folded path is proved by cases and
mutants, not by contracts (LMAPDT-G2).

## Known differences (KD rows; spec.ts is the judge)

| row | TS | port (spec.ts edit) | class | cases (seed 1) |
|---|---|---|---|---|
| KD-1 | `entry.path.normalize('NFC').toLowerCase()` folds every case pair (`É`/`é`, `Σ`/`σ` collide) | the host NFC text (LG-19), ASCII A-Z folded only: `.replace(/[A-Z]/g, ...)` | accident (port keeps one fold for bytes; full Unicode case tables are host text, LG-19) | 9 S |
| KD-2 | `validateSkills` relies on the transfer schema run before it (`SKILLS_MAX` 64, `SKILL_FOLDER_NAME`, `SKILL_ENTRIES_MAX` 100,000 for entries and excluded, path 1..4096 UTF-16 units) | `validateSkills` checks those bounds itself (code 11 / 12). Boundaries 64/65, 100,000/100,001, 4096/4097 units (emoji pairs counted from UTF-8) are cases. | intent (same answer on schema-valid input) | 65 S |
| KD-3 | `entries.reduce(sum + bytes)` is a double: past 2^53 it rounds | each value and the sum saturate at +-2^53 | bug (rounded size) | 99 P |

Not KD rows (exact):

- the `i` flags (no `u` flag);
- UTF-16 sort order (the byte loop);
- the 32-unit computer clip (the text is ASCII after the replace);
- the 128-unit folder clip (schema folder names are ASCII).

TS `throw` vs code order is not observable.

## Run

```
cd bench/l3
python3 xferskills/run.py                    # cases + mutants + perf smoke
python3 xferskills/run.py --only cases       # 5213 cases (seed 1, --random 3000), rs/rust and rs/llvm
python3 xferskills/run.py --only mutants     # 9 mutants of root.pruv on rs/rust
python3 xferskills/run.py --only perf        # smoke: skills_problem L, hash_order M, secret_file L
python3 xferskills/run.py --lair-copy DIR    # DIR holds src/backend/transfer/{skills,folder}.ts at efbc399e
bash work/gate/linuxrun.sh -C <worktree> -- 'cd bench/l3 && python3 xferskills/run.py --only cases --lair-copy <dir in tree>'
```

The PC lane has no Lair checkout. Put an untracked copy of the two files inside the worktree, pass `--lair-copy`, and
remove the copy after.

Case kinds:

- **F**: `secretFile` on names, engine-home dirs, line ends and non-ASCII folds.
- **H**: `skillContentHash` order and blob lookup, including last-wins duplicate blob names.
- **S**: `validateSkills` on boundaries plus random valid batches with one or two breaks.
- **P**: `planSkills` on random worlds, plus the copy-loop end: `-2`..`-k` taken, past `-99` the name stays `-99`.

Work files go to `xferskills/work/` (not committed).

## Perf (PC Linux, REMEAS-5, K=5)

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 1.3-1.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | skills_problem 100 | 0.952 (0.944-0.959) | at or under hand |
| rs/rust | hash_order 10000 | 0.967 (0.942-0.980) | at or under hand |
| rs/rust | secret_file 100000 | 0.909 (0.882-0.927) | at or under hand |
| rs/llvm | skills_problem 100 | 1.005 (0.995-1.011) | noise band (over median) |
| rs/llvm | hash_order 10000 | 0.941 (0.811-0.974) | at or under hand |
| rs/llvm | secret_file 100000 | 0.863 (0.851-0.878) | at or under hand |
