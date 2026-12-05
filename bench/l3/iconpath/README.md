# LMAP-GY icon attribute value checks

Ports the decision half of Lair `src/logic/icon-pack.ts` (tables from `src/shared/theme-catalog.ts`) at commit
`16373fdf`.

Pieces: `pack_name_ok`, `notice_name_ok`, `license_ok`, `element_ok`, `attr_code`, `root_attr_ok`,
`icon_source_bytes`, `icon_elements`, `icon_max_depth`, `number_ok`, `number_list_count`, `path_data_ok`,
`transform_ok`, `attr_ok`, `el_step`, `view_box_ok`, `src_ok`.

The host keeps `unknown` object walking, record building (`readIconPack`, `checkAttrs`), `isIconName` set
membership and JSON.

`hand/iconpath.rs` and `root.pruv` walk borrowed UTF-8 with byte cursors in the same order and allocate nothing.
The number scan records the decimal order of the first non-zero digit and whether the value is a bare power of ten,
so range checks need no float parse. The exponent saturates above the Pruv string length cap.

`judge.mjs` asserts the pinned TypeScript lines one by one and runs them in Node. Element trees are walked in
preorder with `el_step` and compared with `checkEls` and its remaining budget.

## Run

Needs Node 22.15+, Python 3 and rustc; the full run also needs `pruvc-rs` (`PRUVC_RS`) and clang.

```sh
python3 bench/l3/iconpath/run.py --lair-copy /path/to/lair --only cases --hand-only
python3 bench/l3/iconpath/run.py --lair-copy /path/to/lair --only cases
python3 bench/l3/iconpath/run.py --lair-copy /path/to/lair --only mutants
python3 bench/l3/iconpath/run.py --only perf
```

`--lair-copy` holds the two pinned source files at their original paths; without it `git show` reads the local
Lair repository. Without `--only`, cases, mutants and perf all run. Perf cells: L checks one 16 KiB path 256 times;
M makes 1,000,000 short `attr_ok` calls (smoke only).

## Known differences (spec judge)

- Only ASCII whitespace (9-13, 32) separates values; Lair also accepts Unicode spaces (NBSP, EM SPACE, BOM).
  Length limits count UTF-8 bytes (equal to UTF-16 units for every accepted input).
- Ranges are compared as exact decimals. Lair rounds to f64 first, so it accepts `1000000.00000000001`,
  opacity `1.00000000000000001` and `-1e-400` for non-negative attributes; the port rejects them.
