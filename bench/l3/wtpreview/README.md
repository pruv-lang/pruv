# LMAP-UE — worktree git parses, merge preview and clean preview (Lair `backend/worktrees.ts`)

Lair commit `5144fa1c7`. From `src/backend/worktrees.ts`: `gitReason`, the `-z` / `--short` status parses (`statusEntries`,
`conflictFiles`, `statusSummary`, the `unresolved` test), `plannedPaths`, `overwriteRisks`, `aheadBehind`, `remoteLost`,
`autoDeletable`, the counting loop of `cleanPreview` (`LOSE_NAMES` = 10) and the problem list / message of `mergePreview`
(`sourceCheck`). `run.py` pins the sha256 of the extracted functions (`SLICES_SHA`).

## Entries (`hand/wtpreview.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `git_reason(timed_out, err, out)` | `gitReason` | `String` (last 3 lines, white space collapsed, 300 UTF-16 units) |
| `split_z(out)` | `out.split('\0').filter(Boolean)` | `Vec<String>` (`conflictFiles`, the diff names) |
| `status_entries(out)` | `statusEntries` | `Vec<StatusEntry { code, path }>` |
| `unresolved(merging, &[StatusEntry])` | `unresolved` after the `MERGE_HEAD` probe | `bool` |
| `status_summary(out)` | `statusSummary` | first 30 non-empty lines |
| `planned_paths(names, dirty_out, include_dirty)` | `plannedPaths` | first-seen set of the names and the dirty paths |
| `overwrite_risks(&[String])` | `overwriteRisks` | the sorted union of the `ls-files` outputs (the host runs the 100-path chunks) |
| `ahead_behind(code, out)` | `aheadBehind` | `AB { ok, ahead, behind }` |
| `remote_lost(&[Remote])` | `remoteLost` (the host answers `hasCommit` / `isAncestor` / `rev-list --count`) | `Best { found, count, at }` |
| `auto_deletable(has_oid, is_base, merged_eq, &[RemoteHit])` | `autoDeletable` | `bool` |
| `clean_counts(&[CleanEntry], links, unmerged, cap)` | the loop of `cleanPreview` | `CleanOut { unmerged, tracked, untracked, ignored, nested, lose, names }` |
| `preview_gate(base, base_exists, dir_exists, head_ok)` | the four early errors of `mergePreview` | `Gate` |
| `merge_problems(...)` | the problem list and the message of `mergePreview` | `MergeOut { problems: Vec<ProblemRow>, message }` |

Not ported (host): every `gitRun` call and its result, `lstat` / `sameAsSource` (the host passes `nested_git` / `same`), the
`.git` probes, `baseChanges`, `toLocaleString`-style texts and the Korean notices other than the merge message and the two
`gitReason` sentences, the wire keys (the host maps `Problem` / `LoseKind` / `Gate` to them), `incomingPaths`, `undoSource`,
`squashLanded`. The host passes `has_src` = `symbolic-ref` succeeded with a non-empty branch.
`clean_counts` keeps the nested paths in a `Vec` and searches it linearly (no `HashSet<String>` in Pruv): recorded in GAPS.

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1).

## Known differences

* KD-1 — `trim()`, `\s+`: JS uses the Unicode white space set (U+00A0, U+3000, U+FEFF, U+2003, U+2028 …); the port and the spec
  variant use ASCII white space (9..13, 32): `gitReason` (trim, collapse), `aheadBehind` (split), the commit subject `trim()`.
* KD-2 — `Number(token)` accepts `-1`, `+1`, `1e3`, `0x10`, `1.5` …; the port reads 1..15 plain digits only (anything else is an
  error). `.sort()` orders by UTF-16 units; the port by bytes (code points): they differ only for an astral character against
  U+E000..U+FFFF (`overwrite_risks`, the nested paths).
* KD-3 — `slice(0, 300)` / `slice(0, 200)` may cut a surrogate pair (a lone surrogate, shown as U+FFFD); the port stops before
  the pair.
* KD-4 — bounds: numbers are 1..15 digits (JS keeps 16..17 digits inexactly); a count reaches `2^53 - 1`; `git_reason` texts and
  the branch are at most 1 MiB, other texts and lists at 2^40 (a longer input is cut by the host, never reached by a real run).
* KD-5 — `status_entries` keeps an item only when its first three bytes are ASCII (git writes `XY ` there); JS keeps any item of
  4 UTF-16 units and cuts a lone surrogate.

## Checks

`python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR]` — `--lair-copy DIR` holds `src/backend/worktrees.ts` at
the pinned commit (lanes without the Lair repo); the repo never stores it. `judge.mjs` runs Node over the exact Lair functions
(`work/lair/wt_ts.ts` = the functions copied by name behind a fake git `W.run`; `wt_spec.ts` = the same with the KD-1..3 spec
changes, so a ts / spec difference outside a labelled case fails the run). Cells: `T S U Z Y L O A R D N M` (hex-text lines).
