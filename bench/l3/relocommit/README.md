# LMAP-TZ — relocate commit decisions (Lair `project-relocate/commit.ts`)

Lair commit `5144fa1c7`. From `src/backend/project-relocate/commit.ts` (the decisions of `commitRelocate`): the inside filter and
admin hold list, the settings-key conflict, the first archive pick, the archive merge after quiesce, the repo groups for the
repair, the repair output cut, the session id union, the session folder filter, the rule-target remap, `mapWorktree`, the
`abandonRename` / `abandon` failure tables and the `recoverRename` / `recover` steps and notices. `liveWorktree` is read from
`scope.ts`, `createPathMap` from `map.ts` and `withinPath` / `samePath` from `path-compare.ts`, all at that commit. The path
prefix of `root.pruv` / `hand/relocommit.rs` (`is_sep` … `within_path`, `map_path`, `MAX_TEXT`, `within`) is
`bench/l3/relocblock`'s code, copied unchanged.

## Entries (`hand/relocommit.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `inside_records(from, to, &[WtRec])` | `inside` filter of `commitRelocate` + the `holdAdmin` list | `Inside { records (indices), hold (texts) }` |
| `map_worktrees(from, to, &[WtRec], picked)` | `mapWorktree` over the picked records | `Vec<WtMapped>` |
| `settings_conflict(from, to, keys)` | the worktree settings key check | `bool` |
| `first_archives(&[Move])` / `merge_archives(job_from, &[Move])` | the first archive pick / the merge after quiesce | `Picked { conflict, keep }` |
| `repair_groups(from, to, &[WtRec], picked, &[Unman])` | `repos` grouping + `repairRan` | `Repos { repos, repair_ran }` |
| `repair_out(out)` | `result.failed?.out.trim().slice(0, 500)` | `String` |
| `session_union(plan_ids, &[WtRec], picked)` | the `ids` set | `Vec<String>` |
| `folders_within(from, &[FolderRow])` | `folderOriginals` | `Vec<usize>` |
| `rule_targets(from, to, keys)` | the rule-target remap | `Remap { changed, keys, sources }` |
| `needs_reverse`, `abandon_rename`, `abandon_plain` | the failure tables | `bool` / `Abandon` / `PlainOut` |
| `recover_steps`, `recover_notice` | `recoverRename` / `recover` | `Steps` / `NoticeOut` |

Not ported (host): every `deps` call (`holdAdmin`, `worktreeRecords`, `vault`, `lstatSync`, `renameSync`, `rollbackArchives`,
`removeJob`, `notify`), the database, the Git repair run, message texts. A record in a `Vec` cannot be changed in place
(MAIN-RI1), so `repair_groups` builds the groups in two passes and results carry record indices (`sources`, `keep`, `records`)
instead of copies. `Option<Vec<usize>>` and a bare `Vec<usize>` result are not entry shapes (LMAPPLAN100), so results are small
records with a `Vec` field.

## Known differences

* KD-1 — a relative or empty path: TS resolves it against the working directory, the port (and the spec variant) say "outside" /
  "unchanged".
* KD-3 — `repair_out` trims ASCII whitespace only; JS `trim()` also strips U+00A0, U+2003, U+FEFF, U+2028 …
* KD-4 — a path, `from` or `to` over 1 MB (`MAX_TEXT = 1_000_000` bytes) counts as outside / unchanged (the bounds of the
  verified helpers).
* KD-5 — the 500 UTF-16 unit cut drops a character that would straddle the cut (TS keeps half a surrogate pair).
* KD-6 — two rule targets that map to the same key: the first position keeps its place and the last value wins; `sources` gives
  the winning input index. Keys are assumed absolute and not integer-like (JS object key order).

The judge runs each case through the exact commit.ts lines and a spec variant (absolute-only paths, ASCII trim, whole-character
cut, 1 MB bound). A difference is a KD only if the case is flagged for it; anything else is UNEXPLAINED and fails the run. The
judge runs as linux with cwd `/`.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/{project-relocate/commit.ts,project-relocate/scope.ts,project-relocate/map.ts,path-compare.ts}`
at the pin; the copy is never committed). `run.py` slices the blocks out of `commit.ts` and `scope.ts`, checks their sha256 and
wraps each in a function with fake deps.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 1500] [--seed 1]
```

Smoke cells: `inside` / `map` / `groups` / `union` M (100 records) and L (1000), `settings` / `rules` M (200 keys), `folders`
M (500), `first` M (500 moves), `merge` M, `out` M, `abandon_rename`, `recover_notice`; allocation count and peak heap come from
a counting allocator in `harness.rs`.
