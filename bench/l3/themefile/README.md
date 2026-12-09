# LMAP-VU · themefile

Pure port of the theme file reader from Lair commit `ef6c8adb0` (read-only source): `theme.json` from its bytes to the
checked `ThemeFile` record. Base: Pruv `da4d02af`.

Pieces (Lair `src/logic/theme-values.ts` lines unless noted):

- `parseThemeFile` 337-367, `readValues` 273-286, `readFonts` 309-324, `readIconsRef` 326-335.
- `isFontId` / `isFontName` / `isHashName` 19-23, `cleanThemeName` 30-36.
- `checkIconSource` 154-163 and `isIconPackName` / `isIconNoticeName` / `isIconLicense` 28-31 (`src/logic/icon-pack.ts`).
- Catalog constants (`src/shared/theme-catalog.ts`): `THEME_TOKENS` 40-126 (142 rows), `THEME_BG_AREAS` 130,
  `THEME_ICON_LICENSES` 207, `THEME_LIMITS` (fontFiles, fontListMax, the text caps); `ICON_NAMES.length` 153
  (`src/shared/icon-names.ts`). They are fixed constants in the port.

The host reads the file and passes its bytes and the expected id (`""` = none). Pruv reads them with pkgs/parse `parse_json`
onto the pkgs/json tape and walks it; hand Rust reads them with serde_json (features `preserve_order`, `arbitrary_precision`,
`unbounded_depth`) into a `Value`.

Copied callees (not re-ported): from [themecheck](../themecheck/) (LMAP-VL) `checkThemeValue` / `checkFont` /
`readBackground`'s field check with the color, number and text helpers; from [themeread](../themeread/) (LMAP-VT)
`versionOf`, `upgrade`, `readBackground`, the image range and the `Status` record; from [shared](../shared/) (LMAP-H) `same`.
Line numbers are in the header comments. `THEME_TOKENS` is a new fixed table (`theme_token`, `token_row`); rows 50
(`input.bg`) and 120 carry `minAlpha: 1`.

Entry: `parse_theme_file(input: [u8], expected_id: str) -> ThemeFile ! alloc` (rs/rust only, see LMAPVU-G5).

## Step 0 · design

- `ThemeParse<ThemeFile>` is the hand `enum { Ready { value, warnings }, FormatNewer, LoadFailed }`; Pruv returns one record
  with `status: Status` (LMAPVT-G1 family).
- Value maps: hand `Vec<(String, Value)>` with `Value { Text(String), Num(f64), Fonts(Vec<FontEntry>) }` in `Object.entries`
  order. Pruv `Tok { key, kind: ValKind, text, num, font_start, font_count }`: the payload rides next to the kind, and a font
  list is `font_count` rows of `ThemeFile.font_refs` from `font_start` (a Vec in a Vec element is not taken, t2b).
- `Object.entries` order: canonical array index keys (`"0"` .. `"4294967294"`) ascending first, then the rest in first-seen
  order; a repeated key keeps its first place and takes the last value (JS objects; hand `IndexMap` insert does the same, the
  index keys are moved to the front after). Pruv `members()` dedupes with a `HashMap<String, i64>` and sorts the index keys.
- Fonts: hand `Vec<(String, FontFile)>` with `notice: Notice { Absent, Null, Id(String) }`; Pruv `FontFile` holds its id and
  `notice: Notice { Absent, Null, Id }` + `notice_id`. Backgrounds: hand `Vec<(Area, Background)>`; Pruv `AreaBg` with
  `image` `""` = null. Icons: hand `Option<IconsRef { file, count, sources }>` with `IconSource { source / notice:
  Option<String> }`; Pruv `icons_file` (`""` = none), `icons_count`, `icon_sources` with `""` = absent.
- Font list items read `slice` / `trim` caps on UTF-16 units over UTF-8 (copied `units_prefix`; KD-3).
- Pruv `read_font` / `check_icon_source` push their row themselves (an `Option` of a record holding Strings returned by a
  call cannot be pushed by the caller, LMAPVT-G6). `read_icons_ref` returns an `Icons` record, as hand returns
  `Option<IconsRef>` (LMAPVU-G6 closed by GAPFIX-25: `inout String` is allowed, but the record is the hand shape). Object keys are read from the tape directly: `access::raw_span` takes value records
  only (LMAPVU-G7).

## Entry shape gaps (harness boundary, GAPS rows)

- LMAPVU-G1: `ThemeParse<ThemeFile>` is `status` + record (LMAPVT-G1 family).
- LMAPVU-G2: value maps are flat `Tok` rows with the font lists in `font_refs` (GAPFIX-15 follow-up: t2b, a Vec in a Vec
  element; an enum with payload in a Vec element, LMAPPLAN109-G1 / LMAPPLAN110-G3).
- LMAPVU-G3: `Option<String>` fields are `""` sentinels (`image`, icon `source` / `notice`, `icons_file`) and `Notice::Id`
  carries its text in `notice_id` (q3).
- LMAPVU-G4: `Option<IconsRef>` is three flat fields of `ThemeFile` (an `Option` of a record holding a Vec at the entry).
- LMAPVU-G5: rs/llvm is not built: every entry record carries f64 fields (LMAPPLAN103-G1).

## Known differences (KD)

- KD-1: bytes that are not valid UTF-8 are load-failed (Lair decodes them to U+FFFD and parses on).
- KD-2: nesting deeper than 128 arrays / objects is load-failed (pkgs/parse; the hand checks the same depth).
- KD-3: when a UTF-16 cut (`family` 120, `style` 20, `license` 40, `source` 512, the name and font item caps) ends on the high
  half of a surrogate pair the ports drop that char; JS keeps the lone half.
- KD-4: local font names. `FONT_LOCAL` is `/^[\p{L}\p{N} _.-]+$/u` after `trim().normalize('NFC')`; the oracle and the ports
  use `/^[A-Za-z0-9 _.-]+$/` with no NFC (no Unicode tables in the ports), and every code point past ASCII is a JS space for the
  trim (the copied LMAP-VL rule).
- Lone surrogate escapes (`"\ud800"`) are not generated.

## Oracle

Lair's own code: run.py checks the SHA-256 of the whole files at `ef6c8adb0` (`theme-values.ts`, `theme-catalog.ts`,
`icon-pack.ts`, `icon-names.ts`, `conversation-color.ts`), applies the KD-4 regex swap, strips the types and runs
`parseThemeFile` in Node on the case bytes decoded as UTF-8 (`JSON.parse`, a throw is load-failed). Every case is answered by
the KD spec; the oracle line reports how many cases JS and the spec disagree. Floats are compared as 64-bit patterns, texts as hex
bytes, maps in `Object.entries` order, warnings in order. Fixed cases (broken files, BOM, depth 126-130, duplicate and index
keys, every token kind, font lists of 0-6 items, fonts rows with each field bad, the text cuts with astral / 2-byte / 3-byte
tails, icon refs and sources, the format / revision / id checks) plus seeded random theme files.

## Run

Needs Node 22.13+, Rust with cargo (serde_json offline from `~/.cargo/registry`) and a built `pruvc`. Lair defaults to
`~/Projects/lair` (`LAIR_REPO`, read with `git show ef6c8adb0:<path>`) or `--lair-copy DIR` holding the five files above.

```sh
python3 bench/l3/themefile/run.py --only cases --seed 1 --random 20000
python3 bench/l3/themefile/run.py --only mutants
python3 bench/l3/themefile/run.py --smoke --k 5
```

Cells: `theme_file M` (every token once, light / dark, 4 backgrounds, 4 fonts, icons with 3 sources; 1000 calls per sample) and `theme_file L` (the same plus 2000
unknown keys, each a warning; 100 calls per sample).

## Results (2026-12-09)

- Cases (PC Linux, linuxrun slot 1, seed 1): 135 fixed + 20000 random = 20135; hand 20135 / rs/rust 20135 compared, 0
  differences (rs/llvm not built, LMAPVU-G5). JS and the KD spec disagree on 1220 cases.
  Mac check (seed 1, 3000 random): 0 differences on both lanes.
- Mutants: 26 / 26 killed (PC Linux linuxrun slot 1): 25 by cases, `icon_sources_max` by the verifier (the loop invariant
  of `read_icons_ref` no longer holds).
- Smoke (PC Linux, K=5 x 3 rounds, ratio to hand, rs/rust): `theme_file M` 1.051x (allocs 1540 vs 1440 per call, peak heap
  86121 vs 103134 B), `theme_file L` 1.103x (allocs 7566 vs 7464 per call, peak heap 717851 vs 683368 B, 1.050x); max RSS
  3276800 vs 2949120 B (1.111x). Every cell over 1.0x is a GAPS row (LMAPVU-P1, -P2, -M1); none reaches 1.5x, cause not
  traced (likely the per-member key copies of `members()` and the `own_text` copies of font / icon texts, about 100 extra
  allocations per call).
