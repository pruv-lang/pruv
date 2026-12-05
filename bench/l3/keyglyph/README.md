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
