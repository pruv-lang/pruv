# Theme apply

Hand Rust and verified Pruv ports of Lair commit `8bd72631`.

| Lair source | Port |
| --- | --- |
| `theme-values.ts` color grammar and byte conversion | `parse_color` |
| `theme-values.ts` CSS rendering and asset routing | `css_value`, `asset_url` |
| `theme-apply.ts` scheme merge, derived colors, backgrounds, other terminal palette and allowlist | `theme_vars`, `is_apply_var` |
| `theme-apply.ts` apply metadata | `theme_attrs`, `terminal_font`, `color_key`, `icon_set_code`, `icon_scale_present` |
| `theme-fonts.ts`, `theme-catalog.ts`, and `conversation-color.ts` | Fallback strings and fixed lookup functions in catalog order |

## Running

Use Node 22.13 or later, Python 3.9 or later, Rust, Clang with LLVM IR support, Z3, and a built Pruv compiler. `PRUVC_RS` selects the compiler and `CLANG` selects Clang. The runner defaults to both back ends. Without `--lair-copy` it reads the pinned commit with `git show` from `LAIR_REPO` (default `~/Projects/lair`) into a temporary directory; `--lair-copy DIR` reads `DIR/src` instead. Build intermediates and proof caches are temporary directories under this benchmark.

```sh
PRUVC_RS=/path/to/pruvc python3 bench/l3/themeapply/run.py --lair-copy /path/to/lair-checkout
PRUVC_RS=/path/to/pruvc python3 bench/l3/themeapply/run.py --seed 7 --random 600 --backend llvm --bench 2
```

The judge pins the exact source lines for the five TS files with SHA-256 and executes the extracted code after Node strips its types. Tests cover every entry, including the full CSS allowlist and all 512 combinations of attribute flags. Six single-site mutants cover rounding, units, layer precedence, fit and terminal key selection. The smoke cells are `parse_color-M` (hex and RGB mix), `theme_vars-L` (full table with overrides and all four backgrounds), and `asset_url-M`. Benchmarks alternate Rust and Pruv order per round and include the generated entry ABI.

## Host boundary

- The host reads and validates the file. It handles null-file defaults, revision, theme ID and icon pack count passthrough, JSON serialization and JavaScript number-to-string conversion. It checks the color value's type and converts the returned alpha byte to a fraction by dividing by 255.
- Tokens use validated value types. Colors and enums are strings, lengths and numbers are numbers, and fonts are lists of up to four names. Values use parallel arrays. Layer codes are 0 common, 1 light and 2 dark. Send common entries first, then light, then dark. Value codes are 0 string, 1 integer, 2 non-integer number as host text and 3 font list. Font start/count refer to the local/file flags and UTF-8 names. The entries take no per-element precondition: a token row whose font start/count does not describe at most four existing names is skipped at run time, in both ports.
- Background arrays have four entries in window, sidebar, chat, panel order. Empty image names skip the area. Fit codes are 0 cover, 1 contain, 2 tile, and 3 center. Other codes use cover. Opacity and blur use host number text. Asset kind codes are 0 image, 1 font, 2 target, and 3 icons. Scheme codes are 0 light and 1 dark.
- Attribute bits from low to high are layers, window image, title, text, set image (chat), sidebar image, and panel image. The host supplies four image flags and presence flags for sidebar/pane titles and UI/body/mono text scales.
- The host passes one JSON string per key from `JSON.stringify([values[key], light[key], dark[key]])`. Repeated keys carry the same JSON. The judged shape admits up to 1,024 keys for `color_key`, up to 4,096 bytes each for keys, JSON, asset names, theme IDs and background blur text, and up to 65,536 bytes for scalar CSS text or font names. String limits cover the validated domain and bound builder arithmetic.

## Known differences

- **KD-1.** CSS function colors recognize ASCII whitespace bytes 9 through 13 and 32. The original uses Unicode trim and whitespace matching. Four contrasting inputs use a separate ASCII grammar check.
- **KD-2.** The terminal color key sorts UTF-8 bytes. JavaScript sorts UTF-16 code units. An astral character sorts after U+E000 in the port and before it in the original. The judge independently sorts with `Buffer.compare` for that case.

## Implementation notes

Both parsers scan UTF-8 bytes with `u8` and `usize`. Decimal arithmetic uses integer micro units. Both ports build two maps with borrowed keys and later-wins indexes. The token functions expand the catalog constructors, area borders, code keys and both conversation color lists into fixed lookups. Output names never collide, so the flat list needs no deduplication. The second palette contributes only `--term-` names. The color key uses insertion sort over indexes and skips adjacent duplicates when joining.

The two ports use the same function order, loops, temporary buffers and borrowed fields. Pruv map values and the color-key sort indexes use `i64` at the collection boundary. The String builder uses explicit moves where Rust can update a local in place.

- LG-26 is avoided by the specified integer representation. LG-25, LMAPFM-P1 and LMAPFN-P1 apply to reserve and builder performance. These cells use ordinary pushes.
- LMAPCA-G1 and LMAPFA-G1 apply to borrowing `Vec<String>` elements. Each element is passed directly to a helper. LMAPEZ-C1 excludes element-wise string length requirements from the entry checks. LMAPAM-P1 is covered by the flat parallel arrays.
- LGRECOUT-L1, LMAPDD-G1 and LMAPEA-G1 concern String-valued collections or aggregate results. This port uses scalar map values, a scalar-field color record and owned String outputs. LMAPGI-G1, LMAPGN-G1 and LMAPGS-E1 concern text entries and borrowed views. The harness uses the generated entries. LMAPEK-P1 and LMAPGF-P1 may affect the cost of `Vec<String>` at an entry boundary. The theme-vars benchmark includes that cost.

Compiler diagnostics encountered during the port:

- `a str value here must come from a string literal, copy(), substr() or a function call`
- `subview(...) is only allowed as a direct argument to a non-inout array parameter of a function call`
- ``crate::token_key returns a static text view; bind it with `let x: str = crate::token_key(..);` and read x only by borrowing``
- `expected str, found String`
- `str values cannot be compared with ==`
- ``a value `if` is not allowed in a contract``
- `solver gave up proving precondition of crate::pair (line 712) in crate::derived_rgb (timeout)`

The table lookups return static literals. The key lookup takes a borrowed `str`, String places are passed to Pruv helpers, and length bounds discharge the builder and vector append obligations.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 1.5-2.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | parse_color-M | 0.849 (0.835-0.855) | at or under hand |
| rs/rust | theme_vars-L | 1.008 (1.006-1.021) | over hand in every run |
| rs/rust | asset_url-M | 0.995 (0.987-1.008) | noise band (under median) |
| rs/llvm | parse_color-M | 1.025 (1.016-1.033) | over hand in every run |
| rs/llvm | theme_vars-L | 0.696 (0.693-0.722) | at or under hand |
| rs/llvm | asset_url-M | 0.949 (0.932-0.952) | at or under hand |
