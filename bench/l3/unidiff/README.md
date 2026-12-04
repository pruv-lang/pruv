# bench/l3/unidiff (LMAP-AO)

Unified diff summary. Lair takes the whole-turn diff an engine reports and summarizes it per file: path, kind (added /
deleted / renamed / modified), added and removed line counts. It follows hunk counts (`@@ -a,b +c,d @@`), so content
lines that start with `---` / `+++` are never taken as file headers. For Codex, it also maps diff paths back to the
absolute paths of the turn's patch events. This piece ports Lair `src/backend/unified-diff.ts` at commit **6b68cbdf**
(the whole file, 93 lines; the brief says `backend/`, but the file is under `src/backend/`). Hand Rust came first, then
Pruv in the same structure.

| file | what |
|---|---|
| `hand/unidiff.rs` | the hand Rust (the shape reference) |
| `root.pruv`, `pruv.json` | the Pruv port, with the same 33 fns in the same order |
| `judge.mjs` | Node judge: runs the Lair file (`lair.ts`) and the spec copy (`spec.ts`, see KD-1 below) |
| `harness.rs` | per-case runner and perf lanes, hand vs Pruv |
| `run.py` | cases, LLVM wait check, mutants, structure check, perf |

## Entries and mapping

| TS | Pruv entry | result |
|---|---|---|
| `summarizeDiff(diff, limit)` | `summarize_diff_paths` / `_kinds` / `_added` / `_removed` / `_dropped` `(diff: str, limit: i64)` | `Vec<String>` / `Vec<i64>` ×3 / i64 |
| `stripPrefix(value)` (private; an entry for the judge) | `strip_prefix(value: str)` | String |
| `withPatchPaths(changes, patched, isRepoRoot)` | `with_patch_paths(paths, patched, roots: Vec<String>)` | `Vec<String>` (the new paths) |

- `{ changes, dropped }` is split into one entry per field. A struct result with String fields has no C ABI on rs/llvm
  (LMAPAH-G1). `summarize_diff` (private) returns the struct, and the five entries read it.
- `kind` is an i64 code: 0 modified, 1 added, 2 deleted, 3 renamed. The constants are fns (`kind_*`) because
  `pub const` is not exported (LMAPAL-G2). `Entry.oldPath?` is `old_path: Option<String>`.
- The `limit = 100` default has no counterpart: the caller passes 100.
- **withPatchPaths mapping:**
  - `withPatchPaths` reads and replaces only `change.path`, so the entry takes `paths` (the changes' paths in order).
  - It returns the new paths in the same order. The caller copies `kind` / `added` / `removed` through. The judge
    checks that the TS does exactly this: the other fields are copied and the argument is unchanged.
  - The closure `isRepoRoot(path)` becomes `roots`, the exact list of paths it says true for (`contains` = `===`).
  - `!patched.length` returns the same array in TS. The port returns a copy, which cannot be told apart at an entry.
- Entries require `len(diff) <= 2^30` (TEXT_LIMIT), `-2^30 <= limit <= 2^30`, and lists shorter than 2^30.

## Run

```
python3 run.py                     # structure, cases (rs/rust + rs/llvm), mutants, perf
python3 run.py --only cases        # also: mutants | perf; --seed N --random N --rounds N --sizes M,L --mutants a,b
python3 run.py --lair-copy DIR     # lanes without the Lair repo: DIR/src/backend/unified-diff.ts at 6b68cbdf
```

run.py checks that the file is the 6b68cbdf one: 93 lines, line 3 (`import type ...`), and the last code line. It
writes `work/lair/lair.ts`, which is the whole file plus `export { stripPrefix };`, and `work/lair/spec.ts`. In
spec.ts each KD-1 site is edited once (2 `trim()` on `rename` lines, 1 `value.trim()`, 1 `(\S+) (\S+)`), and run.py
checks that none is left.

The cases:

- **44 pinned diffs**, each with limits 100, 0, 1, 2, 3, 1000, -1, -2 and -100. They cover:
  - CRLF, no trailing newline
  - a header paired with `---` / `+++`, and an unrelated pair after a header
  - renames with and without content
  - `/dev/null` on either side and on both sides
  - headerless diffs and hunks with no file
  - `---` / `+++` inside a hunk
  - missing, zero, short, long and leading-zero counts, and counts above 2^53 and with 23 digits
  - `\` lines
  - duplicate files merged, where the kind is overridden only by a non-modified kind
  - `@@ ... @x` (no match) and `@@ ... @@x` (match)
  - tab + timestamp, U+2028, NBSP, U+3000, VT, FF and U+0085 on every path line
- **A 150-file diff** with limits up to ±151.
- **3000 random diffs** (seed 1): git-like file sections with deviations, and line soups.
- **335 stripPrefix texts.**
- **426 withPatchPaths lists**: UTF-16 vs UTF-8 length order, `\` separators, duplicates, several matches resolved by
  roots, empty patched, a suffix that equals the whole candidate, and empty paths.

## Results (2026-12-04, Mac; the PC lanes were not needed)

- **Structure:** 33 fns in root.pruv and in hand, with the same names in the same order (diff 0).
- **Cases:** 4172 on rs/rust and on rs/llvm, with **0 unexplained differences**. 1204 cases (S 1110, X 94) differ
  between Lair and the spec only by KD-1, and are judged by the spec.
- **rs/llvm wait:**
  - `with_patch_paths` takes three `Vec<String>`, and the backend refuses them (**LMAPAJ-G1**, LG-LLVM-4 item 1).
  - run.py builds the full root and requires exactly this error:
    `codegen/unsupported_type: host entry crate::with_patch_paths has owned collections in its signature, which have no C ABI`
  - It then builds the same root with that entry private. The 3746 S / X cases run there (0 unexplained), and the 426
    W cases print `wait`.
  - If the backend starts accepting the full root, run.py fails and says so.
  - The summarizeDiff entries (`str, i64` → `Vec<String>` / `Vec<i64>` / i64) and `strip_prefix` all run on rs/llvm.
- **Mutants (rs/rust):** 19 in total. 15 were detected by cases and 2 were rejected by the verifier (`ws_no_vt` and
  `git_one_space`, both ensures). 2 are equivalent and were kept on purpose (run.py `EQUIVALENT`):
  - `dev_null_kept`: stripPrefix's `/dev/null` early return is dead, because `/dev/null` starts with neither `a/` nor
    `b/`.
  - `utf16_astral` (counting an astral char as 1 unit): two paths compete for a patch path only when one slashed path is
    a `/`-suffix of the other, or the two are equal. So any length that grows with a proper suffix gives the same order
    between competitors: UTF-16 units, code points or bytes. The port still sorts by UTF-16 units, like the TS.
- **Perf** (Mac, load average 20-45, **not quiet**; 21 rounds, median, Pruv / hand; the quietest of 3 runs):
  - Diffs are generated git diffs: per file, a header, a `---` / `+++` pair, and hunks of 4..15 `+` / `-` / context
    lines.
  - The `paths` and `added` lanes call `summarize_diff_paths` / `_added` with limit 100000.
  - `patch` is `with_patch_paths` over n diff paths and n shuffled absolute patch paths, plus 10% duplicates, with one
    root.

| cell | bytes | files | rs/rust paths | rs/rust added | rs/llvm paths | rs/llvm added |
|---|---|---|---|---|---|---|
| M | 100 335 | 100 | 0.942 | 0.943 | 1.039 | 0.966 |
| L | 5 000 440 | 5 000 | 0.989 | 0.989 | 0.989 | 1.006 |
| L1 | 5 000 025 | 100 | 0.984 | 0.986 | 1.048 | 1.014 |
| WM (patch) | — | 100 | 0.934 | | wait | |
| WL (patch) | — | 1 000 | 0.938 | | wait | |

The lanes vary by up to ±5% from run to run under this load. One noisy run showed 1.37 / 1.46 on single llvm lanes,
and the next run did not repeat it. Allocations per round are equal in every lane, for example L paths 25025 / 25025.

**O(n²) merge:**

- `new Map` becomes a Vec plus a linear find in both hand and Pruv, so the merge is O(files²).
- L (5 MB, 5000 files) takes 16.8 ms, while L1 (the same 5 MB over 100 files) takes 2.0 ms. So about 88% of L is the
  merge: 12.5 M path compares.
- `with_patch_paths` is O(n²) in the TS too (`flatMap` over all candidates per path). WL (n = 1000) takes 2.1 ms.
- A hash map would change the structure. It is left for a later piece, since the hand has the same shape.

## Rules

**Intent (ported as is):**

- Content lines are counted until both hunk counts run out: `+` added, `-` removed, `\` neither, anything else both.
- `diff --git` starts an entry that waits for its `---` / `+++` pair. The pair joins it only when either side (not
  `/dev/null`) equals the entry's path or old path; otherwise a new entry starts.
- `new file mode` / `deleted file mode` / `rename from` / `rename to` apply to the current entry.
- `/dev/null` on the `---` side means added, and on the `+++` side means deleted. The path is the `+++` side unless that
  side is `/dev/null`.
- A hunk with no file starts an empty entry. Empty and `/dev/null` paths are dropped.
- The same path is merged: counts are added, and a non-modified kind overrides.
- `dropped = max(0, total - limit)`.
- withPatchPaths:
  - candidates are de-duplicated in first-seen order, with `\` read as `/`;
  - paths are taken longest first (stable);
  - a candidate is used at most once;
  - when several candidates match, the first whose remainder is a repo root wins, else the first.

**Accident (kept):**

- `all.slice(0, limit)` with a negative limit counts from the end. `dropped` is then `total - limit`, which is more than
  the total.
- `rename to` / `rename from` are trimmed but get no `a/` / `b/` cut and no tab cut. stripPrefix's `/dev/null` return
  is dead.
- The hunk regex is anchored only at the start, so `@@ -1 +1 @@x` is a hunk but `@@ -1 +1 @x` is not.
- A count larger than the lines that follow turns the next file's header lines into content.
- `.replace(/\t.*$/, '')` cuts at the first tab after the last line terminator (LF, CR, U+2028, U+2029), not at the
  first tab. The port does the same (`tab_cut`).

**Bug:** none confirmed.

- `diff --git a/x y b/x y` (a space in the path) does not match `(\S+) (\S+)$`, so the header entry gets the path `''`.
- The `---` / `+++` pair then starts its own entry, and the empty one is dropped. The summary comes out the same in
  the cases checked.

| KD | Lair | port | judged by |
|---|---|---|---|
| KD-1 | `trim()` and `\S` use Unicode white space (NBSP, U+3000, U+2028, ...; not U+0085) | ASCII 9..13 and 32 | spec.ts (`T()`, `(\S+)` → `([^\t\n\v\f\r ]+)`) |

**Counts past 2^53 (no KD row):**

- `Number(digits)` is a double. A count of 2^53 or more, or `Infinity` for more than 308 digits, stays above any line
  count when decremented.
- `count` saturates at 2^53 (COUNT_CAP). Lines are at most 2^30 (TEXT_LIMIT), so a saturated count never reaches 0
  either, and both read every remaining line as content.
- The result counts are at most the line count, so they never go past 2^53.
- The cases pin counts of 2^53 - 1, 2^53, 2^53 + 1 and 23 digits. The judge fails if any TS count is not a safe
  integer.

## Gaps and guards

- **LMAPAJ-G1 (rs/llvm):** a `Vec<String>` entry parameter is refused (LG-LLVM-4 item 1). `with_patch_paths` waits on
  rs/llvm, and the rs/rust cell carries its perf gate.
- **LMAPAM-P1:** no `Vec` of a String-field record as an entry parameter. Hence `paths` rather than `changes`.
- **Guards that never trigger at run time**, because the verifier has no facts that would discharge them:
  - `copy_span` copies `s[lo..hi]` only on char boundaries. Every cut sits next to an ASCII byte or at a line end, so
    the check is always true on a str.
  - `slashed` returns `""` above 2^40 bytes (STRING_MAX), which cannot happen for a str.
- **Verifier workarounds:**
  - A `Vec<String>` element is used only as a direct argument, through `copy_text`, `under_root` and `contains`.
  - Index tables are arrays (`alloc`), because `vec_at_mut` takes only aggregate elements and there is no
    `vec_insert`.
  - The stable order is an insertion sort by shifting.
