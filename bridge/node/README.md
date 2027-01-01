# Pruv Node-API bridge

This Rust crate builds a native Node-API module (a `.node` file) that lets Node
and Electron call verified Pruv functions. Callers import `index.mjs`. It is not a
general bridge for any Pruv code: it exposes one fixed set of about 65 small
functions for jobs such as text cleaning and decoding, sheet rows and ranges, HTML
parsing and image shrinking. To export functions from a Pruv file of your own, see
[Generated Node-API entries](#generated-node-api-entries).

Do not edit the Rust files in `gen/`. The Pruv compiler (`pruvc`) generates them,
one `<name>_gen.rs` per Pruv source, and `regen.py` rewrites them. The sources are
small programs in `bench/l0/`, one `<name>.pruv` each, plus the local
`node_rules.pruv`. The full list is `NAMES` in [regen.py](regen.py).

The decoding inside `decode_bytes` is not verified. It is done by the Rust crate
`encoding_rs`, which `decode_bytes.pruv` calls through functions marked `trusted`.
For a trusted function the compiler checks that callers meet its `requires` lines
(what must hold at the call), but it assumes the `ensures` lines (what must hold
of the result) without proof. The adapter code is the crate `pruv_decode` in
`bench/l0/decode_adapter`, a path dependency of this crate.

Four Pruv files live in this directory:

- `node_rules.pruv` states the range of values that each argument coming from JS
  may take, and packs lists of strings into one text buffer.
- `sheet_chunks.pruv`, `host_within.pruv` and `zip_total.pruv` are each appended to
  the `bench/l0/` file of the same name before it is compiled. `sheet_chunks.pruv`
  adds the functions that render rows and chunks as strings. The other two each
  add one public function for JS callers.

Exports (`index.mjs`):

- `clipBytes(text, max)` — clip to at most `max` UTF-8 bytes on a character boundary.
- `hostWithin(host, site)` — lowercases the ASCII letters in `host` and returns true if the result is `site` or ends with `"." + site`, that is, a subdomain of it. Pass `site` in lower case. One call checks one site, so call it once per site.
- `versionAtLeast(a, b)` — exact three-component decimal comparison with ASCII whitespace trimming; malformed versions return false.
- `colLetters(col)` — bijective base-26 spreadsheet column name; zero returns an empty string.
- `decodeBytes(bytes)` → `{text, encoding}`: UTF-8/UTF-16LE/UTF-16BE BOM, else strict UTF-8, else EUC-KR (`cp949`). Accepts a Uint8Array or Buffer.
- `looksBinary(bytes)` — a NUL byte in the first 8 KiB.
- `termPlain(state, data)` / `termState(state, data)` — streaming terminal-text cleaner (drops escape sequences and controls, folds CR/CRLF to LF). Start with state 0; pass `termState` of each chunk to the next chunk.
- `zipUncompressedTotal(bytes)` — the sum of the uncompressed sizes declared in a ZIP file's central directory; nothing is decompressed. Returns `null` if no end-of-central-directory record is found (the bytes are not a ZIP file), or if a central directory entry is cut short or has a wrong signature. Returns `Infinity` if the entry count is 65535, or if the central directory offset or an entry's uncompressed size is 4294967295. These are ZIP64 marker values: the real number is then in the ZIP64 records, which this function does not read.
- `pngScanlines(data, width, height, kind, maxPixels)` → `{width, height, raw}` or null — the verified pixel part of encodePng (downsample, RGBA onto white, 1-bit inversion). `kind` is 1 for 1-bit black and white, 2 for RGB and 3 for RGBA; `raw` holds the PNG scanlines before compression. null when downsampling leaves no pixels.
- `encodePng(image, maxPixels)` — `pngScanlines` plus JS deflate and PNG chunks, for an `image` of the form `{width, height, kind, data}`. Returns the PNG as a Buffer, or null when the width or height is not positive, `kind` is not 1, 2 or 3, or `pngScanlines` returns null.
- `splitText(text, max)` — page text splitter: pieces of at most `max` UTF-16 units, cut at a newline or space when possible, trimmed. The text crosses into Rust as its UTF-16 units (one copy, no UTF-8 transcoding); Pruv's split_bounds works on those units and returns `[start, end]` unit ranges that index.mjs slices, so lone surrogates are kept as they are. A 4 MB text takes about 0.2-0.5 ms. A non-string text throws an Error with code `StringExpected`.
- `groupTexts(texts, max)` → `{from, to, text}[]` — items gathered into pieces of at most `max` UTF-16 units, an oversized item split alone; 0-based item indexes.
- `chunkLines(lines, max)` / `chunkBlocks(blocks, max)` — line and block chunkers built on `groupTexts`. `chunkLines` takes an array of strings and returns `{loc: {kind: 'lines', from, to}, text}[]` with 1-based line numbers. `chunkBlocks` takes `{n, text}` items and returns `{loc: {kind: 'block', from, to}, text}[]`, where `from` and `to` are the `n` of the first and last block in the chunk.
- `jpegOrientation(bytes)` — EXIF orientation 1..8 from the first APP1 Exif segment, 1 if none or malformed.
- `shrinkPixels(data, width, height, orientation)` → `{width, height, data}` or null — the pixel part of shrinkJpeg (box shrink to a 2000 long side, then the EXIF orientation); null when nothing changes.
- `shrinkJpeg(bytes, jpeg)` — JPEG shrinking with the jpeg-js module passed in; returns the new JPEG as a Buffer, or undefined when the bytes are not a JPEG, cannot be decoded, or need no change (the caller keeps the original).
- `numberRanges(numbers)` — page/line/block range text ("3-5, 8"), cut at a range boundary with ", …" past 400 characters.
- `csvName(name)` — the part of a file name after the last `/` or `\`, without the extension after its last `.` (kept if that dot is the last character), `"표"` if nothing is left. Lone surrogates reach Pruv as U+FFFD.
- `countListText(pages, counts, max)` / `countListMore(n, max)` — the verified parts of countList: the first `max` items as "3 (2), 5 (1)", and `max(0, n - max)`.
- `countList(items, max = 20)` — `{list, more}` from `countListText` and `countListMore`, for `items` of the form `{page, count}`.
- `imageCountText(pages, counts)` / `imageCounts(items)` — the Korean image count list: the first 20 items as "3쪽 2개, 5쪽 1개" and " 외 N쪽" for the rest. `imageCounts` takes `{page, count}` items and passes their pages and counts to `imageCountText`.
- `textLineCounts(text, chars)` / `textLines(text, chars)` — `textLineCounts` returns `[lines, keep]` and `textLines`, a JS wrapper around it, returns `{lines, keep}`. Both split on LF, strip one trailing CR per line and drop an empty final line. `lines` counts the remaining lines. `keep` is the number of leading lines that fit in `chars`, where each line costs its UTF-16 length plus 1. Lone surrogates reach Pruv as U+FFFD (still one unit).
- `luhn(text)` — card number check: the Luhn sum over the UTF-16 units of `text`, right to left, every second `unit - 48` doubled (9 taken off when over 9), true on a multiple of 10. Lone surrogates reach Pruv as U+FFFD, so their unit value changes.
- `chatRefText(title, id)` — a chat reference: `@[title](chat:id)`, each JavaScript whitespace run of `title` holding a CR or LF folded to one space and `\`, `[`, `]` escaped with `\`. Lone surrogates reach Pruv as U+FFFD, so they come back as U+FFFD.
- `tomlString(value)` — a TOML basic string: `value` in double quotes, `"` and `\` escaped with `\`, U+0000..U+001F, U+007F, U+2028 and U+2029 written as `\u` with four lowercase hex digits. Lone surrogates reach Pruv as U+FFFD, so they come back as U+FFFD.
- `stripUserInfo(text)` — hides credentials in URLs: wherever `/\b([a-z][a-z0-9+.-]*:\/\/)[^\s/]*@/gi` matches, the scheme and `://` stay and the user info up to the last `@` before the next whitespace or `/` is dropped. Lone surrogates reach Pruv as U+FFFD, so they come back as U+FFFD.
- `validThread(text)` — the shape a conversation number must have before it is used as a file name: true when the text matches `/^[A-Za-z0-9][A-Za-z0-9_-]{0,127}$/` (1 to 128 ASCII letters, digits, `_` or `-`, not starting with `_` or `-`; a trailing line break fails). index.mjs passes only the first 129 units.
- `clipChars(text, chars)` — the text cut to at most `chars` UTF-16 units, one unit shorter when the cut would fall inside a surrogate pair; the whole text when it already fits. A JS string with lone surrogates comes in as U+FFFD (one unit each), as with the other text functions. index.mjs passes only the first `chars + 1` units, so the cost follows `chars`, not the text length.
- `alignOffset(text, offset)` — the UTF-16 offset, one less when it sits between the two halves of a surrogate pair; offsets at or past the end come back unchanged. index.mjs passes only the first `offset + 1` units.
- `stamp(ms)` — a clip time in integer milliseconds as `minutes:SS.t` (tenths rounded half up, negatives as `0:00.0`), e.g. `0:03.2`. Fractional ms are rejected.
- `oneLine(text, max)` — JS whitespace runs folded to one space, trimmed and cut to at most `max` UTF-16 units. Where the cut would fall inside a surrogate pair it stops before the pair (one unit shorter).
- `joinRangeParts(parts)` — the strings joined with `", "`. When the joined text is longer than 400 UTF-16 units, whole parts are kept from the front for as long as the kept text and the 3 units of `", …"` fit in 400 units, and `", …"` is put at the end; empty parts before the first kept text are skipped. The result is proved to be at most 1200 UTF-8 bytes. Lone surrogates reach Pruv as U+FFFD (still one unit).
- `cutCell(text)` — the cell cut of a sheet preview: a text longer than 200 UTF-16 units becomes its first 200 units followed by `"…"`; shorter texts come back unchanged. When unit 200 is the first half of a surrogate pair the result has U+FFFD there (a lone high surrogate is U+FFFD once encoded as UTF-8). The result is proved at most 606 UTF-8 bytes. index.mjs passes only the first 201 units, so a long text costs the same as a short one.
- `sheetRange(totalRows, totalCols, request = {})` — the window arithmetic of a sheet preview: `[row, col, rowCount, colCount]` for request `{row, col, rows, cols}` (absent or null fields take 1, 1, 200, 50; start at least 1, wanted counts clamped to 1..500 rows / 1..100 columns, then cut to the sheet). The window is proved inside the sheet.
- `pageRanges(pages)` — page numbers as `"3~5쪽, 8쪽"` (a run of consecutive numbers becomes `first~last쪽`), joined with `", "`, no length cap. The result is proved at most 40 UTF-8 bytes per number.
- `groupedNumber(value)` — an integer as `toLocaleString('en-US')`, a `,` between groups of three digits (`"-1,234,567"`). The result is proved to be at most 33 bytes (the longest real result is 22).
- `under(path, root)` — whether `path` is `root` or lies inside it. For well-formed strings the result equals `path === root || path.startsWith(root.endsWith(sep) ? root : root + sep)`, where `sep` is `/` (`\` on Windows). `index.mjs` passes only the first `root.length + 1` UTF-16 units of `path`. Pruv proves the same prefix and separator checks on the UTF-8 bytes. Two different lone surrogates both become U+FFFD, so they can compare equal even when the JS test fails.
- `capKeep(lens, max)` — returns how many leading chunks to keep. `lens` holds each chunk's `text.length` in order. The count stops before the first chunk that takes the running total over `max`. Pruv proves the result lies in `0..=lens.length`. If any chunks are kept, their total is at most `max`. If another chunk exists, adding it would exceed `max`. The result is `lens.length` if all fit and 0 if `max` is negative.
- `evictStop(bytes, free, limit)` — the choice an eviction makes: over the stored versions oldest first (`bytes` in that order, `free[k]` = `bytes[k]` when version k may be deleted, 0 when it is pinned or kept), the index where the walk stops because the total left is within `limit`; the caller deletes the deletable versions before it. The result is proved to be the first such index, or the length when there is none.
- `indexTerms(tok, vocab)` — the integer part of a search index for one chunk: `tok` holds the chunk's token ids (the host numbers the token strings, `0 <= id < vocab`); the result is `[m, id_1, count_1, ..., id_m, count_m]`, the distinct ids in order of first appearance with their counts. Proved: the shape, every id is a token of the chunk, ids are pairwise distinct, every count is in `1..=tok.length`.
- `notePairs(n0, has, pre, keys)` — computes the optional key list for a list of texts after you append more texts. Each text has one slot in the key list, but the key list does not exist until the first text with a key arrives. Your JS code numbers keys from 1 and uses 0 for null. `n0` counts the original texts. If a key list already exists, set `has` to 1 and pass its entries in `pre`. `keys[j]` gives the key for new text `j`, or 0. Pruv proves that the result is `[0]` exactly when no list existed and no new text has a key. Otherwise it returns `[1, ...entries]`. With no additions the entries stay unchanged. With additions, the old entries stay, nulls fill the slots up to `n0` (the original texts that have no entry yet), and `keys` follow in order.
- `cellDate(ms)` — a spreadsheet date cell as `"YYYY-MM-DD"` from the UTC calendar fields (the year unpadded, so `"-5"` or `"275760"`), plus `" HH:MM"` when the UTC hour, minute or second is nonzero. `ms` is the Date's time value (`date.getTime()`), any valid Date. The result is proved to be at most 35 bytes (the longest real result is 19).
- `cellStr(text)` — a spreadsheet string cell: `text.replace(/\r?\n/g, ' ').trim()`. Every `"\r\n"` and `"\n"` becomes one space (a lone `"\r"` stays), then the ECMAScript trim white space (U+0009..U+000D, U+0020, U+00A0, U+1680, U+2000..U+200A, U+2028, U+2029, U+202F, U+205F, U+3000, U+FEFF) is cut from both ends. The result is proved no longer than the input in UTF-8 bytes.
- `cellInt(n)` — a spreadsheet number cell on safe integers: `String(Number(n.toPrecision(15)))`. An integer of at most 15 digits prints unchanged; a 16-digit one is rounded to 15 significant digits, ties away from zero (`9007199254740991` gives `"9007199254740990"`). The result is proved at most 17 bytes.
- `sha256Hex(text)` — SHA-256 of the UTF-8 bytes as 64 lowercase hex digits, using the byte digest builtin backed by Rust sha2. The result is proved to be 64 bytes.
- `extractVersionOf(sourceVersion, kind, variant = '')` — an extraction version key: `sha256Hex` of the three parts and the fixed `EXTRACTOR_VERSION` text joined by newlines.
- `chunkPage(page, text, max, ocr)` / `chunkImage(text, max, ocr)` — PDF page and OCR image chunkers: the `splitText` pieces as `{ loc: { kind: 'page', page }, text, ocr? }` or `{ loc: { kind: 'image' }, text, ocr? }` drafts, `ocr` attached when truthy. Pruv's chunk_page works on the UTF-16 units (as splitText) and returns `[page, start, end]` unit records, proving every record carries the page.
- `clipSheetBackground()` / `clipSheetCell(sheet, index, data, width, height, outW, outH, label, number)` — the pixels of renderClipSheet: the blank 1560 × 920 RGBA board, and one cell (picture box-fitted and centred, label strip, number box) drawn onto a copy.
- `renderClipSheet(cells, jpeg)` — the clip sheet with the jpeg-js module passed in, for 1 to 4 `cells` of the form `{jpeg, label, number}` (`jpeg` holds the JPEG bytes of the picture); returns the sheet as a JPEG Buffer of 1560 × 920 pixels. Only the decode, the encode and the JS-rounded fit size are JS.
- `kindCode(name)` / `extensionAt(name)` — the file kind as a code (0 unknown, 1 pdf, 2 docx, 3 xlsx, 4 csv, 5 image, 6 text, 7 unsupported) and the UTF-16 index where the extension text starts (-1 for none).
- `kindOf(name)` / `extensionOf(name)` — the kind name and the lowercase extension; only the Unicode lowercasing of the extension text is JS.
- `rowTextPieces(texts, rowNo, max)` → `{row, col1, col2, text}[]` — the pieces of one sheet row: "행 N: " and the non-empty cells joined with " | ", gaps labelled with column letters, each piece at most `max` UTF-16 units after the head.
- `rowPieces(row, rowNo, max)` — rowTextPieces on raw cell values; only cellText (the value-to-text step) is JS.
- `cellRange(row1, row2, col1, col2)` → string — `"A1"` for a single cell, else `"A1:C9"`.
- `sheetChunks(name, pieces, max)` → `{range, row1, row2, col1, col2, text}[]` — the sheet chunk grouping: pieces join the open chunk until the size (header `"[시트: name]\n"` plus each piece and a newline, in UTF-16 units) would pass `max` or the row is more than 50 rows after the last one.
- `extractSheetChunks(name, rows, max)` — rowPieces on every row, then sheetChunks, as chunk objects `{loc: {kind: 'cells', sheet, range, row1, row2, col1, col2}, text}`. Cell and character limits stay with the caller.
- `textAroundPlan(bytes, line, before, after, maxBytes)` → number[] — the verified Pruv plan of textAround over the bytes of a whole file: `[0, totalLines]` when the first shown line (`max(1, line - before)`) is past the end, else `[1, totalLines, shownTarget, beforeStart, beforeEnd, targetStart, targetEnd, afterStart, afterEnd, newlinesBefore, truncated, targetCut]`, the shown bytes being the three slices in order.
- `textAround(request)` (async) — the text around one line of a file. `request` is `{path, line, before?, after?, maxBytes?, expectSource?}`; `before` and `after` default to 200 lines each, `maxBytes` to 256 KiB. `line` is rounded down, and anything below 1 becomes 1 (`line: 0.5` means line 1). A negative `before` or `after` becomes 0. A value still outside the `textAroundPlan` limits after that throws `InvalidArg`. Success returns `{ok: true, sourceVersion, totalLines, from, to, target, text, truncated, bytes, targetIncluded: true}`, plus `targetTruncated: true` when the target line itself was cut to fit `maxBytes`. `sourceVersion` is the SHA-256 of the file's bytes as a hex string. To detect a change, pass the `sourceVersion` from an earlier call as `expectSource`: if the file's bytes have changed since, the call fails with `reason: 'changed'` and returns the new `sourceVersion`. Failure returns a record with `ok: false` and a `reason`: `file_missing`, `open_failed`, `changed` or `line_past_end`. It reads the whole file into memory; `textAroundPlan` chooses which bytes to show and `decodeBytes` decodes them.
- `parseHtmlRecords(html)` → number[] — the verified Pruv record list of an HTML string in document order: a text node is `[0, parent, n, code points...]`, an element `[1, parent, n, lowercase tag code points..., then for href, colspan and rowspan either -1 or m and the m decoded value code points]`; parent is the element number (creation order from 0) or -1 for the top level, and blank top-level text is already dropped.
- `docxPartsRecords(html)` → number[] — one flat array for the HTML that a DOCX-to-HTML converter produced. It holds, in this order: (1) `len(rec)`, the length of the next part; (2) `rec`, the list that `parseHtmlRecords(html)` returns; (3) `images`, the number of `<img` tags in the HTML (matches of `/<img\b/gi`); (4) `nblocks`, the number of blocks; (5) for each block, its kind (0 = p, 1 = h, 2 = li, 3 = tr), its element number, its text length `n` and the `n` code points of its text; (6) `hlen` and the `hlen` code points of the preview HTML. Two verified Pruv functions produce it: `parse_html` parses the HTML into records, and `docx_parts` walks those records and builds the blocks and the preview HTML.
- `docxParts(html)` — `{blocks: [{n, kind, el, text}], html, images}`, decoded from the `docxPartsRecords` array. In each block, `n` is the block's number counted from 1 (not the text length `n` in the array), `kind` is `'p'`, `'h'`, `'li'` or `'tr'`, `el` is the block's element object as `parseHtml` builds it, and `text` is the block's text. `html` is the preview HTML and `images` is the number of `<img` tags.
- `parseHtml(html)` — the El tree `{tag, attrs, children}` built from parseHtmlRecords; `attrs` holds only href, colspan and rowspan, the attributes a DOCX preview needs. Lone surrogates in the string reach Pruv as U+FFFD.
- `tokenizeRecords(text)` → number[] — the verified Pruv tokenizer (Unicode 17.0 lowercase with Final_Sigma, `[\p{L}\p{N}]+` words, CJK runs as the whole run when 3..=8 characters plus every two-character pair): `[count, per token: n, code points]`.
- `tokenize(text)` — the token string array from tokenizeRecords. Lone surrogates reach Pruv as U+FFFD.

## Generated Node-API entries

`pruvc --emit napi` generates a Rust module with Node-API wrappers from a Pruv file
of your own, so that Node can call its functions without hand-written glue. This
bridge uses it for seven of its own functions; its other wrappers are hand-written
in `src/lib.rs`. The steps, with `bench/l0/stamp.pruv` as the example:

1. From the repository root, run `pruvc bench/l0/stamp.pruv --emit napi -o stamp.rs`.
2. Include `stamp.rs` as a module in a Rust crate of type `cdylib`. The crate needs
   the same `napi` and `napi-derive` v3 dependencies as [Cargo.toml](Cargo.toml), and
   its build script must call `napi_build::setup()`, as [build.rs](build.rs) does.
3. Keep Rust's default `panic = "unwind"`. A failed check is a Rust panic that the
   wrapper catches and turns into a JS exception, so the generated module refuses to
   compile without it.

The generated module holds the Rust code of the Pruv program and one wrapper for
each exported function. Mark the functions you want to export with `pub fn` in the
file you give to `pruvc`. Once that file contains a top-level `pub` or a `mod`, only
its `pub`, non-generic functions are exported, and unmarked helpers are private. A
file with neither is in the older single-file form: every ordinary non-generic
function in it is exported, helpers too. Names such as `read_value` become
`readValue`.

The program must pass verification as usual, and exported functions must follow the rules in
SPEC.md for functions called from outside (sections 6f and 7, and rule R-7-9). The
compiler reports the JSON error `codegen/napi_glue`, before it writes any output, in
three cases:

- Two exported names are the same after the name change.
- A parameter or result type cannot be passed to or from JS. The table below lists
  the types that can.
- The program's manifest uses `raw_entries`, which emits entry functions in a
  restricted or unsafe form. The wrapper needs to call the ordinary checked Rust
  function, and such a program does not emit it.

`--emit napi` uses the Rust backend by itself and rejects `--backend llvm`. Combined
with `--emit napi`, these options give a usage error:

- `--trust-callers`, which skips the run-time `requires` checks of exported functions
- `--proven-entries`, which adds a second, typed Rust form of each exported function
- `--wasm-glue`, which writes WebAssembly glue

Leave out `--also-llvm` (also write LLVM IR) too. It is accepted only for one special
kind of program, described under R-7-9 in SPEC.md.

| Rust entry | JS representation |
| --- | --- |
| `&str`, `String` | String via Node-API UTF-8 conversion |
| `&HashMap<String, String>` input | JS object with string values, converted by napi-rs |
| `&mut [u8]` input | Uint8Array or Buffer, changed in place. It must be backed by an ordinary ArrayBuffer (not a SharedArrayBuffer) and must not overlap another byte argument of the same call |
| `&[u8]`, `Vec<u8>` | Uint8Array or Buffer over an ordinary ArrayBuffer as input, Buffer output. Owned inputs copy. |
| `i32`, `u32`, other integer widths including `i64`, `u64`, `usize` | Number. Must be an integer in both the Rust range and ±(2^53 − 1) on input and output, else `InvalidArg`. |
| `f64`, `bool` | Number, boolean |
| `Option<T>` | null or undefined on input for None, null on return, also as a record field; an input record may omit the property |
| `Result<T, E>` return | T on success, thrown Error with code `GenericFailure` and `Pruv Err: <debug value>` on failure |
| Public unsealed records | `#[napi(object)]` with camel-case fields |
| Other supported slices (input) and vectors | JS arrays of mapped elements |
| Unit return | undefined |

Only `inout [u8]` and, in synchronous functions, `inout` slices of `f64`,
`i32` or `u32` are supported as `inout` parameters. They borrow the caller's
typed array and write into it in place. Unsupported types include `Result`
inputs, user enums as values, tuples, nested options and sealed records
(`sealed struct`), which only Pruv can construct.

Each export checks its `requires` before it runs its body. A violation is a
Rust panic. Rust's panic hook, unless the program has replaced it, prints the
message to stderr. The wrapper then catches the panic and throws a JS `Error`
with the same message and the code `InvalidArg`. Other panics give
`GenericFailure`. If `pruvc` cannot turn a `requires` into a run-time check
(for example, one that would have to copy an array or a string), it reports
`codegen/unsupported_type` and writes no Rust.

`regen.py` uses `--emit napi` for `cellStr`, `chatRefText`, `luhn`, `stamp`,
`textLineCounts`, `hostWithin` and `zipUncompressedTotal`. `index.mjs` exports
native `textLines` as `textLineCounts` and a JS wrapper returning `{lines, keep}`
as `textLines`.

Before verification, `regen.py` appends each local file below to its namesake
in `bench/l0/`. Each adds the sole `pub fn` in the combined source.

- [host_within.pruv](host_within.pruv) adds `checked_host_within(host, site) -> Result<bool, i64>`. It returns an
  error if `host` or `site` exceeds 4096 UTF-8 bytes. The generated wrapper throws that error with the code
  `GenericFailure`, and `index.mjs` changes the code to `InvalidArg`.
- [zip_total.pruv](zip_total.pruv) adds `zip_size(data) -> Option<i64>`. `index.mjs` converts
  the ZIP64 marker `-2` to `Infinity`.

Run `python3 tests/napi/check.py pruvc-rs/target/release/pruvc --node` to test
`--emit napi` types and errors independently of the bridge.

## Regenerate

```
python bridge/node/regen.py          # overwrite gen/*.rs
python bridge/node/regen.py --check  # exit 1 if gen/*.rs is stale
```

`regen.py` uses Python 3.9 (as in CI, standard library only), Cargo and the
Pruv compiler `pruvc-rs/target/release/pruvc`. Set `PRUVC_RS` to select another
`pruvc` binary.

For `decode_bytes`, the script first builds `bench/l0/decode_adapter` with
`cargo build --release --locked`. Output goes to `bench/l0/work/decode-adapter`.

`pruvc` verifies each source before generating Rust under `bench/l0/work`.
Only after all succeed does `regen.py` update `gen/*.rs`. If verification
fails, the script leaves `gen/` unchanged and exits with the compiler's code.
Building the bridge (next section) does not run `regen.py`, so fix the failure
and regenerate before you build.

## Build

```
node bridge/node/build.mjs   # cargo build --release, copies to pruv_bridge-<platform>-<arch>.node and pruv_bridge.node
```

`index.mjs` loads `pruv_bridge-<process.platform>-<process.arch>.node` first, then `pruv_bridge.node`, and throws an
error naming both when neither exists. The module uses Node-API (napi4), so one build per OS/arch loads in both Node
and Electron without a rebuild.

The `node-bridge` workflow builds darwin-arm64, darwin-x64, win32-x64, win32-arm64, linux-x64 (glibc) and
linux-arm64 (glibc) on native runners, checks under Node 22 that the module loads, and uploads each module as the artifact `pruv_bridge-<tag>.node`.
Run it on any branch with `gh workflow run node-bridge.yml --ref <branch>`.

`CARGO_TARGET_DIR` is respected.

### Windows x64 (native)

Install the x64 MSVC C++ build tools, Windows SDK, stable Rust MSVC host,
Node 22 x64 and Python 3. From PowerShell at the repository root with the
checked-in generated sources, run:

```powershell
rustup target add x86_64-pc-windows-msvc
$env:PYTHONUTF8 = "1"
$env:PYTHON = (Get-Command python.exe).Source
$env:_CL_ = "-MP4"
$env:CMAKE_BUILD_PARALLEL_LEVEL = "2"
$env:CARGO_BUILD_JOBS = "4"
node bridge/node/build.mjs
```

`rustc -vV` must show `host: x86_64-pc-windows-msvc`. The build script copies
`pruv_node_bridge.dll` to `bridge/node/pruv_bridge-win32-x64.node` and
`bridge/node/pruv_bridge.node`. The locked napi-sys 3.4.1 resolves symbols
from the host process on MSVC, so the bridge needs no node.lib or import-library
download. Building the bridge from generated sources does not build Z3 or LLVM.

### Cross-build from macOS to Windows x64

The Mac compiles only Rust. The linker needs the x64 import libraries
from a licensed Visual Studio and Windows SDK installation. On Windows,
adjust the version directories and run these Git Bash commands to archive
the libraries.

```bash
vc="/c/Program Files/Microsoft Visual Studio/2022/Community/VC/Tools/MSVC/14.44.35207/lib/x64"
sdk="/c/Program Files (x86)/Windows Kits/10/Lib/10.0.26100.0"
tar -cf win64-libs.tar -C "$vc" msvcrt.lib vcruntime.lib legacy_stdio_definitions.lib \
  -C "$sdk/ucrt/x64" ucrt.lib -C "$sdk/um/x64" kernel32.lib ntdll.lib userenv.lib \
  ws2_32.lib dbghelp.lib advapi32.lib user32.lib bcrypt.lib ole32.lib shell32.lib synchronization.lib
```

Transfer the archive to the Mac. From the repository root, using a library
directory without whitespace and the Rust toolchain's bundled rust-lld:

```bash
rustup target add x86_64-pc-windows-msvc
libs=$(mktemp -d /tmp/pruv-libs.XXXXXX)
tar -xf win64-libs.tar -C "$libs"
export _CL_=-MP4 CMAKE_BUILD_PARALLEL_LEVEL=2 CARGO_BUILD_JOBS=4
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER=rust-lld
export CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS="-Lnative=$libs"
export CARGO_TARGET_DIR="$PWD/bridge/node/target"
cargo build --release --manifest-path bridge/node/Cargo.toml --locked --target x86_64-pc-windows-msvc
cp "$CARGO_TARGET_DIR/x86_64-pc-windows-msvc/release/pruv_node_bridge.dll" bridge/node/pruv_bridge-win32-x64.node
```

Copy `bridge/node/pruv_bridge-win32-x64.node` to the same relative path on
Windows and import `bridge/node/index.mjs` there. Running
`node bridge/node/build.mjs` on Windows replaces the copied `.node` file
and leaves `index.mjs` untouched.

## `requires` → exception

When a call from JS breaks a `requires` line, the wrapper throws. The seven generated
wrappers do this as described under "Generated Node-API entries". The other exports have
hand-written wrappers: Rust functions in `src/lib.rs`, some with a further JS wrapper in
`index.mjs`. A hand-written wrapper checks its arguments before it calls the Pruv function
and throws a JS `Error` with code `InvalidArg`. The table lists the conditions and the
messages. For five functions, `index.mjs` passes only the beginning of the string to the
native function, because the result depends only on that part: at most `chars + 1` UTF-16
units for `clipChars`, `offset + 1` for `alignOffset`, 201 for `cutCell`, `root.length + 1`
for `path` in `under` and 129 for `validThread`. In the rows of these five functions, the
length limit therefore applies to the part that is passed on, not to your whole string.

| Call | Condition | Message |
| --- | --- | --- |
| `clipBytes` | `max` outside 0..=1000000 | `clipBytes: max must be in 0..=1000000` |
| `clipBytes` | text > 1000000 UTF-8 bytes | `clipBytes: text must be at most 1000000 UTF-8 bytes` |
| `hostWithin` | host or site > 4096 UTF-8 bytes | `hostWithin: host and site must be at most 4096 UTF-8 bytes each` |
| `versionAtLeast` | a or b > 4096 UTF-8 bytes | `versionAtLeast: a and b must be at most 4096 UTF-8 bytes each` |
| `colLetters` | nonfinite, fractional, negative or > 1e15 number | `colLetters: col must be an integer in 0..=1000000000000000` |
| `termPlain` / `termState` | state not an integer in 0..=11 | `termPlain: state must be an integer in 0..=11` (or `termState: ...`) |
| `decodeBytes` / `looksBinary` | more than 1e12 bytes | `decodeBytes: data must be at most 1000000000000 bytes` (or `looksBinary: ...`) |
| `pngScanlines` / `encodePng` | width, height not integers in 1..=2^40, width × height > 2^40, kind not 1..=3, maxPixels not an integer in 1..=2^36 | `pngScanlines: width must be an integer in 1..=1099511627776` (and similar) |
| `splitText` | max not an integer in 2..=2^40, or text > 5e11 UTF-16 units | `splitText: max must be an integer in 2..=1099511627776` (or `splitText: text must be ...`) |
| `jpegOrientation` | more than 2^40 bytes | `jpegOrientation: data must be at most 1099511627776 bytes` |
| `shrinkPixels` / `shrinkJpeg` | width, height not integers in 1..=65535, orientation not 1..=8, data not 4 × width × height bytes | `shrinkPixels: width must be an integer in 1..=65535` (and similar) |
| `groupTexts` / `chunkLines` / `chunkBlocks` | max not an integer in 2..=2^40, or texts joined with newlines > 2.5e11 UTF-8 bytes | `groupTexts: max must be an integer in 2..=1099511627776` (or `groupTexts: texts joined ...`) |
| `numberRanges` | an element nonfinite, fractional or outside -1e15..=1e15 | `numberRanges: numbers must be integers in -1000000000000000..=1000000000000000` |
| `countListText` / `countListMore` / `countList` | a page or count nonfinite, fractional or outside -1e15..=1e15, pages and counts of different length, max not an integer in 0..=1e9, n not an integer in 0..=1e12 | `countListText: max must be an integer in 0..=1000000000` (and similar) |
| `imageCountText` / `imageCounts` | a page or count nonfinite, fractional or outside -1e15..=1e15, pages and counts of different length | `imageCountText: pages and counts must be integers in -1000000000000000..=1000000000000000` (and similar) |
| `textLineCounts` / `textLines` | text not a string (type error), text > 5e11 UTF-8 bytes, chars nonfinite, fractional or outside -1e15..=1e15 | `pruv: requires violated: crate::text_lines: (len(s) <= 500000000000)` (and similar), or `expected a safe integer in range` when chars is not a safe integer |
| `luhn` | text not a string (type error), text > 1e10 UTF-8 bytes | `pruv: requires violated: crate::luhn: (len(s) <= 10000000000)` |
| `chatRefText` | title or id not a string (type error), title or id > 1e11 UTF-8 bytes | `pruv: requires violated: crate::chat_ref_text: (len(title) <= 100000000000)` (and similar) |
| `tomlString` | value not a string (type error), value > 1e11 UTF-8 bytes | `tomlString: value must be at most 100000000000 UTF-8 bytes` |
| `stripUserInfo` | text not a string (type error), text > 1e11 UTF-8 bytes | `stripUserInfo: text must be at most 100000000000 UTF-8 bytes` |
| `validThread` | text not a string (type error), text > 1e11 UTF-8 bytes | `validThread: text must be at most 100000000000 UTF-8 bytes` |
| `clipChars` | text not a string (type error), chars nonfinite, fractional or outside 0..=1e11, text > 1e11 UTF-8 bytes | `clipChars: chars must be an integer in 0..=100000000000` (and similar) |
| `alignOffset` | text not a string (type error), offset nonfinite, fractional or outside 0..=1e11, text > 1e11 UTF-8 bytes | `alignOffset: offset must be an integer in 0..=100000000000` (and similar) |
| `stamp` | ms not a number (type error), nonfinite, fractional or outside -1e15..=1e15 | `expected a safe integer in range`, or `pruv: requires violated: crate::stamp: ((-1000000000000000 <= ms) && (ms <= 1000000000000000))` when ms is an integer outside the range |
| `oneLine` | text not a string (type error), max nonfinite, fractional or outside 0..=1e11, text > 1e11 UTF-8 bytes | `oneLine: max must be an integer in 0..=100000000000` (and similar) |
| `joinRangeParts` | parts not an array of strings (type error), or the parts together > 1e12 UTF-8 bytes | `joinRangeParts: parts must be at most 1000000000000 UTF-8 bytes in total` |
| `cutCell` | text not a string (type error), or text > 1e12 UTF-8 bytes | `cutCell: text must be at most 1000000000000 UTF-8 bytes` |
| `sheetRange` | totalRows/totalCols not integers in 0..=1e12, or a request field not null/undefined and not an integer with \|v\| <= 2^53 - 1 (a non-number is a type error) | `sheetRange: row must be an integer in -9007199254740991..=9007199254740991` (and similar) |
| `pageRanges` | more than 10^7 elements, or an element nonfinite, fractional or outside -1e15..=1e15 (a non-array is a type error) | `pageRanges: pages must be integers in -1000000000000000..=1000000000000000` |
| `groupedNumber` | value nonfinite, fractional, outside -1e15..=1e15 or -0 (a non-number is a type error) | `groupedNumber: value must be an integer in -1000000000000000..=1000000000000000 (not -0)` |
| `under` | path or root > 1e12 UTF-8 bytes (a non-string is a type error) | `under: path and root must be at most 1000000000000 UTF-8 bytes` |
| `capKeep` | more than 1e7 lengths | `capKeep: at most 10000000 chunks` |
| `capKeep` | max not an integer in -1e15..=1e15 | `capKeep: max must be an integer in -1000000000000000..=1000000000000000` |
| `capKeep` | a length not an integer in 0..=1e9 | `capKeep: lengths must be integers in 0..=1000000000` |
| `evictStop` | more than 1e7 sizes | `evictStop: at most 10000000 versions` |
| `evictStop` | bytes and free of different lengths | `evictStop: bytes and free must have the same length` |
| `evictStop` | limit not an integer in -1e15..=1e15 | `evictStop: limit must be an integer in -1000000000000000..=1000000000000000` |
| `evictStop` | a size not an integer in 0..=1e9 | `evictStop: sizes must be integers in 0..=1000000000` |
| `evictStop` | a free entry neither 0 nor its size | `evictStop: each free entry must be 0 or the size` |
| `indexTerms` | more than 1e7 ids | `indexTerms: at most 10000000 tokens` |
| `indexTerms` | vocab not an integer in 1..=1e7 | `indexTerms: vocab must be an integer in 1..=10000000` |
| `indexTerms` | an id not an integer in 0..vocab | `indexTerms: ids must be integers in 0..vocab` |
| `notePairs` | n0 not an integer in 0..=1e7 | `notePairs: n0 must be an integer in 0..=10000000` |
| `notePairs` | has not 0 or 1 | `notePairs: has must be 0 or 1` |
| `notePairs` | more than 1e7 entries or calls | `notePairs: at most 10000000 entries and 10000000 calls` |
| `notePairs` | has 0 with entries | `notePairs: pre must be empty when has is 0` |
| `notePairs` | an entry or key not an integer in 0..=1e9 | `notePairs: entries and keys must be integers in 0..=1000000000` |
| `cellDate` | ms nonfinite, fractional or outside -8.64e15..=8.64e15 (a non-number is a type error) | `cellDate: ms must be an integer in -8640000000000000..=8640000000000000` |
| `cellStr` | text not a string (type error), or text > 1e12 UTF-8 bytes | `pruv: requires violated: crate::cell_str: (len(s) <= 1000000000000)` |
| `cellInt` | n nonfinite, fractional or outside -(2^53-1)..=2^53-1 (a non-number is a type error) | `cellInt: n must be an integer in -9007199254740991..=9007199254740991` |
| `sha256Hex` | text over 536,870,912 UTF-8 bytes (a non-string is a type error) | `sha256Hex: text must be at most 536870912 UTF-8 bytes` |
| `extractVersionOf` | any part over 134,217,728 UTF-8 bytes (a non-string or missing kind is a type error) | `extractVersionOf: each part must be at most 134217728 UTF-8 bytes` |
| `chunkPage` | page not a safe integer, max not an integer in 2..=2^40, text over 3e11 UTF-16 units (a non-string is a type error) | `chunkPage: page must be an integer in -9007199254740991..=9007199254740991` (and similar) |
| `chunkImage` | max not an integer in 2..=2^40, text over 5e11 UTF-16 units (a non-string is a type error) | `chunkImage: max must be an integer in 2..=1099511627776` (and similar) |
| `clipSheetCell` / `renderClipSheet` | sheet not 5740800 bytes, index not 0..=3, width/height not integers in 1..=65535, outW not 1..=768, outH not 1..=432, data not 4 × width × height bytes, label > 1000000 or number > 4096 UTF-8 bytes | `clipSheetCell: width must be an integer in 1..=65535` (and similar) |
| `kindCode` / `extensionAt` / `kindOf` / `extensionOf` | name > 1e12 UTF-8 bytes | `kindCode: name must be at most 1000000000000 UTF-8 bytes` (or `extensionAt: ...`) |
| `cellRange` | a row or column not an integer in 1..=1e15 | `cellRange: row1 must be an integer in 1..=1000000000000000` (and similar) |
| `sheetChunks` | max not an integer in 1..=2^40, a header longer than 2^40, more than 1e11 pieces, or a piece row/column not an integer in 1..=1e15 | `sheetChunks: max must be an integer in 1..=1099511627776` (and similar) |
| `textAroundPlan` / `textAround` | line not an integer in 1..=1e15, before/after not integers in 0..=1e15, maxBytes not an integer in 0..=2^40, bytes not a Uint8Array/Buffer or longer than 2^40 | `textAroundPlan: line must be an integer in 1..=1000000000000000` (and similar) |
| `parseHtmlRecords` / `parseHtml` / `docxPartsRecords` / `docxParts` | html not a string or longer than 2^38 UTF-8 bytes | `parseHtmlRecords: html must be at most 274877906944 UTF-8 bytes` |
| `tokenizeRecords` / `tokenize` | text not a string or longer than 2^38 UTF-8 bytes | `tokenizeRecords: text must be at most 274877906944 UTF-8 bytes` |
| `rowTextPieces` / `rowPieces` | rowNo not an integer in 1..=1e15, max not an integer in 1..=2^40, or texts joined with newlines > 1.8e11 UTF-8 bytes | `rowTextPieces: rowNo must be an integer in 1..=1000000000000000` (and similar) |

Where a wrapper expects a number or a string and gets another JS type, Node-API throws a
type error with code `NumberExpected` or `StringExpected`. Where a generated wrapper
expects bytes and the value is not a Uint8Array or Buffer, it throws `InvalidArg`. A
number outside its range also gives `InvalidArg`. So does a fraction wherever the table
says "fractional" or "not an integer": those wrappers, `colLetters` among them, take the
JS number as a float and check it before they convert it to an integer. Not every wrapper
does this. `clipBytes`, for one, takes `max` through Node-API's own integer conversion.

## UTF-16 → UTF-8

By default, Node-API converts JS strings to UTF-8, replacing lone surrogates
with U+FFFD. All byte limits count UTF-8 bytes. `splitText`, `chunkPage` and
`chunkImage` pass UTF-16 units unchanged, preserving lone surrogates.

## CI

`.github/workflows/node-bridge.yml` regenerates with `--check` on Ubuntu. In the same job it
also builds those Pruv sources as WebAssembly modules (`bridge/wasm/build.py`). Then it builds
the bridge and checks that it loads on macOS (arm64 and Intel), Windows and Linux. It runs on
manual dispatch and on pushes to `main` that touch the bridge, its Pruv sources, the compiler
or the workflow itself.
