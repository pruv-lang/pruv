# bench/l3/fontfile (LMAP-AH): font file reading

For the current 83dad069e shadow port, see [shadow/README.md](shadow/README.md). The historical LMAP-AH benchmark below retains its original pin and expectations.

Lair source: /Users/spica4345/Projects/lair at commit **657ef63e**, file `src/logic/font-file.ts`. The Lair repo is read only; `run.py` reads the file with `git show`.

## Pieces
| Lair (src/logic/font-file.ts) | Port (hand/fontfile.rs = root.pruv) |
|---|---|
| `sniffFont` | `sniff_font` gives an i64 kind: ttf 0, otf 1, woff2 2, null -1 |
| `readName` (Mac Roman and UTF-16BE decoders, family pick, `.trim()`) | `mac_roman`, `utf16be`, `is_space`, `trim_ascii`, `read_name` (private) |
| `readFontInfo` | `read_font_info` entry, returning `FontInfo { family: String, weight, italic }` by value (R-6f-16) |
| `sfntTables` | `sfnt_tables` gives `FontTables` with `has_*`, `*_at`, `*_len` for name and OS/2 |
| `woff2Layout` (base128, known tag index, transform rule) | `base128` over an `inout Cursor`, `tag_class_at`, `tag_class_of`, `woff2_layout` (private), with the entries `woff2_ok`, `woff2_data_at`, `woff2_data_length`, `woff2_count`, `woff2_table(i, f)` |

There is no IO; the file only reads bytes. The `FontTables` input of `readFontInfo` becomes two has flags plus two byte arrays.

## How to run
```
python3 bench/l3/fontfile/run.py --only cases     # Node judge vs hand and Pruv on rs/rust and rs/llvm
python3 bench/l3/fontfile/run.py --only mutants   # 13 string mutants of root.pruv
python3 bench/l3/fontfile/run.py --only perf      # M = 1e4, L = 1e6 cells vs hand
```
- `--pruvc PATH` (or `PRUVC_RS`) picks a pruvc-rs binary.
- `--lair-copy DIR` is for lanes without the Lair repo, such as the PC lane. DIR holds `src/logic/font-file.ts` at 657ef63e.
- `--seed` defaults to 1. `--random` defaults to 3000 random cases on top of the boundary grid.
- Output goes to `work/`, which is ignored.
- `judge.mjs` imports font-file.ts as written; its only import is `import type`, so Node strips it along with the types.

## Design choices (existing gaps)
- **LG-3:** a view result cannot cross an entry, so `sfnt_tables` returns offset and length, not sub-arrays.
- **LG-5:** there are no module-level tables, so `KNOWN_TAGS` (63 names) is a local array inside `tag_class_at` and `tag_class_of`.
- **LG-10 family:** an optional field becomes a has flag plus a value.
- **LG-11 family:** `Option<Woff2Layout>` holds a Vec and cannot cross an entry. The entries are an ok flag and one entry per field. `woff2_table(b, i, f)` gives class 0/1 (`name` or not), then offset, then length.
- **LMAPAH-G1 (closed by R-6f-16, LG-REC-OUT 2026-12-04):** `read_font_info` is one entry that returns `FontInfo` with its owned
  `String` by value, as the hand port does. With LG-OWNOUT, cases and performance runs use this entry on both back
  ends. Perf `family` reads `read_font_info(..).family`.

## Intent / bug / accident
- **Intent:**
  - sniff: wOF2 is woff2; OTTO is otf; `00 01 00 00` and `true` are ttf; anything else is null.
  - readName: at most 512 records; platform 3 encodings 0, 1 and 10 decode as UTF-16BE, and platform 1 encoding 0 as Mac Roman. Name ID 16 wins over 1, and Windows wins over Mac for the same ID. The result is trimmed.
  - weight comes from OS/2 `usWeightClass` when that is within 1..1000, else 400. italic is fsSelection bit 0.
  - sfntTables: a record is taken only if `offset + length <= bytes.length`.
  - woff2Layout: base128 is at most 5 bytes, has no leading 0x80, and fits in 32 bits. glyf and loca use transform version 0 as "transformed"; every other tag uses a non-zero version. A transformed table reads a second base128.
- **Bug, KD-1 (Unicode trim):** `.trim()` also strips Unicode white space (U+00A0, U+2000-200A, U+3000, U+FEFF, ...) that comes out of the decoders. The port trims ASCII 9..13 and 32 only. That matches the stated rule "strip the padding fonts put around names", not the incidental JS behaviour. The judge keeps a spec copy of the file with that one line replaced and prints both answers per case. The expected answer is the spec answer. 209 cases differ between ts and spec, all of them I cases.
- **Accident, not a difference:** a lone UTF-16 surrogate becomes U+FFFD in the port. Node's UTF-8 encoding of the JS string also gives EF BF BD, so the outputs match byte for byte.

## Structure (hand vs Pruv)
The generated Rust has the same functions, loops, branches and allocation spots as the hand port. The differences are spelling only:
- Hand uses a `[u32; 128]` Mac Roman table and `char::from_u32`; Pruv uses `[i64; 128]` and `push_char`.
- Hand writes the Mac Roman loop as `for`; Pruv writes it as `while`.
- Hand uses ranges and `usize`; Pruv uses explicit compares and `load_be`.
- Hand trims by slicing and `to_string`; Pruv uses `string_from(subview)`.

## Results (PC lane, pruvc-rs built from this tree)
- **Cases:** 3606 cases (K 251, I 1713, S 774, W 868), seed 1. rs/rust and rs/llvm both have **0 unexplained differences**. KD-1 is judged by the spec in 209 cases.
- **Mutants: 13/13 killed.**
  - Rejected by verify (2): `name_len_513` (verify_unknown) and `weight_lt_1000` (ensures).
  - Caught by the judge (11):

    | Mutant | Cases |
    |---|---|
    | budget_le | 1 |
    | name_id_17 | 442 |
    | mac_wins | 57 |
    | enc_11 | 61 |
    | trim_end_space_only | 69 |
    | pair_low_dffe | 7 |
    | mac_ca_space | 26 |
    | sfnt_strict_end | 34 |
    | woff2_no_glyf_rule | 256 |
    | woff2_push_transformed | 246 |
    | base128_4 | 135 |

- **Perf, Pruv / hand.** Allocations are equal in every cell, and the check sums match.

  | Lane | rs/rust M | rs/rust L | rs/llvm M | rs/llvm L |
  |---|---|---|---|---|
  | sniff | 0.934 | 1.004 | 0.838 | 0.995 |
  | family | 1.242 | 1.392 | 2.037 | 2.148 |
  | sfnt | 0.912 | 0.942 | 1.112 | 1.020 |
  | woff2 | 0.957 | 0.927 | 0.809 | 0.849 |

- **LMAPAH-G2:** family was 1.24-1.39x on rs/rust and about 2.1x on rs/llvm. rs/llvm half, LG-LLVM-3 (2026-12-04):
  llvmgen pushed each char through a `[4 x i8]` temporary, a phi'd length and a memcpy; it now writes the UTF-8 bytes
  straight into the buffer (allocations were already equal here). PC Linux lane, median
  of 9, allocations equal (780/780, 78125/78125): family rs/llvm 1.528 (M) / 1.533 (L), rs/rust 1.205 / 1.167
  (sniff 0.886 / 0.967, sfnt 1.021 / 1.048, woff2 0.719 / 0.825 on rs/llvm). The rest of the gap (per-push guards,
  `chars()` decode) is carried in work/lgllvm3 NOTES; the rs/rust half is not in this bundle.
- **LG-REC-OUT (2026-12-04), one struct-result entry:** cases on the Mac, rs/rust: 3606 cases (K 251, I 1713, S 774,
  W 868), **0 unexplained differences**, KD-1 209. Perf on the PC Linux lane, rs/rust, median of 9, hand and Pruv now
  alternate per round, allocations equal, check sums equal: family **1.004 (M) / 1.062 (L)** (was 1.205 / 1.167 with three
  per-field entries), sniff 0.927 / 1.023, sfnt 0.916 / 1.010, woff2 0.868 / 0.881.
