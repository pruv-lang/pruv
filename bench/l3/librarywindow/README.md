# LMAP-AGP: Library window

The hand Rust entry computes the ordered item indices consumed by Lair's file library renderer. The host measures geometry, cleans up entries on an empty render before reading focus, resolves focus through the active HTMLElement's row ancestry and the key Map, and applies DOM changes and focus restoration. The core receives the resolved `Option<usize>`. It computes row count in integer space and uses signed floating-point floor before converting bounded row coordinates to indices. An absent upper index represents the negative upper bound. The focus-before test still takes precedence when the visible interval is empty. Far below the list, the lower cap still requests the final item.

## Pinned oracle and judge

Both Git mode and `--lair-copy` check the full `src/renderer/file-library-list.ts` byte stream at Lair commit `351386e5da2f1772219758259002f02ea099e1b4` against SHA-256 `49c4ab46e4f0effdbc2db2dbec09b8ab884e445e5716593ab7c16d7d8f566121`. Copy mode expects the pinned blob at that relative path under the supplied source tree. The judge extracts lines 60–61, 97 and 176–200 (before `const keep`) and erases the three TypeScript annotations in the render fragment. A lexical HTMLElement fixture exercises the original ancestry walk and the real Map lookup and captures `wanted` before reconciliation. A throwing focus getter and recorded drops check the empty guard.

Run from the directory containing `librarywindow/`. Use Python 3.9+, Node.js, Rust 1.82+, Clang, Z3 and a release `pruvc` with its matching `pruvc-ir-tool` available to the Pruv LLVM link helper.

```sh
python3 librarywindow/run.py --lair-copy /path/to/pinned-lair-source-tree --pruv-repo /path/to/pruv
# For Git mode, omit --lair-copy and set LAIR_REPO to the checkout holding the pinned commit.
# Use --compiler /path/to/pruvc for a compiler outside the checkout's release target directory.
```

The fixture domain uses item counts 0–4096, list column count 1, grid column counts 1–32, finite scalar geometry, positive stride 0.125–64, nonnegative height 0–128, and absent or in-bounds resolved focus. Seeded offsets span row positions from 17 rows above to 17 rows below, with fractional perturbations. Fixed fixtures cover exact and one-ULP-below boundaries as well as wholly above and below the data. The judge checks full vectors, strict ordering, index bounds and single inclusion of resolved focus. Each mutation must compile and produce a differential failure.

The PC Linux copy-mode run with seed 1 compared 20,017 cases with zero hand differences. Overscan, exclusive upper bound, missing focus-before and missing focus-after mutants produced 2,663, 15,762, 6,747 and 6,064 differences respectively.

## Exact-shape gap

The hand entry casts a bounded, floored `f64` row directly to `usize` before doing index arithmetic. SPEC R-6z1-14 provides floor, and R-6p-23 provides `Option<usize>` and `Vec<usize>`. R-6e-33 provides vector insertion. R-6e-18 covers slice append.

SPEC R-6z1-4 restricts float-to-integer casts to `i64`. `repro/float-index.pruv` isolates the direct conversion with a checked domain of `0.0 <= row <= 4095.0` and a bounded result postcondition. Both compiler backends report `type/type_mismatch` with `no conversion from f64 to usize`. The diagnostic suggests adding an intermediate signed conversion, which would change the cast sequence. This is a specified expressiveness gap for the requested exact implementation.

The positive control `repro/float-entry.pruv` independently verifies the mixed floating-point scalar, `usize`, enum and `Option<usize>` entry returning `Vec<usize>`, and uses front insertion. Its postcondition checks length and element value. The generated Rust and LLVM controls each passed both release host assertions on PC Linux, with LLVM linked through `llvm_lto.bench_link_args`. The cast gap blocks full generated comparisons and timing.
