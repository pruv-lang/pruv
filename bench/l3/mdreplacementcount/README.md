# Markdown replacement character count (LMAP-AIG)

The leaf takes borrowed, valid UTF-8 immediately after decoding and returns the number of U+FFFD scalars as a `usize`. The file reader retains streaming, byte limits, BOM stripping, decoding, NFC, title creation, and accumulated counts. A literal U+FFFD and a U+FFFD inserted by the decoder contribute equally. The count is for decoded text before normalization.

The independent Rust implementation is `decoded.matches('\u{fffd}').count()`. It searches forward once and consumes each match without retaining a result collection. Its worst-case work is linear in decoded bytes and its auxiliary space is constant. Each disjoint match consumes three UTF-8 bytes, so the complete count is at most one third of the input byte length. The Pruv contract expresses this bound and requires an exact count of one on the singleton U+FFFD input. No caller precondition is needed for the leaf.

## Judge

```sh
python3 bench/l3/mdreplacementcount/run.py --lair /path/to/lair
python3 bench/l3/mdreplacementcount/run.py --lair-copy /path/to/pinned/source/tree
```

The second mode expects `src/backend/migrate/markdown-file.ts` under the given directory. Both modes check the SHA-256 of the complete source before evaluating the original two-line JavaScript on decoded inputs. `--oracle-only` runs the source and fixture checks without a native compiler. The native judge compares complete decimal counts on 15 fixed witnesses and 20,000 xorshift32 cases seeded with `0x41494701`.

The fixed suite includes an empty string, adjacent and end-position matches, decomposed accents, astral scalars, literal backslash-u notation, embedded controls, long sparse text, and a dense run. The decoding witness checks literal UTF-8, malformed bytes, and a truncated multibyte sequence. The fixed suite kills first-hit-only, replacement-run-count, and replacement UTF-8 byte count mutants.

## Native shape gate

`root.pruv` is the exact-shape reproducer for the missing borrowed character search and count operation. The proof-enabled release compiler rejects the `str.matches` method on both backends. The runner returns exit 2 when it observes this gap and prints the generated entry from an isolated borrowed-string length probe. This probe measures no replacement counts. Timing and heap comparisons require matching native shape first.
