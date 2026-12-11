# LMAP-AFM PDF first-page pixels

The oracle is Lair `fc7754176`, `src/desktop/pdf-first-page.ts` lines
24–65. The runner verifies the SHA-256 of the whole source before
extracting the two functions. The NativeImage mock distinguishes the
resized bitmap from the original-scale bitmap and the original object
from a crop result. It checks the order and arguments of image operations
and compares the painted verdict or the exact DIP crop rectangle.

The Rust baseline borrows BGRA bytes, widens channels before comparing,
and ignores alpha. Input dimensions are nonnegative integers at most
16,384 in each direction. A short buffer fails the size guard and surplus
bytes are ignored. Capture, retries, resize, bitmap extraction and crop
application are host operations.

| Function | Hand Rust | Pruv |
| --- | --- | --- |
| `different_channel` | Widened scalar difference and strict comparisons in both directions | Same |
| `different_rgb` | Borrowed bytes and three short-circuit channel checks against the first pixel | Same |
| `painted` | Empty and length guards, one forward pixel loop, binary64 3% threshold | Same, with proved range and indexing contracts |
| `trim_backdrop` | Optional scale, borrowed bytes, three row and three column positions, opposing scans with early exits, and enclosing DIP rounding | Excluded on both backends because R-6z1-14 has no ceiling operation |

Use Node 26, release Pruv, Rust, Clang and Z3.

```sh
python3 bench/l3/pdfpagepixels/run.py
```

`--lair-copy DIR` reads the whole source from its repository-relative path
inside `DIR` and applies the same hash check. `--oracle-only` runs the
pinned JS and its mutations. The full run compares these fixtures and
10,000 independently observed seeded inputs for each cut. Performance is
gated on closing the trim shape.
