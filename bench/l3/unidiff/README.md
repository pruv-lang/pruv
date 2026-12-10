# bench/l3/unidiff (LMAP-AO, re-ported by LMAP-ACI)

Unified diff summary. Lair takes the whole-turn diff an engine reports and summarizes it per file: path, kind (added /
deleted / renamed / modified), added and removed line counts. It follows hunk counts (`@@ -a,b +c,d @@`), so content
lines that start with `---` / `+++` are never taken as file headers. For Codex, it also maps diff paths back to the
absolute paths of the turn's patch events. This piece ports `summarizeDiff` and `withPatchPaths` of Lair
`src/backend/unified-diff.ts` at commit **dc75b4738** (the whole file, 93 lines). Hand Rust came first, then Pruv in the
same structure.

| file | what |
|---|---|
| `hand/unidiff.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, with the same fns and types in the same order |
| `judge.mjs` | Node judge: runs the Lair file (`lair.ts`) and the spec copy (`spec.ts`, see KD-1 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv, with allocation and peak-heap counters |
| `run.py` | structure check, cases, mutants, perf |

## Entries and mapping

| TS | Pruv entry | result |
|---|---|---|
| `summarizeDiff(diff, limit)` | `summarize_diff(diff: str, limit: i64)` | `Summary { changes: Vec<FileChange>, dropped: usize }` |
| `stripPrefix(value)` (private; an entry for the judge) | `strip_prefix(value: str)` | String |
| `withPatchPaths(changes, patched, isRepoRoot)` | `with_patch_paths(changes: Vec<FileChange>, patched, roots: Vec<String>)` | `Vec<FileChange>` |

- `FileChange { path: String, kind: Kind, added: usize, removed: usize }`, `Kind { Modified, Added, Deleted, Renamed }`.
- `limit` is i64 because a negative limit is a Lair input (see Accident). The `limit = 100` default has no
  counterpart: the caller passes 100.
- The closure `isRepoRoot(path)` becomes `roots`, the exact list of paths it says true for.
- `!patched.length` returns the same array in TS. The port returns a copy, which cannot be told apart at an entry.
- Entries require `len(diff) <= 2^30` (TEXT_LIMIT), `-2^30 <= limit <= 2^30`, and lists shorter than 2^30.
- Same output order as the TS `Map`. The merge is a hash map from the path to its slot (O(files)); the candidates of
  withPatchPaths are de-duplicated with a hash set; the longest-first order is a stable merge sort over indices.
  withPatchPaths still scans every candidate per path, as the TS does.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | structure | perf; --seed N --random N --rounds N --sizes M,L --mutants a,b
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/backend/unified-diff.ts at dc75b4738
```

The Lair repo is `$LAIR_REPO` (default `~/Projects/lair`). run.py asserts lines 1-93 by number and sha256, writes
`work/lair/lair.ts` (the file plus `export { stripPrefix };`) and `work/lair/spec.ts` (KD-1 by two generic token swaps,
each with its count asserted).

The cases (4185):

- **13 fixed boundary cases**: an empty diff and a lone newline; a hunk whose old count runs out while new is left, and
  the reverse; counts 0,0; limit equal to the file count, one below and its negation; the same path three times
  (modified, added, modified); withPatchPaths with no changes, no patched paths, one exact candidate, and two
  candidates where only the second is under a root.
- **44 pinned diffs**, each with limits 100, 0, 1, 2, 3, 1000, -1, -2 and -100: CRLF, header pairing, renames,
  `/dev/null`, headerless diffs, `---` / `+++` inside a hunk, odd and huge counts, `\` lines, duplicate files, and
  tab / U+2028 / NBSP / U+3000 / VT / FF / U+0085 on path lines.
- **A 150-file diff** with limits up to ±151.
- **3000 random diffs** (seed 1).
- **335 stripPrefix texts** and **426 withPatchPaths lists**.

## Results

All checks ran on main `bdbe6125` plus this change.

- Structure: 0 differences against the hand Rust (30 functions, 5 types; loops, reservations and pushes per function).
- Cases: 4185 (13 of them fixed cases) on rs/rust and rs/llvm, 0 unexplained differences; 1204 are judged by the KD-1 spec.
- Mutants: 21. 17 are detected by cases, 2 are rejected by the verifier (`ws_no_vt`, `git_one_space`), 2 are equivalent
  (`dev_null_kept`: the `/dev/null` early return is dead; `utf16_astral`: the length unit is unobservable). None survive.

Performance smoke (PC Linux, 11 alternating rounds, Pruv / hand):

| Cell | rs/rust time | rs/rust peak heap | rs/llvm time | rs/llvm peak heap | allocs (rs/llvm) |
| --- | --- | --- | --- | --- | --- |
| M (100 files, 100 KB) | 0.867 | 1.000 | 0.814 | 1.305 | 416 / 418 |
| L (5000 files, 5 MB) | 0.945 | 1.000 | 0.893 | 1.310 | 20034 / 20036 |
| L1 (100 files, 5 MB) | 0.994 | 1.000 | 0.763 | 1.305 | 416 / 418 |
| WM (100 changes) | 0.952 | 1.000 | 0.957 | 1.662 | 423 / 425 |
| WL (1000 changes) | 0.977 | 1.000 | 0.991 | 2.594 | 4033 / 4035 |

Max RSS is 1.000x in every cell. The rs/llvm peak heap comes from the runtime string map (40-byte slots, old table
live while growing): LMAPACI-P1..P5.

L became O(files) in the merge. Median per call, before (O(files^2) merge, `paths` entry) and after:

| L | hand before | hand after | Pruv before | Pruv after |
| --- | --- | --- | --- | --- |
| rs/rust | 21.47 ms | 4.42 ms | 22.28 ms | 4.18 ms |
| rs/llvm | 21.96 ms | 5.07 ms | 25.46 ms | 4.53 ms |

## Rules

**Intent (ported as is):**

- Content lines are counted until both hunk counts run out: `+` added, `-` removed, `\` neither, anything else both.
- `diff --git` starts an entry that waits for its `---` / `+++` pair. The pair joins it only when either side (not
  `/dev/null`) equals the entry's path or old path; otherwise a new entry starts.
- The mode and rename header lines apply to the current entry.
- `/dev/null` on the `---` side means added, and on the `+++` side means deleted. The path is the `+++` side unless that
  side is `/dev/null`.
- A hunk with no file starts an empty entry. Empty and `/dev/null` paths are dropped.
- The same path is merged: counts are added, and a non-modified kind overrides.
- `dropped = max(0, total - limit)`.
- withPatchPaths: candidates are de-duplicated in first-seen order, with `\` read as `/`; paths are taken longest first
  (stable); a candidate is used at most once; when several match, the first whose remainder is a repo root wins, else
  the first.

**Accident (kept):**

- A negative limit counts from the end of the list. `dropped` is then `total - limit`, which is more than the total.
- The rename paths are trimmed but get no `a/` / `b/` cut and no tab cut. stripPrefix's `/dev/null` return is dead.
- The hunk pattern is anchored only at the start, so `@@ -1 +1 @@x` is a hunk but `@@ -1 +1 @x` is not.
- A count larger than the lines that follow turns the next file's header lines into content.
- The tab cut is at the first tab after the last line terminator (LF, CR, U+2028, U+2029), not at the first tab.

**Bug:** none confirmed.

| KD | Lair | port | judged by |
|---|---|---|---|
| KD-1 | trimming and the non-space class use Unicode white space (NBSP, U+3000, U+2028, ...; not U+0085) | ASCII 9..13 and 32 | spec.ts |

**Counts past 2^53 (no KD row):** `Number(digits)` is a double, so a huge count stays above any line count when
decremented. `count` saturates at 2^53 (COUNT_CAP); lines are at most 2^30, so a saturated count never reaches 0
either. The TS lets one hunk count go below zero while the other is left; only `> 0` is ever asked, so the port stops
at zero.

## Gaps and guards

- **Guards that never trigger at run time**, because the verifier has no facts that would discharge them: `copy_span`
  copies only on char boundaries; `slashed` returns `""` above 2^40 bytes; `merge` checks the slot index it reads back
  from the map.
- **Language-forced spellings (same structure in the hand):** the longest-first order is a hand merge sort because a
  sort comparator cannot capture the lengths (GAPFIX5-C1); a `Vec<String>` element is copied through a `str` parameter
  (`copy_text`).
