# Key glyphs

This benchmark ports Lair's `src/renderer/accelerator.ts` at commit `8bd72631`.
Pieces: the macOS glyph table, `formatParts`, `formatAccelerator`, `formatKey` and
`formatKeys`. Reading the platform stays in the host.
`hand/keyglyph.rs` and `root.pruv` share a byte walk and a single output
builder. `harness.rs` runs both implementations, `judge.mjs` runs the pinned
TypeScript with Node, and `run.py` checks structure and drives rs/rust and rs/llvm.

```sh
python3 bench/l3/keyglyph/run.py --only cases
python3 bench/l3/keyglyph/run.py --only mutants
python3 bench/l3/keyglyph/run.py --only perf --rounds 9
```

Use Node with built-in TypeScript stripping and an existing Rust Pruv compiler
(`PRUVC_RS` if needed). Pass `--lair-copy DIR` for a checkout containing the
pinned source at `DIR/src/renderer/accelerator.ts`. Random cases use `--seed`
and `--random`. Performance reports alternating-order median ratios.

- Intent: recognize aliases, deduplicate modifiers in display order, and preserve
  case-sensitive macOS glyph names. The last nonempty key wins.
- Bug compatibility: a modifier-only non-mac result keeps its trailing plus.
- KD (casing): the ports uppercase single ASCII letters only. The independent
  rule preserves a non-ASCII key of one UTF-16 unit, such as `é` or `ß`.
- KD (prototype accident): inherited JavaScript properties may render on macOS.
  The independent rule recognizes only the ten declared glyph names.

The judged domain allows up to 1 MiB per accelerator and 262,144 list elements.
The list path checks the element bound as it walks and renders an oversize
element as empty, preserving its place in the join. It reserves from the list
count and grows the same builder as needed.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.3-2.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | format_key M mac | 0.929 (0.918-0.936) | at or under hand |
| rs/rust | format_key M non-mac | 0.917 (0.915-0.926) | at or under hand |
| rs/rust | format_keys L | 0.805 (0.791-0.822) | at or under hand |
| rs/rust | format_accelerator tiny | 0.982 (0.945-0.995) | at or under hand |
| rs/llvm | format_key M mac | 0.987 (0.979-1.003) | noise band (under median) |
| rs/llvm | format_key M non-mac | 0.991 (0.984-1.013) | noise band (under median) |
| rs/llvm | format_keys L | 0.923 (0.921-0.943) | at or under hand |
| rs/llvm | format_accelerator tiny | 1.024 (1.008-1.057) | over hand in every run |
