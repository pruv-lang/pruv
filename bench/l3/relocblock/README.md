# LMAP-TU / LMAP-ZT — relocate scope back part + job record (Lair `project-relocate/scope.ts`, `job.ts`)

Lair commit `dc75b4738`. From `src/backend/project-relocate/scope.ts`: `BUSY_STAGES`, `liveWorktree`, `relocateBlocks`,
`unmanagedWorktrees`, `gitTopLevel`, `planIdOf` (its JSON text). From `src/backend/project-relocate/job.ts`: `readShape`,
`recoveryAction`, `renameRecoveryAction`, `rollbackArchives` (the per-move step). `path-compare.ts` is read as it is at that
commit. The path prefix of `root.pruv` / `hand/relocblock.rs` (`is_sep` … `within_path`, `map_path`) is `bench/l3/relocrows`'
Rust-shape map_path (ZJ, fbcad28b; `Vec<Span>`, usize, u8), copied as is; `json_string` is `bench/l3/riskgate`'s.

## Entries (`hand/relocblock.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `pr_folders(from, to, git_roots, &[WtB], git_tops)` | the `prFolders` list of `relocateBlocks` (samePath dedup of from, to, Git roots, live inside worktree dirs, Git tops) | `Vec<String>` |
| `relocate_blocks(&ScopeIn, scope_sessions, &[SessB], &[WtB], &[WtSess], git_roots, git_tops, &[PrFlag])` | `relocateBlocks` after the host evaluated every `deps` closure per row (running, busy reason, foreign owner, held, PR flags per folder) | `Vec<Block>`: code (`Code` enum), session ids sorted without duplicates, first path; blocks in first-add order |
| `unmanaged(roots, &[GitOut], known)` | `unmanagedWorktrees` after the host ran `git worktree list --porcelain` per root | `Unman`: found `(root index, path)` sorted by path, unknown root indices sorted by text |
| `top_level(ok, out)` | `gitTopLevel` after the run | `Option<String>` |
| `plan_text(from, to, ids, Counts, &[PlanFound], unknown, has_rename, from_name, to_name)` | `planIdOf` up to `JSON.stringify` | the JSON text (the host hashes it) |
| `read_shape(&JobIn, &[ArchIn])` | `readShape` after the host's `JSON.parse` (`JVal` per field) | `Option<JobStage>` |
| `recovery_action(db_path, to)` / `rename_recovery(stage, db_path, to, from_exists, to_exists)` | `recoveryAction` / `renameRecoveryAction` | `Recover` enum |
| `archive_step(to_exists, from_exists)` | one move of `rollbackArchives` | `ArchStep` (`Skip` / `Occupied` / `Rename`) |

Not ported (host): every `deps` closure and Set (`sessionBusyReason`, `active`, `adminHeld`, …), `runGit`, `createHash`,
`readFileSync` / `JSON.parse` / `renameSync` / `existsSync`, the `RelocateJob` object building, message strings.
`samePath` on linux is byte equality, so the port compares texts. Sorting goes through `IdKey { id, index }` rows and `str_cmp`
in hand and Pruv alike (`vec_sort_by` takes a capture-less comparator, GAPFIX5-C1). A record cannot carry two payload-enum kinds
(LMAPPLAN99-G1), so the parsed job fields all use the one `JVal` enum. `Vec<Option<String>>` is not an entry shape, so an absent
rename name travels as `has_rename` + two texts. Hand Rust walks bytes as `u8` / `usize` (LMAPHE-S1).

The brief's "stage list 11" is the Lair 6 (`started renamed archive linking links db`).

## Known differences

* KD-1 — a relative or empty path: TS resolves it against the working directory, the port (and the spec variant) say "not inside".
* KD-2 — ordering: `unmanagedWorktrees` sorts by ICU `localeCompare`, and `[...].sort()` compares UTF-16 code units; the port
  compares UTF-8 bytes. They agree for lowercase `a-z0-9/` paths and for BMP text in `sort()`; they differ for mixed case,
  punctuation and astral characters. Judged: unmanaged cases with other characters are KD-2 (spec = byte order).
* KD-3 — `gitTopLevel` trims ASCII whitespace; JS `trim()` also strips U+00A0, U+2003, U+3000, U+FEFF, U+2028 … .
* KD-4 — `plan_text` returns `""` when a text is over 1 MiB or the result over 1e9 bytes (the bounds of the verified push helpers).

The judge runs each case through the TS blocks and a spec variant (absolute-only `withinPath`, byte-order sort, ASCII trim,
`""` over 1 MiB). A difference is a KD only if the case is flagged for it, anything else is UNEXPLAINED and fails the run.
The judge runs as linux with cwd `/`.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/{project-relocate/scope.ts,project-relocate/job.ts,path-compare.ts}` at the pin; the copy is
never committed). `run.py` cuts the 13 judged blocks out of `scope.ts` and `job.ts` by line number, checks each block's
sha256 (and the three whole files'), replaces planIdOf's hashing line (asserted by line number and sha256) with a `return` of
the text, and runs them under a preamble standing in for the imports.

## Structure

`run.py --only structure` compares every function (name, parameter names, order) and every type (fields / variants, order) of
`hand/relocblock.rs` and `root.pruv`: 0 differences, after these language-forced ones (LMAPTU-G4) are set aside:
`push_c` / `push_s` / `push_u` (Pruv's bounded push helpers; hand pushes plainly) and the `inout bad` parameter they need on
`push_count` / `join_pair`. `push_spans`' first parameter is `base` in the copied Pruv block and `out` in hand. Sort
comparators return `i64` in Pruv (SPEC R-6z2-5) and `Ordering` in hand.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9]
```

Smoke cells: `relocate_blocks` M (200 sessions, 100 worktrees, 300 worktree-session rows, 4 Git tops) / L (2000 / 1000 / 3000),
`pr_folders` M, `unmanaged` M (10 roots × 50 worktrees), `plan_text` M (500 ids, 100 found), `read_shape` M (200 archive rows),
`rename_recovery` (tiny); allocation count and peak heap come from a counting allocator in `harness.rs`.
