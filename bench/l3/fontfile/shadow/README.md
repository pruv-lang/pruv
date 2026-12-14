# Font file shadow port

The reference is Lair `83dad069e`, `src/logic/font-file.ts`. The only dependency
on `src/shared/theme-catalog.ts` is the type derived from `THEME_FONT_EXTENSIONS`.
The older LMAP-AH harness one directory up remains independently reproducible.

Run from the repository root with Python 3, Node with `stripTypeScriptTypes`,
Rust, Clang 22 and a release pruvc. Set `CLANG`, `PRUVC` or `LAIR_REPO` to
override the defaults.

```sh
python3 bench/l3/fontfile/shadow/run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --smoke
```

The runner archives only the two pinned files and runs the unchanged TypeScript
after type stripping. It verifies Pruv with `--emit rs --also-llvm`, compiles
the three drivers in sequence, compares each row by SHA-256 and checks the
complete streams. Expected result for TS, hand Rust, generated Rust and LLVM:
**5,712 rows** each, SHA-256
`3defd11efab29e1ccabb886733b81c70c331164b89c679411d425a998b404635`.
No known differences. The optional loaded smoke run alternates ten hand/backend
pairs per lane, reporting median ratios and flagging only ratios at least 1.5.

## Scope and test contract

- These are synthetic parser fixtures, not installable fonts. All four exports
  run on every byte sequence, even when the signature is rejected. The test
  driver compares both table offsets and lengths against the original input
  address, including a present empty table. A missing table has offset -1.
- Sniffing requires 12 bytes. WOFF1 and collections are rejected. The SFNT
  directory accepts the last in-bounds occurrence of each requested table.
  OS/2 needs 64 bytes. Only fsSelection bit 0 sets italic, even when head
  macStyle differs. Weight defaults to 400 outside 1 through 1000.
- Name selection charges up to 512 bytes per eligible record against 65536
  bytes, including unsupported encodings. Selection precedes trimming. Only
  the winning slice is decoded. Mac Roman keeps the first nonempty match,
  Unicode keeps the last, and ID 16 outranks ID 1. Empty UTF-16 records
  include one-byte inputs. Odd final bytes are ignored. Trimming follows JS.
  Family stores UTF-8 text and a sparse list of lone surrogate positions
  and values. The judge serializes the exact UTF-16 units, so U+FFFD and
  lone surrogates stay distinguishable.
- WOFF2 reads the header and directory only. A complete directory can succeed
  with missing payload, oversized compressed length or noncanonical five-byte
  base128 values. The generator verifies one pinned Brotli stream and supplies
  its uncompressed tables to a separate metadata entry. No decompressor runs
  in the product. Tests cover all flag bytes, explicit tags and a full
  65535-entry directory with a final offset above 2^50.

## Hand Rust versus verified Pruv

Each row has source structure difference 0. The runner checks field layouts,
signatures, loop kinds, pushes and constructor counts as a regression guard.
The two fixed-width Rust reads `be16` and `be32` correspond to built-in
`load_be` at widths 2 and 4. Offsets and arithmetic use i64 in both sources.
Array indexing in Rust converts to usize only at the slice boundary.

| Function | Types, ownership, loops and allocation sites |
|---|---|
| sniff_font | Borrow bytes, return FontKind, no loop or allocation |
| sfnt_tables | One directory for loop, two borrowed slices in FontTables and two presence bits, no copies |
| table_view | Test projection of one optional borrowed slice, no loop or allocation |
| known_tag | Dictionary index to Tag, no loop or allocation |
| custom_tag | Borrow four bytes at an index, return Tag, no loop or allocation |
| base128 | Borrow bytes and mutate Cursor, one bounded while loop, optional integer |
| woff2_layout | One directory while loop, optional owned layout, one Vec with one push site |
| space | Scalar predicate, no loop or allocation |
| mac_roman | Two trim loops, one decode for loop, fixed stack lookup, one reserved String and empty Vec |
| utf16be | Two trim loops, one decode while loop, one reserved String and sparse Vec with one push site |
| read_name | One record for loop, borrowed Candidate, empty owners on short header, delegate final decode |
| read_font_info | Borrow FontTables, transfer owned Family to FontInfo, no loop or new allocation |
| sfnt_info | Compose directory and info reads without copying either table |
| table_info | Wrap two supplied slices and call the same info reader |

The product uses no trusted host functions. The Rust harness handles test
serialization and timing only. Smoke timings include generated entry bindings.

## Local smoke, loaded

On 2026-12-14 (Apple silicon, 20,000 calls per sample, ten alternating pairs),
the paired medians relative to hand Rust were:

| Path | Rust | LLVM |
|---|---:|---:|
| sniff_font | 0.877x | **1.726x** |
| sfnt_info (Unicode) | 0.961x | 0.996x |
| woff2_layout | 0.979x | 1.053x |
| sfnt_info (Mac Roman) | 0.968x | 0.881x |

Only LLVM sniffing crossed 1.5x. This short call includes the typed entry
boundary. The smoke run does not isolate its cost or establish a stable slowdown.
