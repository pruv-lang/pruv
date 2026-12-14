# Memory text splitting

This shadow port targets Lair `83dad069e`, src/backend/migrate/memory-split.ts.
The entry borrows UTF-8 text and returns ordered items, the count of discarded
nonblank lines outside the selected fences, and an overflow flag. An item owns
its normalized text and optional section. A false noise flag represents an
absent optional property in TypeScript. There is no versioned input record.

## Reproduce

From the repository root with Python 3, Node 26, rustc, clang 22 and an existing
release pruvc, run

```sh
python3 bench/l3/memorysplit/run.py --lair "$HOME/Projects/lair" --pruvc "$HOME/Projects/pruv/pruvc-rs/target/release/pruvc" --smoke
```

CLANG can override clang. Omit --smoke for correctness alone. The driver uses
git archive for the three pinned TypeScript files, verifies their individual
SHA-256 values and runs them in Node with type stripping and local import
resolution. The archive is temporary. Build products go under ignored work/.
The normal proof pass emits Rust and LLVM together. Each executable reads the
same hex-encoded synthetic inputs. Every output line, including presence of
the optional section, is hashed separately and the full streams must also match.

Expected on all four lanes for 3,658 cases

```text
d9678500045968daa0974a5ed31869bdac04b0848b50ce49efe0860e7548bdcf
```

The corpus includes 658 fixed and grid cases, 1,800 seeded markdown files,
900 seeded JSON files and 300 truncated JSON variants. It covers front matter,
blank runs, tabs, CR/LF/CRLF, mixed fences, dates, indentation, noise, Korean,
emoji, combining marks, controls, duplicate keys, numeric property order, all
five text fields, fallback records and older string arrays. It probes the
40/80/200/2,000 UTF-16 thresholds, the 200-item limit, the raw JSON entry
cutoff and the 256 Ki-unit paste boundary. No real data is used.

## Shape and limits

The 41 function pairs and eight types match in source structure. The driver
compares declarations, argument ownership, results, loops, pushes, copies,
reservations, sorts and collection operations before timing. Proof guards
validate byte ranges and token links. The independent Rust implementation
uses borrowed slices at those sites. The harness only decodes and encodes
fixtures and measures calls. All product decisions, including JSON parsing,
are in root.pruv with no custom trusted functions.

- Offsets are UTF-8 bytes. Clipping counts UTF-16 units without splitting a
  scalar. The input contract allows up to 1 MiB of UTF-8, covering every
  256 Ki-unit paste. The splitter itself does not truncate at the paste limit.
- The pinned normalizeMemoryText collapses whitespace runs containing a line
  separator, removes controls and trims. It does not apply NFC. A removed
  control can still separate two runs. Deduplication follows normalization.
- Both implementations use an iterative JSON reader with typed preorder
  tokens and subtree links. Keys keep first insertion position and last
  value. Integer index names sort first. The raw entry count controls fallback
  even when every string normalizes to an empty value.
- Known domain difference outside the scalar-text corpus: JSON can spell
  isolated UTF-16 surrogates. Both UTF-8 implementations decode them as U+FFFD.
  For example, ["\ud800","\ud801"] yields one replacement item after
  deduplication while the JS strings remain two distinct items. Valid surrogate
  pairs, including pairs crossing a clipping boundary, are covered.

## Smoke, loaded

Apple silicon, rustc 1.99.1 and clang 22.1.8. Paired median time relative
to hand Rust over ten alternating pairs, 20 calls per sample. This includes
the generated entry bindings and excludes fixture I/O. No ratio reached 1.5x.

| Fixture | Rust backend | LLVM backend |
| --- | ---: | ---: |
| 201 list entries | 0.993x | 1.259x |
| Wrapped markdown with overflow | 0.975x | 1.256x |
| 180 full JSON records | 1.001x | 0.980x |
