# LMAP-AEG · themecheck

Theme value checks from Lair `fc7754176`, on Pruv base `499deb55`. This re-pin extends the LMAP-VL benchmark with the
file icon mapping, the complete 152-row catalog, and video on window backgrounds.

The benchmark exercises name and ID formats, theme names and import names, CSS colors and numeric/position coercion,
individual token checks, patch lookup, contrast, background fields, and image headers. The file icon mapping checks
raw text and object inputs, canonical extension order, reject precedence, and both parser flags. Its icon names
come from the pinned catalog. Background outputs carry image, source, and all three video fields.

## Oracle and cases

`run.py` checks the full SHA-256 of six Lair Git blobs, including final newlines. Node strips TypeScript and resolves
relative imports within that closure. A checked test-only export exposes the private RGB helper. The oracle runs
the exact module and a separate known-difference variant with seven checked line changes:

- KD-1 changes RGB whitespace handling to ASCII whitespace (bytes 9–13 and 32), matching the copied themeapply grammar.
- KD-2 makes theme import names compare with ASCII case folding.

Test inputs include synthetic numeric rows, one generated patch for each actual catalog row, its enum options and
alpha threshold cases, plus named fixtures independent of the table. Every normal lane reads the same catalog
and raw inputs. The harness handles JSON wire conversion, including the existing NFC and Unicode-letter metadata for
local fonts. Numeric outputs compare IEEE-754 bits, with an 8 ULP tolerance for contrast.

The `rs/rust` and `rs/llvm` lanes verify, emit, and link the full root module. The contrast entry keeps Rust's
`powf` operation in the hand lane (LMAPVL-G3). Shape differences are listed with the run results.

## Run

Requires Node 22.13+, Rust, clang, and a release Pruv compiler. Pass a directory containing the pinned source tree,
or use the default local Lair checkout (`LAIR_REPO`, default `~/Projects/lair`).

```sh
python3 bench/l3/themecheck/run.py --lair-copy DIR --only cases --seed 1 --random 20000
python3 bench/l3/themecheck/run.py --lair-copy DIR --only mutants
```

The mutation run retains 35 LMAP-VL intents and checks three new regressions with independent fixed witnesses:
`file_label_off`, `file_map_sort`, and `file_map_unknown_first`. The first omits the catalog row only in the mutated
runner. The others change the Pruv sort or rejection logic. Performance cells are available through `--only perf --k 5`.

## Results and structural differences

PC Linux release, seed 1: hand Rust compared 712 fixed and 20,000 seeded cases, and each Pruv backend compared
712 fixed and 18,667 seeded cases. All compared cases matched. The 1,333 Pruv exclusions are the contrast cases.
The exact JS and KD outputs differ on 305 cases.

The Pruv input variants own their text and vector payloads, and the public results use native named sums and
record vectors. The hand implementation borrows payloads and uses Rust `Result`, a map-valued parse result, and
ordered vectors of tuples. The Pruv parser keeps a real internal map and returns pairs with its flags. Both lanes
use the full catalog for patch lookup. Header dimensions are `u32` throughout. The layout of `Option<Header>`
fails in LLVM, so the Pruv entry returns `HeaderResult`. The structural differences keep performance measurements
gated.

The mutation run killed all 38 variants (36 by cases and 2 by proof). The three named witnesses caught the new
regressions in the mutated Rust lane.
