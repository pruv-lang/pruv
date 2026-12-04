# LMAP-BP: tar header verdict and entry names (Lair @ 62c32494)

The header loop of `extractTarGz` (`src/desktop/update/untar.ts`: `text`, `octal`, `checksumOk`, the per-block verdict,
the long-name trim of `finishBody`, the four limits) and the entry-name checks of `src/desktop/update/unpack.ts`
(`hasNonAscii`, `badEntryName`, `partsOf`, `frameworksRoot`). Hand Rust first (`hand/untarhead.rs`), Pruv in the same
structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge (LMAP-O form).
Lair commit 62c324949c553ab230e0fecae43e124947299e1c (read only).

## Pieces

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `BLOCK`, `MAX_BYTES`, `MAX_ENTRIES`, `MAX_LONG_NAME` | untar.ts 11-18 | `block_size` (512), `max_bytes` (8589934592), `max_entries` (200000), `max_long_name` (4096) |
| `text(block, start, length)` | 25 | `field_text`: up to the first NUL, latin1 (byte b is U+00bb) returned as UTF-8 |
| `octal(block, start, length)` | 32 | `octal`: value >= 0, -1 unsupported (top bit set, base-256), -2 unreadable (leading spaces, trailing NUL / space cut, `/^[0-7]+$/`) |
| `checksumOk(block)` | 40 | `checksum_ok`: 1 / 0, or the octal error of the checksum field (148..156 counted as 0x20) |
| the header step of the `extractTarGz` loop | about 96-150 | `is_zero_block`, `magic_kind`, `entry_name` (private), `header_verdict` (code), and the per-field entries `header_name`, `header_size`, `body_pad`, `top_part`, `add_total`, `header_mode` |
| `finishBody` long-name trim | about 157 | `long_name_text`: trailing NULs cut, latin1 as UTF-8 |
| `hasNonAscii`, `badEntryName` | unpack.ts 25-41 | `has_non_ascii`, `bad_entry_name` (0 none, 1 odd char, 2 absolute, 3 parent, 4 odd part) |
| `partsOf` | 45-47 | `parts_of` -> bare `Vec<String>` |
| `frameworksRoot` | 58-64 | `app_name`, `frameworks_end`, `copied` (private), `frameworks_root_has` (flag entry), `frameworks_root` (bare `Vec<String>`, empty when none) |

`header_verdict(block, zeros, long_has, long_name, entries, top_has, top) -> i64`: 0 zero block, 1 end (second zero
block), 2 `L` long-name header, 3 directory, 4 file; errors -1 unsupported, -2 unreadable, -3 too large, -4 entry kind
bad, -5 top folder, -11..-14 package unsafe with reason 1..4. The host carries the loop state (`zeros`, `longName`,
`entries`, `top`, `total`) and the `t()` i18n text; `inside` (`path.relative`), `mkdir` / `open` / streams stay on the
host. Skipped as the brief says: `keyOf` / `startsWithParts` (NFC, LG-19), `checkLinkTarget` / `checkEntries` (Map,
LG-16), walks and `unpackZip`. No callee was copied from another bench folder.

Judge copy (`run.py` builds it in `work/lair`, each range's first line and sha256 asserted; whole files untar.ts 224
lines sha256[:16] 849b9f50f90b3456, unpack.ts 231 lines 98d0577d82453ae1):

| file | lines | sha256[:16] of the lines + `\n` |
|---|---|---|
| untar.ts | 2-3 (imports) | 1e039842ec2d487c |
| untar.ts | 11-58 (constants, errors, text, octal, checksumOk, inside, Body) | 2e0b1238c6de0ec5 |
| untar.ts | 64-168 (extractTarGz state, pathOf, ensureDir, header, finishBody) | 624f0b0e2e7ada98 |
| unpack.ts | 25-27 hasNonAscii | 1197a987a5e4a105 |
| unpack.ts | 29-41 badEntryName | 6f46a4db48471f00 |
| unpack.ts | 45-47 partsOf | 7911a11bb044a31f |
| unpack.ts | 58-64 frameworksRoot | 3ea1003ea9c75f94 |

Glue around them: a `t(key, params)` stand-in returning the key (with `:<problem>`), fake `mkdir` / `open` (open keeps
the mode it was given), and a `make(init)` wrapper that runs lines 64-168, sets the loop state and returns `header`,
`finishBody` and a state reader. No Electron, `node:fs` stream or zlib is loaded.

## Run

```
python3 bench/l3/untarhead/run.py --only cases     # judge (Node) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/untarhead/run.py --only mutants   # root.pruv mutants on rs/rust
python3 bench/l3/untarhead/run.py --only perf      # M / L cells, hand and Pruv rounds alternate
options: --seed N --random N --rounds N --cells M,L --lair-copy DIR (holds src/desktop/update/*.ts) --no-verify
```

Without `--lair-copy` the sources come from `git -C /Users/spica4345/Projects/lair show 62c32494:<path>`.

## Structure

`check_structure` compares `fn` names in file order: 26 in root.pruv, 26 in the hand, same names in the same order
(diff 0). Design choices kept in both: `& 0o111` is written as `% 2` digits of the octal mode (Pruv has no bitwise
ops); `copied` / `app_name` exist because a `vec_get` element can only be passed straight to a fn; constants are fns
but the hot loops compare literals directly (STR-LIT-1).

## Intent, bug, accident

- Intent (ported as is): a signed or base-256 checksum is not accepted (only the unsigned sum); base-256 size / mode is
  unsupported; a 12-digit octal (up to 8^12-1) fits i64; latin1 bytes are mapped to U+0080..U+00FF and handed on as
  UTF-8; `badEntryName('')` is odd part; an empty prefix is the same as no prefix; a GNU magic ignores the prefix field.
- Checked equal, no KD: `frameworksRoot` reads UTF-16 length while the port reads byte length; `.app` is ASCII so
  `length > 4 && endsWith('.app')` gives the same answer on every input.
- Bug / accident: none found. No KD rows, so no spec judge was needed.

## Results (Mac, 2026-12-04)

- Cases: 12,900 (seed 1; 6,000 random; K 1, T 351, O 806, C 56, H 9,207, B 324, N 2,148, P 7). Header outcomes: D 388,
  F 645, L 94, Z 2, entryAbsolute 499, entryKindBad 847, entryOddChar 646, entryOddPart 531, entryParent 461,
  tarTooLarge 243, tarTopFolder 643, tarUnreadable 2,020, tarUnsupported 2,188. rs/rust 0 and rs/llvm 0 unexplained
  differences (hand and Pruv).
- Mutants 20/20 killed: 16 detected by cases, 4 rejected by the verifier (`text_no_nul_cut`, `octal_digit_eight`,
  `checksum_raw_field`: invariant_preserved; `total_equal`: ensures).
- Perf (Mac only, PC remeasure owed; Linux lane off by user order). Median ns per round, hand and Pruv rounds alternate,
  ratio = Pruv / hand, allocations per round equal in every cell. Mac load 5-14 during the runs.

| cell | rs/rust | rs/llvm |
|---|---|---|
| header M (1 block x 1000) | 0.878 | 0.878 |
| header L (10,000 blocks) | 0.867 | 0.867 |
| names M (1 name x 1000) | 1.002, 0.940, 1.014, 1.000 (4 runs) | 1.006, 1.032, 1.027, 0.872 (4 runs) |
| names L (10,000 names) | 0.972 | 0.987 |

  names M is open, not closed: the generated Rust of `bad_entry_name` / `parts_of` is the hand's loop with unchecked
  indexing and the same allocations, and runs swing 0.87-1.03 on the loaded Mac; the PC remeasure decides it. No cell
  is over 1.05, so no LG-LLVM-8 / LMAPBD-P1 row is cited.
