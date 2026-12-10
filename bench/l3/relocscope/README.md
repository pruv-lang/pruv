# LMAP-TT — relocate scope, front part (Lair `project-relocate/scope.ts`)

Lair commit `dc75b4738` (re-pinned from `813f560de` by LMAP-ZQ, no output change), file
`src/backend/project-relocate/scope.ts` (`validateRelocateTarget`, `countWithin`, `worktreeInside`, `liveWorktree`,
`relocateScope`, `checkRelocateInside`); `path-compare.ts` and `project-relocate/map.ts` are read as they are at that
commit. `within_path` / `map_path` and their helpers are copied from `bench/l3/relocrows`' Rust-shape `map_path`
(LMAP-ZJ, fbcad28b).

## Entries (`hand/relocscope.rs`, `root.pruv`, same functions in the same order)

| Entry | Lair | Result |
|---|---|---|
| `target_verdict(project_id, from, given, real, canonical, &[Proj])` | `validateRelocateTarget` order after the host's `projectFolder` / `canonicalPath` | `Option<TargetBad>` (`Linked` / `Same` / `OtherProject` / `Nested`, `None` = accepted) |
| `count_within(from, &[String])` | `countWithin` (`''` = absent) | `usize` |
| `relocate_scope(project_id, from, to, &[Sess], &[WriteRoot], &[Wt])` | `relocateScope` picks | `ScopeOut`: session rows sorted by id, rewritten count, delegation count, worktree rows inside, Git roots (first live `worktree` per `sourceRoot`) as row indices |
| `inside_paths(from, to, &[String])` | `checkRelocateInside` pick loop | mapped inside paths, first-seen unique |
| `mapped_folders(from, to, &[String])` | `stored.map(map)` | the mapped extra folders |

Not ported (host): `projectFolder`, `canonicalPath`, `directoryExists` / `statSync`, `validateProjectFolders`, the `deps`
closures and Maps, the `WireError` texts, `samePath`, object building (`worktrees` / `sessionIds` come back as row
indices). Sorting session ids goes through `IdKey { id, index }` rows and `str_cmp` in hand and Pruv alike: `vec_sort_by`
takes a capture-less comparator (GAPFIX5-C1).
`run.py --only structure` compares every fn and type of `hand/relocscope.rs` and `root.pruv`; the one signature left
uncompared is `by_id`'s return type (SPEC R-6z2-5, GAPFIX5-C1), and `push_spans`' destination parameter is `base` / `out`
by the copied code.

## Known differences (KD-1)

TS resolves a relative or empty path against the working directory; the port (and the spec) say "not inside" for any
path that is not absolute. The judge runs each case through the TS block and a spec variant (`withinPath` and the map's
`withinPath` demanding both sides absolute); a difference is KD-1 only if the case has a relative or empty path, anything
else is UNEXPLAINED and fails the run. The judge runs as linux with cwd `/`.

## Run

From this folder in the full Pruv worktree; `PRUVC_RS`, `RUSTC`, `CLANG`, `LAIR_REPO` override. Without the Lair repo pass
`--lair-copy DIR` (`DIR/src/backend/{project-relocate/scope.ts,project-relocate/map.ts,path-compare.ts}` at the pin; the
copy is never committed). `run.py` takes six line ranges out of `scope.ts` by number, checks their sha256 (and the three
whole files') and runs them under a preamble that stands in for the imports.

```sh
python3 run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--rounds 9]
```

Smoke cells: `relocate_scope` M (500 sessions, 100 write roots, 200 worktrees) / L (5000 / 1000 / 2000), `count_within` M,
`inside_paths` + `mapped_folders` M, `target_verdict` M (500 projects); allocation count and peak heap come from a counting
allocator in `harness.rs`.

## Results (LMAP-ZQ, 2026-12-10, tree e7bd3605 + LMAP-ZQ)

- Cases: 2351 (1824 generated, 527 fixed), KD-1 406; rs/rust and rs/llvm, hand and Pruv: 0 unexplained differences.
  Mutants: 22, all killed.
- Perf smoke (PC Linux, 9 alternating rounds, Pruv / hand; time / allocs / peak heap):

| cell | rs/rust | rs/llvm |
|---|---|---|
| scope_M | 1.062 / 1.000 / 1.000 | 1.044 / 1.167 / 1.001 |
| scope_L | 1.057 / 1.000 / 1.000 | 1.047 / 1.168 / 1.000 |
| count_M | 1.065 / 1.000 / 1.000 | 1.046 / 1.175 / 1.677 |
| inside_M | 1.132 / 1.087 / 1.000 | 0.985 / 1.085 / 2.054 |
| verdict_M | 1.025 / 1.000 / 1.000 | 1.274 / 1.000 / 1.049 |

- Rows over 1.0x are LMAPZQ-P1..P10 in the gap list. The two over 1.5x are rs/llvm peak heap: `string_to_str` of a
  String copies it in `within_path`, and the runtime string set takes a larger table than `HashSet<String>`.
