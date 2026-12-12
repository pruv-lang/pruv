# Browser tab strip (LMAP-AEM)

The oracle verifies the SHA-256 of `src/renderer/browser-tab-strip.ts` at
`fc7754176` before executing the pinned TypeScript cuts.

Each part groups the first contiguous run of each owner with one pin state.
Later entries for that owner stay in order as plain tabs. The update clears
membership, then keeps the first run across the own and remote parts.
A group lookup supplies the run's member IDs and first permission target.

The host decodes packets, resolves source positions to tab IDs and renders
the engine colors and translation keys selected by the ports. Comparison
covers names, owner order, last-user ties, appearance, ordered rows,
visible IDs, run membership and permission targets across redraws.

```sh
python3 bench/l3/tabstrip/run.py --only structure
python3 bench/l3/tabstrip/run.py --only cases --lair-copy /path/to/lair-copy --seed 1 --random 20000
python3 bench/l3/tabstrip/run.py --only mutants --lair-copy /path/to/lair-copy
```

The runner uses the Rust Pruv compiler with verification and links LLVM
through `llvm_lto.bench_link_args`. LLVM compares the name, owner, last-user
and appearance controls. Its mutable record entry with a vector field is
excluded (AEM-G1). The hand and Rust backend compare all operations.
Performance measurement requires both backends to run the same operations.

`pruv-internal/notes/bench/l3/tabstrip/NOTES.md` records the historical LMAP-SW baseline at the previous oracle.
