# LMAP-VL · themecheck

Pure port of the theme value checks from Lair commit `b62841135` (read-only source): name and id formats, theme names,
import names, CSS color and number / position coercion, the token value check, background field checks and the image
header sniff. Base: Pruv `90a050e2` (worktree HEAD `cc5d4442`).

Pieces (Lair `src/logic/theme-values.ts` lines):

- `isThemeId` / `isHashName` / `isImageName` / `isFontName` / `isFontId` 18-23, `cleanThemeName` 30-35, `themeImportName` 38-46.
- `rgbFunctionToHex` 54-84, `coerceNumberText` 86-91, `coercePositionText` 93-98, `formatColor` / `normalizeColor` 111-114.
- `contrastRatio` / `contrastOfRgba` 127-138 (hand Rust only, see gaps).
- `checkFont` 147-166, `checkThemeValue` 169-195, `checkThemePatch` 199-209 (hand Rust only, see gaps).
- `bgOpacityMax` / `roundBgOpacity` 219-222, `checkBackgroundFields` 228-252, `imageHeader` 399-425.
- Catalog constants (`src/shared/theme-catalog.ts`): background fits / positions / opacity / blur 136-137, 153-155, `THEME_LIMITS`
  (nameMax 40, fontLocalNameMax 64, fontListMax 4) 163-195, font / image extensions 198, 200. They are fixed tables in the port.

Copied callees (not re-ported): `parseColor` with its rgb()/hex grammar from [themeapply](../themeapply/) (root.pruv 2-181, hand
4-130), the UTF-16 unit / JS trim / ASCII fold helpers from [actgate](../actgate/) (`units_over`, `units_prefix`, `space_width`,
`space_before`, `trim_start`, `trim_end`, `fold_at`, `push_text`), and `compositeOver` / `luminance` from
[themeratio](../themeratio/) (hand only).

Entries: `is_theme_id`, `is_image_name`, `is_font_name`, `is_font_id`, `clean_theme_name`, `theme_import_name`,
`rgb_function_to_hex`, `normalize_color`, `coerce_position_text`, `image_header` (text part, every lane); `coerce_number_text`,
`bg_opacity_max`, `round_bg_opacity`, `check_theme_value`, `check_background_fields` (f64 part, after the marker line in
root.pruv; rs/rust only). Hand Rust adds `contrast_ratio` and `check_theme_patch`.

## Step 0 · design

- `unknown` values become a JS type tag. Hand Rust: `Val<'a> { Absent, Text(&str), Num(f64), List(&[FontItem]), Other }`. Pruv:
  `Val` is a plain enum and the payloads ride beside it (`text`, `num`, `items`), because an entry enum cannot carry String / f64
  payloads (LMAPPLAN110-G3).
- `ThemeCheck` is `Result<Value, Reject>` in hand Rust; Pruv returns a `Check` record (`reject: Option<Reject>` plus `text` /
  `num` / `fonts`) because a Result payload cannot hold a String or a Vec.
- Regexes are byte walks. `FONT_LOCAL` (`[\p{L}\p{N} _.-]`) checks ASCII bytes in the port and rejects interior non-ASCII JS
  whitespace; the host gives one bool per local font name (`letters`: every non-ASCII code point is `\p{L}`, `\p{N}` or JS
  whitespace) after NFC normalization (`normalizeLocalFontName`'s `.normalize('NFC')` is host work; trim and length are in the port).
- Font file ids (`fontFiles` record) are a `Vec<String>` searched linearly (at most 4 lookups per value).
- Length checks count UTF-16 units from UTF-8 bytes (copied `units_over` / `units_prefix`).
- `checkBackgroundFields` returns the new background. In Pruv `Bg` has no `image` / `source`: a record with `Option<String>`
  fields is refused at an entry and inside a Result payload, so the host keeps `image` and keeps `source` only for a `target`
  background (the JS `delete bg.source` rule).
- `imageHeader` widths / heights are `u32` in hand Rust and `i64` in Pruv (P11: no u32 shifts with facts).
- `rgb_function_to_hex` reuses `parse_color` (the copied grammar is exactly RGB_FN + NUM + the channel / alpha rules) and only
  refuses `#` texts and the empty text, which RGB_FN never matches.

## Entry shape gaps (harness boundary, GAPS rows)

- LMAPVL-G1: `check_theme_value` / `check_background_fields` take the flattened `Val` + payloads (Pruv) instead of `Val<'a>`.
- LMAPVL-G2: `check_theme_patch` is hand only (owned `(String, Value)` records inside Vec / Result).
- LMAPVL-G3: `contrast_ratio` is hand only (no f64 power builtin, LMAPRA-G1).
- LMAPVL-G4: `Bg` without `image` / `source` (host keeps them).
- LMAPVL-G5: the f64 part is rs/rust only (LMAPPLAN103-G1); rs/llvm prints `skip` for those operations.
- LMAPVL-G6: `Header` width / height are `i64` in Pruv, `u32` in hand Rust.

## Known differences (KD)

- KD-1 (inherited from themeapply): the rgb()/rgba() grammar trims and splits on ASCII whitespace (bytes 9-13 and 32); JS uses
  Unicode `trim` and `\s`. The judge spec swaps the five `trim` / `\s` uses inside `rgbFunctionToHex` for ASCII ones.
- KD-2: `themeImportName` compares names with ASCII case folding; JS `toLocaleLowerCase` folds all of Unicode. The judge spec
  swaps the two `toLocaleLowerCase()` calls for an ASCII lower.

## Oracle

Lair's own code: run.py checks the SHA-256 of the exact line ranges at `b62841135` (`conversation-color.ts` 5, 9;
`theme-catalog.ts` 10-124, 130, 136-137, 153-155, 162-195, 198, 200; `theme-values.ts` 14-15, 18-23, 30-46, 49-138, 141-209,
219-252, 398-425), Node strips the types and runs them. Every case is answered by the KD spec; `--count` reports how many cases
JS and the spec disagree. Token rows come from the real `THEME_TOKENS` table (plus synthetic rows for the `?? 0` / `?? 0.01`
defaults). Floats are compared as 64-bit patterns; contrast ratios (hand only) may differ by up to 8 ULP (`pow`, as in
themeratio). Fixed grids (id formats, KD colors, opacity rounding at .5 boundaries, one value per token row) plus seeded random
cases.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with
`git show b62841135:<path>`) or `--lair-copy DIR` holding `src/logic/theme-values.ts`, `src/shared/theme-catalog.ts` and
`src/shared/conversation-color.ts` at the pinned commit.

```sh
python3 bench/l3/themecheck/run.py --only cases --seed 1 --random 20000
python3 bench/l3/themecheck/run.py --only mutants
python3 bench/l3/themecheck/run.py --smoke --k 5
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.
Cells: `rgb_position M`, `image_header M`, `import_name L` (every lane), `coerce_number M`, `check_value M`, `background M`
(hand and rs/rust).

## Results (2026-12-09)

- Cases (PC Linux, linuxrun, seed 1): 425 fixed + 20000 random = 20425; hand 20425 / rs/rust 17759 / rs/llvm 9534 compared
  (the rest is skipped by lane, see LMAPVL-G2 / G3 / G5), 0 differences. `--count`: JS and the KD spec disagree on 309 cases.
- Mutants: 35 / 35 killed (PC Linux linuxrun slot 4; 34 by cases, `jpeg_size` by the verifier).
- Smoke (PC Linux, K=5, ratio to hand): `rgb_position M` 1.128x / 1.251x, `image_header M` 1.105x / 1.141x, `import_name L`
  1.207x / 1.202x (rs/rust / rs/llvm); `coerce_number M` 0.545x, `check_value M` 1.029x, `background M` 0.217x (rs/rust);
  max RSS 0.875x / 0.812x. Cells over 1.0x are GAPS rows LMAPVL-P1..P7.
