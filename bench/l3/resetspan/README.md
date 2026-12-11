# Collaborative reset span (LMAP-AGK)

The core borrows two complete UTF-16 slices and returns the common start and two exclusive ends. It scans the maximal common prefix, then the maximal suffix that does not overlap it. Time is linear in the shorter input and auxiliary space is constant. All code units, including lone surrogate halves, are valid.

The host owns equality detection, document reads, lost-edit bookkeeping, insertion slicing and dispatch with the source annotations. The judge runs the pinned original reset declaration with a capturing view. It compares the actual edit boundaries, inserted units and reconstructed document. It independently asserts maximality and non-overlap.

```sh
python3 bench/l3/resetspan/run.py --lair /path/to/lair
python3 bench/l3/resetspan/run.py --lair-copy /path/to/pinned/source-tree
```

The copy must contain the complete source file at its repository-relative path. Both modes validate its SHA-256 before extraction. The fixed witnesses and 20,000 xorshift32 cases use seed `0x8b701253`.

| Lane | Core | Entry |
|---|---|---|
| Hand Rust | Borrowed slices, two short-circuit scans, scalar struct, zero copies or allocations | Direct Rust call |
| Verified Rust | Same scans and scalar fields, proof-elided index checks, R-6p-4 widened reads | SPEC §7 host length branch |
| Verified LLVM | Same scans and scalar fields, native two-byte loads widened for comparison | R-6p-9 length branch and three-word struct handoff |

The generated entries have structural differences from the hand entry. Performance is gated on resolving those differences.
