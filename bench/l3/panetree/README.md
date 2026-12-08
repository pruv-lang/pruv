# panetree (LMAP-UJ)

Pure port of Lair `src/logic/pane-layout-tree.ts` at pin `e462eb0f9`: the pane split tree (path walks, split / remove /
swap / rename / move, sizes, required width and height, equalize, growTree, dock fits, fingerprint, layout rev).

- `hand/panetree.rs` hand Rust (floor), `root.pruv` the Pruv port with the same fn names and order (structure diff 0, 74 fns, 25 pub).
- Trees are arenas `Vec<PNode>` + root index, children before parents; results are fresh post-order arenas, root last.
  Paths are `Vec<bool>` (true = b). Null results are an empty Vec (`with_split_sizes_ok`, `can_move` tell the cases apart).
- `harness.rs` is the only place packets exist (text case lines). `judge.mjs` runs the exact Lair lines (one run of lines of the
  pinned file, types stripped) twice: as is, and with the growTree `distance` replaced by max(r, 1/r) (KD-1, no `f64_ln`).
- `run.py` = cases | mutants | structure | perf. Reads the pin by `git -C $LAIR show`, or `--lair-copy DIR`.

```
python3 bench/l3/panetree/run.py                    # structure, cases, mutants, perf
python3 bench/l3/panetree/run.py --only cases --backends rust
```

Known differences: KD-1 (distance form), KD-2 (JS `Math.min/max` propagate NaN, `f64_min/max` do not; non-finite sizeA arithmetic
is not generated), node cap 1e9 and counts saturate at 1e9, `layout_rev` takes the JSON text (host builds it), FNV hash in an i64.
rs/llvm is off (owned collections in entry signatures, LG-26): see GAPS LMAPUJ-G1. Re-port of `bench/l3/panemove/root.pruv`
(old column shape): its nine functions are re-ports here.

Measured 2026-12-08: 7941 generated cases, hand = Pruv = spec on rs/rust (0 differences), spec = Lair on all (KD-1 never fired).
75 mutants of root.pruv: 66 killed or rejected, 9 survived (listed in work/lmapuj/NOTES.md). Perf smoke (PC Linux WSL, 9 rounds,
M=300 / L=5000 leaves): allocs and peak bytes equal in every lane; time ratios 0.98x-1.57x (fingerprint, fitbox, required above 1.0x: GAPS LMAPUJ-P1).
