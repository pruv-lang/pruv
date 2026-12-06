# impfolders (LMAP-OC)

Pure judgement parts of `src/backend/imported-folders.ts` (Lair commit 54e1878a, 91 lines; `importedByFolder` l20-28, `inspectImportedFolders` l30-35,
`mapImportedFolders` l43-91). The `sessions` / `folders` maps, `placeFolder` / `commitFolder`, `saveHead`, `randomUUID`, `deps.changed()`, wire texts and the
`Session` objects stay on the host; the host passes flags, ints and ms values and keeps the strings (folder ids map to i64 ids on the host).

## Piece `folders/`
- `group_plan(is_lair, folder_known, folder_ids) -> Vec<i64>` (l20-28): one pass with a local `HashMap<i64,i64>` instead of the O(n^2) `[...byFolder.get(id), session]` spread.
  Result: `(session index, group slot)` pairs in input order, then the group ids in first-appearance order, then the group count.
- `inspect_counts(slots, at_root, groups) -> Vec<i64>` (l32-33): per group `[conversations, atRoot]`; `samePath` is the host flag `at_root`.
- `session_verdict(active_or_preparing, delegating, same_path, used) -> i64` (l70-72 + change path): 1..3 the skip reasons, 4 change, 5 change with a relocation record.
- `used_verdict(import_ms, turn_ms) -> i64` (l73-74): some turn after the import. `Date.parse` stays on the host: an invalid import time is `i64::MAX`, an invalid turn time `i64::MIN`
  (NaN comparisons are false, so the sentinels reproduce them).
- `skip_rows(reasons) -> Vec<i64>` (l65-68): `[code, count, ...]` in first-appearance order; codes 1 busy, 2 delegation, 3 same path, 4 save failed.
- `item_verdict(repeated, folder_known, has_sessions)` (l52-55): 1 repeated, 2 not found, 0 go on. Only reachable shapes are judged (a folder with imported sessions is always known).
- `link_verdict(path_differs, has_project)` (l60-63): 0 no commit, 1 commit only, 2 commit and linked.
- `relocation_limit` + `relocations_keep` (l82 `.slice(-20)`): copied unchanged from `bench/l3/relocate` (LMAP-ED, same names, same order) with the callee comment; not re-ported. This is the brief's `keep_last_20`.

## Not copied
`samePath` (bench/l3/pathcmp) and the ISO date parse (bench/l3/lib/isotime) are not copied: both would force `Vec<String>` entries (LMAPIZ-P1). The host passes their answers as flags / ms values.

Hand Rust walks `usize` indexes and keeps the values as `i64` data only; positions are never widened (LMAPHE-S1, LMAPKG-S1). Entry `requires` are ranges only (no per-element `forall`).

## Run
`python3 bench/l3/impfolders/run.py --lair-copy bench/l3/impfolders/lair-copy [--perf --rounds 3]`
(Node judge on the pinned lines 20-91 by SHA-256, hand Rust, Pruv rs/rust and rs/llvm, 17 mutants).

## Gap rows
- LMAPKG-G1: no `sort_by`; grouping is a first-appearance scan.
- LMAPKF-C1 / KU-C1 / JR-V1: completeness and order of `group_plan` / `skip_rows` are not provable; the ensures only bound the length. The Node judge carries the claim.
- LMAPOC-P1: tiny `session_verdict` cross-object entry on rs/llvm 1.74x (rs/rust 1.00x): the known LMAPJE-P1 / KR-P1 shape, smoke only.
- LMAPOC-P2: `skip_rows` M on rs/llvm 2.23x (rs/rust 1.06x). IR of the entry shows `sadd.with.overflow` checks on `k + 1` / `c + 1` and the Vec header reloaded
  from its alloca each iteration with `vec_get` bounds checks in a 2-4 step inner loop; hand Rust has none of them. A compiler matter (overflow elision on rs/llvm), owed to REMEAS-n.
- `group_plan` L rs/llvm 1.10x: LMAPLD-P1 (map insert on rs/llvm); rs/rust 1.01x.
