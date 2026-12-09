# LMAP-WC · themerefs

Pure port of the theme package reference rewrite and the license rows in `src/logic/theme-package.ts` from Lair commit `9c8d6e0f8` (read-only source): `rewriteThemePackageReferences` (235-260: font file entries renamed to their font id, the package font map rebuilt, background images renamed or dropped), `rewriteThemePackageIconSource` (262-266) and `rebuildThemePackageLicenses` (268-278). Base: Pruv `6251a64c` (on `e5d70398`).

## Step 0 · design

- The host's `ThemePackageReferences` Maps come in as ordered lists: `images: [ImageRef { name, file, range }]`, `fonts: [FontRef { file, id, font }]`, `notices: [NoticeRef { name, file }]`, in `Map.set` order. Lookups build a `HashMap<&str, usize>` once per call, a later duplicate key wins (JS `Map.set`).
- Value maps are `Vec<(String, Value)>` in `Object.entries` order (`Value { Text, Num, Fonts(Vec<FontEntry>) }`, as [themefile](../themefile/)). `rewrite` edits them in place: a font list whose file entries all resolve keeps its place with each file entry renamed to the font id; any unresolved entry drops the key.
- `fonts[entry.id] = entry.font` is an ordered list plus a per-id slot: first place kept, last value wins. Slots store ref indices and the `FontDef` rows are built once at the end.
- Backgrounds are `Vec<AreaBg>` walked in `THEME_BG_AREAS` order (window, sidebar, chat, panel); a `Target` row is dropped (not in the catalog list). `image` `None` or `""` keeps the row; a found image replaces `image` and replaces `range` only when the ref has one; a missing image drops the row. Area backgrounds hold no `source` (theme-values.ts:231 removes it).
- `rewrite_icon_source(source, notices)`: `notice` becomes the found file name when the notice is non-empty, found and the file is non-empty; otherwise `None` (TS removes the key).
- `rebuild_licenses(fonts, icons) -> Vec<License>`: font rows first (`notice` path from the font id when `font.notice` is a non-empty id, no `count`), then one row per icon source (`count: Some(icons.count)`, `source ?? ""`, license text from the `IconLicense` enum).
- Copied callees and types: `notice_path` / `NoticeKind` from [themepkg](../themepkg/) (this copy reserves the exact length before the pushes, hand and Pruv alike; the first smoke run had `licenses` at 1.6x from the growing String), the font, icon and value types from [themefile](../themefile/).
- `rewrite_icon_source` does one lookup per call, so it walks the notice refs from the end (the last `Map.set` of a name wins) instead of building a map (a per-call map made `icon_source S` 2.1x on rs/rust).
- Differences from the hand (language gaps, see `GAPS.md`): values are `Vec<Pair>` with `kind` + payload fields (LMAPPLAN108-G1 / LMAPVU-G2; the harness converts at the boundary); the per-id slot `Vec<Option<usize>>` is split into `seen: Vec<bool>` + `slot: Vec<usize>` (LMAPWC-G1); `rebuild_licenses` checks its length bound itself and calls a private `licenses` that carries the `requires` (LMAPWC-G2, rs/llvm internal error on a `requires` entry with an `Option<record with String>` param); `retain_mut` is a `while` with `vec_remove`, and `notice_path` calls sit behind runtime length guards.

Entries: `rewrite_refs`, `rewrite_icon_source`, `rebuild_licenses` (and the copied `notice_path`).

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges of `theme-package.ts` at `9c8d6e0f8` (231-233 `createThemePackageReferences`, 235-260, 262-266, 268-278), strips the types and runs them with `THEME_BG_AREAS` stubbed (see the top of `judge.mjs`). Cases are fixed grids (same id in two files, missing files, every image state per area, every notice state) plus seeded random cases. Value keys are never array-index-like (Lair token names) and font ids are 16 hex characters, so `Object.entries` keeps insertion order; the cases include all-digit ids and keys such as `01`, `4294967295`.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show 9c8d6e0f8:<path>`) or `--lair-copy DIR` holding `src/logic/theme-package.ts` at the pinned commit.

```sh
python3 bench/l3/themerefs/run.py --only cases --seed 1 --random 10000
python3 bench/l3/themerefs/run.py --only mutants
python3 bench/l3/themerefs/run.py --smoke --k 5
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust. Calls that take their input by value (`rewrite_refs`, `rewrite_icon_source`) build each batch of inputs outside the timed span and drop the results outside it too.
