# LMAP-NT: Lair `participant-view.ts` (participant view paths) in Pruv

A port of the pure half of Lair `src/backend/participant-view.ts` (lines 6-41) at commit **ec8f9b03**, in the LMAP-O
judge form. `run.py` takes the exact Lair lines (from `git show ec8f9b03:...` in /Users/spica4345/Projects/lair, or from
`--lair-copy <dir>` holding `src/backend/{participant-view,path-compare}.ts`): participant-view.ts 6-41 and the
path-compare.ts lines they call (76-108 `comparableForm` .. `withinPath`). Each range is pinned by a sha1. `judge.mjs`
runs `lair.ts` and `spec.ts` (lair.ts plus the port's rules) in Node. Every case is compared on four lanes: Node
lair.ts, Node spec.ts, hand Rust (`hand/partview.rs`), and Pruv (`root.pruv`) on rs/rust and rs/llvm.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/partview.rs` |
|---|---|
| `participantRelative(roots, path)` | `rel_path(path, roots, root_ends)`: resolve the path once, `rel_start` finds the first root that strictly holds it, the result is the tail; `""` = not absolute / outside |
| `withinPath(root, path, false)` per root | `rel_start`: copied `resolve_abs` + copied `form::within_key` (platform Other, allowSame false) |
| `participantTurn` resultFiles / changes filter | `keep_flags(paths, path_ends, roots, root_ends)`: one 0/1 flag per path; the host keeps the kept entries and fills each path from `rel_path` |
| `chosen && project` in `participantState` | `has_view(has_chosen, has_project)` |
| `turns.slice(-limit)` cut in `participantState` | `turn_cut(turn_count, limit)`: how many older turns are cut off |

Host side: building the Turn / Session objects, the project lookup, and the per-path object copies. Roots and paths are
joined text plus cumulative `[i64]` ends (a `Vec<String>` cannot be an entry, LMAPIZ-P1).

Copied unchanged: `form.pruv` / `hand/form.rs` from `bench/l3/pathcmp/`; `is_sep` .. `resolve_abs` from
`bench/l3/outfolder/root.pruv` (itself copied from `bench/l3/paths/`).

Hand Rust walks bytes as `u8` / `usize`, never widened to `i64` (LMAPHE-S1).

## Known differences (KD)

- KD-2: a relative root or path is outside (no cwd in the port); spec.ts adds that guard before `insideKey`.
- KD-3: no NFC (darwin -> linux compare); spec.ts sets the platform to linux (LG-19).

## Run

```
python3 bench/l3/partview/run.py --lair-copy <dir>          # all: structure, cases, mutants, perf
python3 bench/l3/partview/run.py --only cases|mutants|perf
```

Entries `rel_path` and `keep_flags` require only the judged range (`len(path) <= 4000000`, `len(root_ends) <= 16`,
`len(path_ends) <= 1000000`); no per-element `forall`.
