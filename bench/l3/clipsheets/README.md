# LMAP-NU: Lair `clip-sheets.ts` (clip sheet plan) in Pruv

A port of the pure parts of Lair `src/backend/clip-sheets.ts` at commit **ec8f9b03**, in the LMAP-O judge form.
`run.py` takes the exact Lair lines (from `git show ec8f9b03:...` in /Users/spica4345/Projects/lair, or from
`--lair-copy <dir>` holding `src/backend/clip-sheets.ts`): lines 86-88, 90-132 and 139-167, each pinned by a sha1.
`judge.mjs` runs `lair.ts` and `spec.ts` in Node behind a host prelude (fake `stat`, fs, `renderInWorker`, `armIdle`).
Every case is compared on four lanes: Node lair.ts, Node spec.ts, hand Rust (`hand/clipsheets.rs`), and Pruv
(`root.pruv`) on rs/rust and rs/llvm.

## Pieces

| Lair (TS) | Pruv `root.pruv` / hand `hand/clipsheets.rs` |
|---|---|
| `sheetAttachments` grouping by `clipId` in first-appearance order + `sort((a, b) => a.scene.ms - b.scene.ms)` | `sheet_plan(clip_ids, clip_ends, has_scene, ms)`: a flat plan per attachment (`0,i` plain; `1,i,n,s0..` group head with members stably sorted by ms; `2,i` later member) |
| `Math.ceil(frames / CELLS_PER_SHEET)` | `sheet_count(n_frames)` |
| `from = (n - 1) * CELLS_PER_SHEET` | `sheet_from(n)` |
| `slice(from, from + CELLS_PER_SHEET)` end | `sheet_to(n_frames, n)` |
| cell number `from + index + 1` | `cell_number(from, index)` |
| first frame with a card id | `first_frame(has_card, sorted)` |
| any frame of the part is ai | `part_ai(is_ai, sorted, from, to)` |

Host side: `renderInWorker`, the worker and idle timer, fs calls, hashing, `Attachment` / sheet objects, and the per-clip
fallback (a clip whose sheets fail keeps every member in place). Clip ids are joined text plus cumulative `[i64]` ends
(a `Vec<String>` cannot be an entry, LMAPIZ-P1).

Hand Rust walks bytes and positions as `u8` / `usize`, never widened to `i64` (LMAPHE-S1).

## Known differences (KD) and gaps

- KD-1: `ms` are integers within +-2^53; the host maps anything else.
- LMAPKG-G1: no `sort_by`, so the members of a group are placed by a stable insertion step (strict `>`).
- LMAPJR-V1 / LMAPKF-C1: order, stability and permutation are judged by Node, not proved.
- LMAPIZ-P1: no `Vec<String>` entry.

## Run

```
python3 bench/l3/clipsheets/run.py --lair-copy <dir>          # all: structure, cases, mutants, perf
python3 bench/l3/clipsheets/run.py --only cases|mutants|perf
```

Entry `sheet_plan` requires only the judged range (`len(clip_ends) <= 1000000`, equal array lengths); no per-element
`forall`.
