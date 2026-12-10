# LMAP-TZ / LMAP-ZS — relocate commit decisions (Lair `project-relocate/commit.ts`)

Lair commit `dc75b4738` (LMAP-ZS moved the pin from 5144fa1c7; the four files are byte-identical, so no output changed). From
`src/backend/project-relocate/commit.ts` (the decisions of `createRelocateCommit`): the inside filter and
admin hold list, the settings-key conflict, the first archive pick, the archive merge after quiesce, the repo groups for the
repair, the repair output cut, the session id union, the session folder filter, the rule-target remap, `mapWorktree`, the
`abandonRename` / `abandon` failure tables and the `recoverRename` / `recover` steps and notices. `liveWorktree` is read from
`scope.ts`, `createPathMap` from `map.ts` and `withinPath` / `samePath` from `path-compare.ts`, all at that commit. The path
prefix of `root.pruv` / `hand/relocommit.rs` (`is_sep` … `within_path`, with `Span` and `map_path`) is `bench/l3/relocrows`'
Rust-shape copy (ZJ, fbcad28b: `Vec<Span>`, usize positions, u8 bytes), copied as is; `MAX_TEXT` / `within` are
`bench/l3/relocblock`'s.

`run.py --only structure` compares every fn and type of the two files in order: 56 / 56, 0 differences. Ten Pruv helpers
(`PRUV_ONLY` in run.py) stand for a std method or closure the hand Rust writes inline.

## Entries (`hand/relocommit.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `inside_records(from, to, &[WtRec])` | `inside` filter of `commitRelocate` + the `holdAdmin` list | `Inside { records (indices), hold (texts) }` |
| `map_worktrees(from, to, &[WtRec], picked)` | `mapWorktree` over the picked records | `Vec<WtMapped>` |
| `settings_conflict(from, to, keys)` | the worktree settings key check | `bool` |
| `first_archives(&[Move])` / `merge_archives(job_from, &[Move])` | the first archive pick / the merge after quiesce | `Option<Vec<usize>>` (None = conflict) |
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
instead of copies. The archive picks return `Option<Vec<usize>>` (R-6f-23, GAPFIX-11; was a `Picked { conflict, keep }` record).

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
at the pin; the copy is never committed). `run.py` cuts the blocks out of `commit.ts` and `scope.ts` by line number, checks
each block's sha256 (and the whole-file sha256 of `map.ts` and `path-compare.ts`) and wraps each in a function with fake
deps. LMAP-ZS: 2408 cases = the 1729 of LMAP-TZ + 679 fixed ones (control characters, `"`, `\`, U+2028, U+2029, U+FEFF
around every text input, empty lists, a relative `to` that keeps `..`), 0 unexplained differences on both back ends;
35/35 mutants killed.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9] [--random 1500] [--seed 1]
```

Smoke cells: `inside` / `map` / `groups` / `union` M (100 records) and L (1000), `settings` / `rules` M (200 keys), `folders`
M (500), `first` M (500 moves), `merge` M, `out` M, `abandon_rename`, `recover_notice`; allocation count and peak heap come from
a counting allocator in `harness.rs`.

LMAP-ZS smoke (PC Linux, median of 9, tree b12928e5 + LMAP-ZS; every cell over 1.0x is GAPS LMAPZS-P1..P31): the largest
cells are `union` L (rs/rust time 1.75x; rs/llvm time 2.29x, peak heap 3.33x), because ids inside records cannot be
borrowed set keys and are copied first, and the rs/llvm `map` peak heap (1.64x / 1.68x).
