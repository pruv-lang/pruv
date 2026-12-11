# LMAP-AEH · themefile

This benchmark ports the Lair `fc7754176` theme file parser. The entry reads `theme.json` bytes and the expected ID
(an empty string omits the ID check). It returns a checked theme with ordered warnings, `format-newer`, or `load-failed`.

- `src/logic/theme-values.ts` supplies the file reader, value and background checks, font and icon references, and window
  video validation. The value table has 152 rows, including per-scheme file-kind colors, `icons.fileLabel` and
  canonical `icons.files`.
- `src/logic/theme-scene.ts` supplies scene validation. An accepted scene retains its entry, layer and ordered file
  records. The harness serializes these along with the video file, cleaned name and byte count, and the still-image range.
- The hand reads a serde_json value with `preserve_order`, `arbitrary_precision` and `unbounded_depth`. Pruv reads the
  existing parse/jstr document and uses its tape entries. In both ports, numeric index keys come first in ascending
  order. Duplicate keys keep their first position and last value.

The Pruv entry is `parse_theme_file(input: [u8], expected_id: str) -> ThemeParse ! alloc`. Its ready enum variant carries
an owned `ThemeFile` with its warnings. The hand variant owns the file and warnings as separate fields. The value entry
owns its own `Value` variant, including nested font lists. Icons, scene, video, image and optional icon source fields
remain optional in the returned records. See the implementation notes for the remaining structural differences.

## Oracle and checks

The driver checks the SHA-256 of all six complete Lair blobs before stripping TypeScript in Node. It runs the original
`parseThemeFile` and a separate variant with the following known differences:

- KD-1: invalid UTF-8 returns `load-failed`. The exact host decodes it as U+FFFD.
- KD-2: more than 128 levels of array/object nesting returns `load-failed`.
- KD-3: a UTF-16 font metadata cut at half of a surrogate pair drops that half.
- KD-4: local font names use ASCII letters and digits after trimming, with NFC omitted.

Lone surrogate escapes are outside the case set. Floats compare by bit pattern, arbitrary text by its UTF-8 bytes, maps
by entry order, and warnings by their emitted order. The driver keeps the 135 baseline fixtures and adds named file map,
video and scene cases. The Rust mutation lane includes all 26 baseline intents and four regressions tied to named fixtures.

Use Node 22.13+, Rust with an offline serde_json cargo cache, and a built release `pruvc` with proofs enabled. The Lair
source defaults to `~/Projects/lair` (or `LAIR_REPO`). Supply `--lair-copy DIR` for a copy of the six pinned files.

```sh
python3 bench/l3/themefile/run.py --lair-copy DIR --seed 1 --random 20000
python3 bench/l3/themefile/run.py --lair-copy DIR --only cases
python3 bench/l3/themefile/run.py --lair-copy DIR --only mutants
```

Timing is separate from differential runs. Use the existing `--smoke --k 5` only after the function-shape differences
reach zero.

## Release check (2026-12-11)

On the home PC Linux gate with seed 1, hand Rust, Pruv Rust and Pruv LLVM each compared 169 fixed and 20,000 random
cases with zero differences and zero exclusions. Exact JS and the KD variant differed on 1,109 cases. All 30 Pruv
Rust mutations were caught at runtime, including the four new mutations by their named fixed witnesses.
