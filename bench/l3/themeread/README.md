# LMAP-VT · themeread

Pure port of the theme file readers from Lair commit `ef6c8adb0` (read-only source): the theme state file and the
background targets file, from their bytes to the checked records. Base: Pruv `da4d02af`.

Pieces (Lair `src/logic/theme-values.ts` lines):

- `isObject` 256, `upgrade` 260-268 (the empty `MIGRATIONS` table), `versionOf` 269-271.
- `isImageRange` 285-286, `readBackground` 288-303.
- `parseThemeState` 369-378, `parseTargetsFile` 380-395.
- Catalog constants (`src/shared/theme-catalog.ts`): `THEME_TARGET_KINDS` 132, `THEME_BG_DEFAULT` 174, `THEME_LIMITS.maxThemes` /
  `targetItems` 164 / 179, `THEME_FORMAT_VERSION`, `THEME_TARGETS_FORMAT`. They are fixed constants in the port.

The host reads the file and passes its bytes (`readFile` + `JSON.parse` in Lair). Pruv reads them with pkgs/parse
`parse_json` onto the pkgs/json tape and walks it with pkgs/access; hand Rust reads them with serde_json (features
`preserve_order`, `arbitrary_precision`, `unbounded_depth`, built offline from the local cargo registry) into a `Value`.

Copied callees (not re-ported): from [themecheck](../themecheck/) (LMAP-VL) the text helpers (`fold`, `push_text`,
`units_over`, `units_prefix`, the JS trim set, `is_theme_id`, `is_image_name`, `coerce_position_text`, `integer`) and the f64
block (`coerce_number_text`, `bg_opacity_max`, `round_bg_opacity`, `check_background_fields` with its types); from
[shared](../shared/) (LMAP-H) `same` / `is_target_host` / `is_target_ref`. Line numbers are in the header comments.

Entries: `parse_theme_state(input: &[u8]) -> StateParse` (text part, every lane); `parse_targets_file(input: &[u8]) ->
Targets` (f64 part, after the marker line in root.pruv; rs/rust only).

## Step 0 · design

- `ThemeParse<T>` is `enum { Ready { value, warnings }, FormatNewer, LoadFailed }` in hand Rust. Pruv returns a record with a
  `Status` enum next to the value (`StateParse { status, active, order }`, `Targets { status, revision, items, warnings }`):
  an entry enum with record / Vec payloads is not taken (LMAPPLAN108-G1 family). `parseThemeState`'s warning list is always
  empty, so `StateParse` has none.
- Theme state: `active: Option<String>`, `order: Vec<String>` (first-seen order, at most 20; the duplicate check is a linear
  search over at most 20 kept ids).
- Target item: hand `TargetItem { host, kind: TargetKind, id, bg: Background { bg: Bg, range: Option<ImageRange> }, seen_at }`
  with `Bg.image` / `Bg.source` as `Option<String>`. Pruv flattens it (`Item { host, kind, id, image, opacity, fit, position,
  blur, range: Option<Range>, source, seen_at }`): a Vec element record at the entry takes neither a nested record with f64
  fields (LMAPPLAN110-G1 / GAPFIX-15) nor an `Option<String>` field (q3). `image` is always set (an item without an image is
  dropped by `readBackground`), `source` is `""` when absent (LMAPVT-G2).
- `ImageRange { lo: u8, hi: u8 }`. A channel is read as `Option<i64>` (0..=255 in its ensures) and turned into `u8` at the
  record: `Option<u8>` is not a type argument before P11.
- Numbers: the token text read with Rust's correctly rounded `str::parse::<f64>` (as `JSON.parse`; `1e400` is +inf). Revision
  is `Math.max(0, Math.trunc(r))` = `floor(r)` for `r >= 1`, else 0 (+inf stays +inf).
- `seenAt.slice(0, 40)`: UTF-16 unit cut on UTF-8 (copied `units_prefix`; KD-3).
- Pruv `read_item` pushes the item into `items` itself (hand returns `Option<TargetItem>`): an `Option` of a record holding
  Strings that a call returns cannot be pushed by the caller (type/foreign_move).
- A moved-out `Option<String>` field (`image`) is restored with a call (`no_text()`): a `None` literal is not a restore.
- `upgrade` walks the empty migration table: `versionOf` already demands `>= 1`, so every record that reaches it comes back
  unchanged; the port keeps the `< 1 => null` branch.

## Entry shape gaps (harness boundary, GAPS rows)

- LMAPVT-G1: `ThemeParse<T>` is a `Status` + value record in Pruv (LMAPPLAN108-G1 family).
- LMAPVT-G2: target items are flat records with `source: String` (`""` = none) instead of `bg: Background` with
  `Option<String>` (LMAPPLAN110-G1 / GAPFIX-15 nested record, q3 `Option<String>` in a Vec element).
- LMAPVT-G3: `parse_targets_file` is rs/rust only (f64 entry fields, LMAPPLAN103-G1); rs/llvm prints `skip` for `T` cases.
- LMAPVT-G4: the rs/llvm entry returns its ABI records (`PruvOption`, `PruvOwned<PruvText>`), not `Option<String>` /
  `Vec<String>`; the harness reads them as they are.

## Known differences (KD)

- KD-1: bytes that are not valid UTF-8 are load-failed. Lair's `readFile(..., 'utf8')` turns them into U+FFFD and parses on;
  the ports read bytes.
- KD-2: nesting deeper than 128 arrays / objects is load-failed (pkgs/parse; the hand checks the same depth before serde_json,
  whose own limit stops one level earlier). `JSON.parse` has no limit.
- KD-3: when `seenAt.slice(0, 40)` ends on the high half of a surrogate pair the ports drop that char; JS keeps the lone half.
- Lone surrogate escapes (`"\ud800"`) are not generated: JS keeps them, pkgs/jstr makes U+FFFD, serde_json refuses the file.

## Oracle

Lair's own code: run.py checks the SHA-256 of the exact line ranges at `ef6c8adb0` (`theme-catalog.ts` 128-200;
`theme-values.ts` 18-27, 85-98, 218-271, 285-303, 369-395), Node strips the types and runs them on the case bytes decoded as
UTF-8 (`JSON.parse`, a throw is load-failed). Every case is answered by the KD spec; `--count` reports how many cases JS and the
spec disagree. Floats are compared as 64-bit patterns, `seenAt` as hex bytes. Fixed cases (broken files, BOM, trailing text,
duplicate keys, escapes, depth 126-130, the 20 / 200 cuts, `seenAt` cut at 37-43 units with astral / 2-byte / 3-byte tails)
plus seeded random state and targets files (raw number tokens such as `1e400`, `-0`, `1.0`, every background field's good and
bad values, ranges, sources, bad items).

## Run

Needs Node 22.13+, Rust with cargo (serde_json offline from `~/.cargo/registry`), a built `pruvc` and clang. Lair defaults to
`~/Projects/lair` (`LAIR_REPO`, read with `git show ef6c8adb0:<path>`) or `--lair-copy DIR` holding
`src/logic/theme-values.ts` and `src/shared/theme-catalog.ts` at the pinned commit.

```sh
python3 bench/l3/themeread/run.py --only cases --seed 1 --random 20000
python3 bench/l3/themeread/run.py --only mutants
python3 bench/l3/themeread/run.py --smoke --k 5
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust.
Cells: `theme_state M` (200 order entries, every lane), `targets_file M` (200 items) and `targets_file L` (2000 items, cut at
200 after the walk) (hand and rs/rust).

## Results (2026-12-09)

- Cases (PC Linux, linuxrun slot 1, seed 1): 80 fixed + 20000 random = 20080; hand 20080 / rs/rust 20080 / rs/llvm 6694 compared
  (T cases skipped on rs/llvm, LMAPVT-G3), 0 differences. `--count`: JS and the KD spec disagree on 67 cases.
- Mutants: 21 / 21 killed by cases (PC Linux linuxrun slot 1). `version_min` as `x >= 0.0` was an equivalent mutant (`upgrade`
  refuses every version below 1) and was replaced by `x > 1.0`.
- Smoke (PC Linux, K=5 x 3 rounds, ratio to hand): `theme_state M` 0.591x / 0.617x (rs/rust / rs/llvm), `targets_file M` 0.427x,
  `targets_file L` 0.312x (rs/rust); max RSS 0.666x / 0.294x. No cell over 1.0x. The hand builds a serde_json `Value` tree
  (`preserve_order` maps) before it walks; Pruv walks the flat pkgs/json tape, which is where the gap comes from.
