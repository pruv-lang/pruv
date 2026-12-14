# Document processing at Lair 8df146059

This shadow port compares six document modules with the unmodified TypeScript
from a read-only Git archive. All fixtures are synthetic. The Rust backend
verifies each Pruv root before the test driver links it beside the hand Rust
implementation. No user files, network services or native BM25 addon are used.

## Run

Use Python 3.9+, Git, tar, Node with synchronous module hooks and TS stripping
(tested on Node 26.4.0 with ICU 78.3), and the same rustc that built the
release compiler and its serde_json dependency. Run from this directory.

```sh
export LAIR=/path/to/lair
export PRUVC=/path/to/pruvc-rs/target/release/pruvc
python3 run.py
python3 run.py search archive --hashes
python3 run.py --hashes --timing
```

PRUVC defaults to this checkout's release binary. LAIR defaults to the local
coordinator checkout. run.py extracts only src/documents and the shared
document limits under a fresh temporary directory and removes it on exit.
The Mac guard reserves 20 percentage points above the 30% free-memory floor.
No Python optimization flags are allowed. A hash mismatch fails the run.
After comparison, --timing runs each large fixture in its own process.
It warms both implementations once and prints 21 in-process pairs (alternating
which goes first), nanoseconds per call including result destruction, medians,
Pruv/hand and overlap of the middle 50% (sorted elements 6 through 16).
Input conversion, Node, disk and JSON transport are outside the timer.
For peak RSS, /usr/bin/time on macOS or GNU time on Linux measures a fresh
process per implementation and fixture. The byte count includes the driver,
input conversion and one call, without the judge or output serialization.
The binary case prepares both typed input vectors on each side.

## Expected results

For each case, hash compact JSON with sorted object keys, ASCII escapes and
ordered arrays using SHA-256. Hash the ordered list of case digests the same
way for each line below. The flag `--hashes` also prints the individual hashes
and both raw hashes for any differences before normalization.

```text
zip 38 matched a43b1e0cd44ad98662bbae31538152ffccc3e2c3375f883783e3676afa145b87
decode 328 matched b235d96bf32dfae412445dff25c37ff0c5c82ec58ee169177b3c896e7802dd57
chunker 89 matched e341f08d366ab9449a44e10f3152df840f57d3a4d9567e4eda0fce117011c4ca
search 147 matched 30fc2057dd2f4bbd47e10ee1123bc973af806e57f7cd2ff97a084e7573e725c2
png 133 matched a8d2dd64d8725c234f47b1aea0617390a92d0abb373db378755c63bd85a4067b
metadata-hand-only 76 matched 84ee6f0447f30257ee9424f10c41b64b4432f1f734b6ba5e59ef27b22633bff6
archive 105 matched 1c8e1cdc60a9f1b6e64f557c2882787e69a4276f64489f0a65d95a7e579c24a0
```

## Scope and comparison rules

| TypeScript exports | Input and observable result | Pruv work |
|---|---|---|
| zipUncompressedTotal | Bytes to total, null or Infinity | Scan the final 65,557 bytes and walk the central directory. Recognize ZIP64 sentinels. Never open paths, extract entries or inflate. |
| decodeBytes, looksBinary | Bytes to text, encoding and NUL flag | BOM handling, strict/lossy UTF-8, UTF-16 pairs, legacy byte consumption, first 8 KiB. Input up to 100 MiB. |
| splitText, chunkPage, chunkImage, chunkLines, chunkBlocks | Text, optional OCR or numbered items and limit to pieces or drafts with locations | Count UTF-16 units over UTF-8 scalar boundaries, trim ECMAScript spaces, prefer line breaks and group numbered items. Accept limits 2 through 10,000,000. At 1 the original can fail to advance on a surrogate pair. |
| needsCodePointIndex, tokenize | Index JSON or text to flag or ordered words | Scan scalar values, lowercase and split by Unicode letter, number and script properties. Emit whole runs and CJK bigrams. |
| buildIndex, scoreIndex | Up to one million texts to exact UTF-8 JSON, typed index and query to ordered cell scores | Build postings, order integer keys, de-duplicate query terms and compute BM25 including ln. Compare with the TS fallback. |
| encodePng | Raw bitmap, RGB or RGBA and pixel budget to optional PNG | Sample, invert masks, composite on white, write header, zlib stream, CRCs and chunks. Positive dimensions at most 2^24 each, product at most 100 million and budget 1 through 2^48. |
| writeArchive, readMeta | Root, temporary name, chunks, status, index and optional blocks/HTML to publication actions, payload size and metadata acceptance | Compute binary payload, table and block JSON, byte totals excluding meta, write and swap order and v1 acceptance. Metadata serialization is blocked below. |
| readChunkHeads, readChunks, readIndex | Directory and optional inclusive range to typed rows and index | Compute span, read valid UTF-8 rows, retain OCR and all five locations, rebuild an old supplementary-CJK index only when needed. |
| isUnder, markRootEnded, reopenRoot, isRootEnded, dropArchiveCaches, archiveCacheSizes | Root or path and cache state to membership, mutations and counts | Check roots before and after reads, compare timestamps, retain insertion order and evict at 8 tables or 4 indexes. |
| removeArchive, evict | Root, version or entries, time, byte limit, pins and keep to removal plan and count | Check the 64-character lowercase version pattern, clean stale temporary and invalid directories, sort by modification time and skip protected versions. |
| touch, readBlocks, readPreviewHtml | Directory to timestamp update, typed rows or HTML | Clock and filesystem operations, stored JSON decode or direct string read. |

**Encoding data.** ks.bin contains 94 × 94 little-endian code points.
generate.ks_table reconstructs it from Python's CP949 repertoire with the two
ICU user-defined rows and two unassigned slots. The runner verifies the table
before use. The TS label is cp949 but TextDecoder uses ICU euc-kr on this
machine. The fixtures include every lead byte from 128 to 255 against all
trails with separators, malformed tails and double BOMs.

**Numerical comparison.** Both Rust outputs must agree before normalization.
Compare each TS score within eight ULPs and hash the ordered scores rounded
to 10 decimal places. Index bytes, token order and cell order must match
exactly. On this Mac 15 cases differed before rounding, by at most
3.56e-15. The original optional native builder is absent in the archive.

**PNG exactness.** Short inputs are padded once. Missing bitmap and RGB
bytes map to zero. Missing alpha makes the entire partial RGBA pixel black
when the original JS assigns its NaN results into a byte buffer.
The step is the least positive integer whose square
times the pixel budget covers the source area. Blending uses integer rounding
with an odd denominator of 255, so no exact half-way case occurs.

**PNG difference.** Pruv and hand Rust write identical stored DEFLATE blocks
with Adler-32. Both accumulate in i64 and reduce modulo 65521 at each
stored block boundary (at most 65,535 bytes). Node uses level 1 compression. 79 of 133 cases have different
encoded bytes. Stored blocks can increase file size. Check signature, chunk
lengths, order, CRCs, complete zlib consumption, exact IHDR, inflated scanlines
and IEND before hashing. No compressor or checksum is delegated in the port.

**Archive boundary.** The oracle exercises real temporary files and records
mutation order. The Rust driver supplies synthetic typed facts, decodes stored
rows and observes actions. The Pruv files contain the decisions and formatting.
The fixtures include every StoredStatus field, sparse older records, a missing
index marker, invalid versions and missing status. The comparison covers
acceptance. A separate TS versus hand Rust check compares all fields of
76 generated meta.json objects before simulated migration or corruption.
It contributes no value to the Pruv comparison. This test assumes complete reads and
well-formed row offsets. It does not test filesystem failures or concurrent IO.

## Compiler gaps

Use the release compiler with `--emit rs` on the separate reproducers.
DOC-3 is a negative case. The DOC-5 through DOC-7 examples
in `gaps/guards.pruv` verify. Compare normal emission with `--proven-entries`.
The judge enables that flag for archive, decode, search and PNG. It calls
`pruv_bind_binary` and `pruv_bind_decode_bytes` on immutable inputs. Each bind
checks the input once. A single use still pays the validation cost. The timing
driver uses ordinary checked entries.

| ID | Minimal source | Effect |
|---|---|---|
| DOC-3 | gaps/wire.pruv:2 | foreign_owned_type rejects Option of a vector field. gaps/metadata.pruv preserves the uncompiled status writer for use with the archive JSON helpers. There is no host formatter. |
| DOC-4 | png.pruv:303 | The stored stream lacks Node's level 1 compression. See PNG difference above. |
| DOC-5 | gaps/guards.pruv:4,29 | The checked join entry walks all records before the body. byte_count shows the constant-time length and contract checks on flat inputs (DOC-5a). |
| DOC-6 | gaps/guards.pruv:16 | arr_push emits a length guard even with a proven upper bound. Check the emitted header body before optimization. |
| DOC-7 | gaps/guards.pruv:8 | The per-field bounds do not bound the accumulated output. Removing the conditional around arr_append fails verification. Hand Rust extends directly. |

## Dependencies

The six roots use the location, OCR, status and row shapes from types.ts and
VERSION_PATTERN from versions.ts. They need no executable code from kinds.ts,
context.ts or extract.ts. Extraction and preview orchestrate file access and
adapters. They remain in TS. The adapters are ocr.ts (tesseract.js), docx.ts
(mammoth), sheets.ts (read-excel-file/node and papaparse), image-shrink.ts
and clip-sheet.ts (jpeg-js), and pdf.ts (bundled pdfjs-dist and OCR).
worker.ts and clip-sheet-worker.ts own worker threads. build.mjs and
shims.d.ts are build and declaration files.

## Structure against hand Rust

The paired sources use borrowed byte slices, UTF-8 text and borrowed typed
collections. Eligible read-only vector parameters lower to slices under
`--proven-entries`. The host receives an owned Index and lends it to score_index.
The judge also checks search on the same input. Both PNG encoders return
optional byte vectors and the judge compares the tags before encoding bytes. No input vector is copied. Signed length facts,
checked public entry validation, scalar casts and the 2^40 representation
guards are compiler or proof costs. The timings retain them. The guards are
outside the supported Lair payload sizes. Only test drivers use JSON envelopes.

| Functions in each pair | Ownership, iteration and allocations |
|---|---|
| zip_total | Walk backwards then advance by variable entry lengths. Borrow bytes, load little-endian fields and return a scalar enum without allocation. |
| looks_binary, unit, utf16, legacy, lossy, decode_bytes | Scan the prefix or iterate byte offsets, using slices and one owned result string per decoder. The word reader is a local closure in Rust. The immutable KS table is shared. |
| space, trim_bounds, cut, trimmed, split_text, extend | Scan char_indices for boundary pairs and UTF-16 lengths. Advance over borrowed tails, copy only trimmed results and grow one output vector. |
| chunk_page, chunk_image, location, empty, add, flush, chunk_lines, chunk_blocks | Take drafts by value or mutate Group in place. Iterate lines or numbered blocks, retaining the joined buffer capacity across flushes. The hand group uses methods. |
| cjk, needs_code_point_index, emit, tokens, tokenize | Single-pass state and run splits plus a second pass over bigram runs. Borrow token slices into a vector backed by one lowercase string. Only tokenize materializes all strings. |
| add, build, score_index, search | Lowercase per text, borrow tokens and allocate one owned key per distinct term. Mutate the last Posting or append. Iterate postings with seen and output-slot maps and a first-hit score vector. |
| array_index, order, write_term, build_index | Consume the key map into ordered names, sort numeric keys only, move them out and write postings into the same output buffer. Both borrow the output string mutably and return an optional numeric index from array_index. |
| png_step, mix, png_raw, png_ihdr | Integer binary search, channel arithmetic, nested row and column loops, optional inversion pass. Allocate one row buffer for the full raster and one header. Sampling lemmas erase. |
| crc_table, png_chunk, block_header, zlib, render, encode_png | Fixed CRC table, one pass per checksum, reserved output per chunk and zlib stream, final concatenation. Only short inputs allocate padding. |
| binary, units, hex_char, quote, quoted, lit, number, decimal, loc_json, chunk_table, block_table, archive_bytes | Borrow records, append UTF-8 to one binary buffer, count UTF-16 units and write each table to its own mutable string. Rust inlines scalar writes. |
| read_span, own_loc, decode_text, read_chunks, valid_meta, repair_index | Scan rows for a contiguous read, then copy selected locations and texts. On repair, collect owned text strings and call the same index builder. Otherwise retain the original JSON content. |
| under, root_ended, set_ended, access, cache_access, drop_paths, drop_caches, cache_sizes | Compare borrowed path bytes. Mutate ended roots and bounded stamp vectors. Allocate paths on insert, remove expired slots and scan backwards for subtree drops. |
| hex_digit, is_version, is_temp_name, by_mtime, evict_plan | Iterate entries, collect actions and sortable indices, stable sort by finite timestamp. Build one borrowed pin map if over budget, then push unprotected victims. |
| write_plan | Emit an owned vector of typed filesystem actions. Branch on blocks, preview presence and whether the destination exists. |
