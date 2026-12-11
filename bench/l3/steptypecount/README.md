# LMAP-AII browser type-action scalar count

`scalar_count` borrows valid UTF-8 and returns the number of Unicode scalar values as `usize`. The JS adapter supplies empty text for a missing or non-string field. The surrounding caller handles the field name, translation, fallback name, and secret-label selection. A lone JS surrogate contributes one to the original count and falls outside the Rust `str` domain.

The oracle verifies SHA-256 `23a494e2ef4a748a9e9b1699bfd102df3d8d72a17d595c31993f28e0bae74497` over the complete `src/desktop/browser/step-op-label.ts` blob pinned at Lair commit `3ecb85021f435c41d8a8c5bc25848120702037f6` in both source modes. It evaluates the original expression at line 22.

## Judge

From the repository root, use the existing release `pruvc-rs/target/release/pruvc` or set `PRUVC_RS` to a release binary.

```sh
python3 bench/l3/steptypecount/run.py --oracle-only
python3 bench/l3/steptypecount/run.py --lair-copy /path/to/pinned/lair --show-shape
```

Omit `--oracle-only` for the full Git-mode comparison. Set `LAIR_REPO` to override the default Git repository at `~/Projects/lair`. Both full modes compare exact counts against the independent hand Rust, verified Rust, and verified LLVM outputs. The default corpus uses 16 fixed strings and 20,000 generated strings with seed `0xa1120206`. The judge also checks eight JS adapter cases, three surrogate cases, and witnesses for three named count mutants.

## Structure

The hand core uses `text.chars().count()`. R-6q-6 supports the scalar iterator in a loop. The expression in `repro/iterator_count.pruv` needs the iterator count adapter. The verified counterpart increments a `usize` once per scalar and proves that the count fits the byte length and equals zero exactly for empty text. Neither core adds a caller precondition. Both use O(bytes) time, O(1) extra space, and no owned character array. The generated public entries enforce the §7 host representation bound of 2^40 bytes.

The runner verifies that the direct iterator-count reproducer is rejected on both backends and prints the generated bodies and entry wrappers with `--show-shape`. It measures core allocations and additional peak heap over six alternating pairs of identical predecoded batches per backend and reports process high-water RSS where Linux exposes it. The iterator-count and entry differences gate elapsed-time measurement.
