# LMAP-NT / LMAP-AAQ: Lair `participant-view.ts` (participant view paths) in Pruv

A port of the pure half of Lair `src/backend/participant-view.ts` (lines 6-41) at commit **dc75b4738**, in the LMAP-O
judge form. `run.py` takes the judged Lair lines (from `git show dc75b4738:...` in `$LAIR_REPO`, default
`~/Projects/lair`, or from `--lair-copy <dir>` holding `src/backend/{participant-view,path-compare}.ts`):
participant-view.ts 6-41 and the path-compare.ts lines they call (76-108 `comparableForm` .. `withinPath`). Each range
is cut by line number and checked by sha256. `judge.mjs` runs `lair.ts` and `spec.ts` (lair.ts plus the port's rules) in
Node. Every case is compared on hand Rust (`hand/partview.rs`) and Pruv (`root.pruv`) on rs/rust and rs/llvm against
Node `spec.ts`; the cases where `spec.ts` differs from `lair.ts` are the known differences.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/partview.rs` |
|---|---|
| `participantRelative(roots, path)` | `rel_path(path, roots: Vec<String>) -> Option<String>`: resolve the path once, `rel_start(path_key, roots) -> Option<usize>` finds the first root that strictly holds it, the result is the tail; `None` = not absolute / outside |
| `withinPath(root, path, false)` per root | `rel_start`: copied `resolve_abs` + copied `form::within_key` (platform Other, allowSame false) |
| `participantTurn` resultFiles / changes filter | `keep_flags(paths: Vec<String>, roots: Vec<String>) -> Vec<bool>`; the host keeps the kept entries and fills each path from `rel_path` |
| `chosen && project` in `participantState` | `has_view(has_chosen: bool, has_project: bool) -> bool` |
| `turns.slice(-limit)` cut in `participantState` | `turn_cut(turn_count: usize, limit: i64) -> usize`: how many older turns are cut off |

Host side: building the Turn / Session objects, the project lookup, and the per-path object copies.

Copied: `is_sep` .. `resolve_abs` unchanged from `bench/l3/paths/` (LMAP-ZR, `Vec<Span>`); `form.pruv` / `hand/form.rs`
from `bench/l3/pathcmp/` (LMAP-Y), `form.pruv` re-typed to u8 / usize like `hand/form.rs`, the unreached `platform_of`
dropped from both.

The structure check covers every fn and type of `root.pruv` + `form.pruv` against the two hand files (0 differences).
`fold_eq` and `eq_ignore_ascii_case` exist only in `form.pruv`: they stand for std's `str::eq_ignore_ascii_case`.

## Known differences (KD)

- KD-2: a relative root or path is outside (no cwd in the port); spec.ts inserts that guard before path-compare.ts
  line 106.
- KD-3: no NFC (darwin -> linux compare); spec.ts sets the platform to linux (LG-19).

## Run

```sh
python3 bench/l3/partview/run.py                                      # all: structure, cases, mutants, perf
python3 bench/l3/partview/run.py --only cases|mutants|structure|perf
python3 bench/l3/partview/run.py --lair-copy <dir>                    # lanes without the Lair repo
```

Entry `requires`: `rel_path` `len(path) <= 4000000`, `len(roots) <= 16`; `keep_flags` `len(paths) <= 1000000`,
`len(roots) <= 16`; `turn_cut` count and limit within 1e9. No per-element `forall`; a root or listed path longer than
4000000 bytes counts as outside.

## Results (LMAP-AAQ, 2026-12-10)

- Cases: 4312 per back end (R 3799, K 413, C 96, E 4): the 4050 LMAP-NT generator cases (seed 1, none dropped) plus
  262 fixed ones; 0 unexplained differences on rs/rust and rs/llvm, hand and Pruv. `spec.ts` differs from `lair.ts` on
  2 fixed cases (KD-3, composed against decomposed names).
- Mutants: 8/8 (4 rejected by `ensures`, 4 caught by the cases).
- History (LMAP-NT at ec8f9b03, i64 shapes): 4050 cases, 8/8 mutants, smoke max 1.153x (PC Linux).

## Perf smoke (LMAP-AAQ, 2026-12-10, PC Linux WSL, main 8ad67d23 + this change)

One run, 21 alternating rounds, idle machine. Ratio = Pruv / hand. Peak heap and max RSS are equal on every cell.

| cell | rs/rust time | rs/rust allocs | rs/llvm time | rs/llvm allocs |
|---|---|---|---|---|
| keep_flags L (10,000 paths) | 1.001 | 169584/169584 | 0.935 | 169585/169584 |
| keep_flags M (500 paths) | 1.004 | 8383/8383 | 0.940 | 8384/8383 |
| rel_path M (1,000 long paths) | 0.995 | 17852/17852 | 0.961 | 17853/17852 |
| turn_cut (1,000,000 calls) | 1.106 | 0/0 | 1.099 | 0/0 |

Every cell over 1.0x in time or memory has a GAPS row (LMAPAAQ-P1..P7).

A `String` is read as `str` with `let s: ref str = owned;`. Binding `let s: str = string_to_str(owned);` copies the
bytes (SPEC: `string_to_str` copies): the first draft did that and measured up to 4.4x peak heap and 1.16x time.
