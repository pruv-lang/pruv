# LMAP-VF · mediahead

Pure port of the file-head and name rules in `src/backend/files.ts` from Lair commit `dc75b47387aa08588e86098859d61bbf3e1d59a4` (short `dc75b4738`, read-only source): the brand / atom / MPEG bit-rate tables, `copyName` + `COPY_TEMPORARY`, `safeName`, `completeUtf8End`, the chunk arithmetic of `readRuleChunkAt`, `memoryFileName`, `memoryHead`, `imageType`, `mpegFrame`, `audioHeader`, `thumbnailMedia` and `headerMedia`, plus `zipHead` (`src/backend/office-thumbnail.ts`) and the Office extension set (`src/shared/file-types.ts`). Base: Pruv `3f4bc749` (main).

## Step 0 · design

- Bytes are `[u8]`; every position is `usize`, every byte `u8` (hand Rust never widens to i64, LMAPHE-S1).
- Each 4-byte tag test (`toString('latin1'|'ascii', a, b) === 'xxxx'`, `readUInt32BE`, `readUInt32LE`) is one word compare against a decimal constant: hand `u32::from_be_bytes`, Pruv `load_be` / `load_le` (an i64 word; SPEC has no u32 load). The `IMAGE_BRANDS` / `AUDIO_BRANDS` / `QUICKTIME_ATOMS` sets are `||` chains of words. `MPEG_KBPS` is a const table in hand Rust and a 75-byte static text (`kbps / 8 + 35` per entry) in Pruv (SPEC has no const array).
- `imageType` returns `Option<Image>`, `headerMedia` / `thumbnailMedia` return `Media { Image, Audio, Video, Pdf, Document, Nothing }`; `fileKind(name) === 'audio'` is the host bool `audio_name` and `OFFICE_EXTENSIONS.has(extname(name).toLowerCase())` the host bool `office_name` (Node `extname` and the Set stay host). `Document` is a head nothing else claimed that passes `zip_head` under an Office name.
- The SVG test (`toString('utf8')`, BOM strip, `trimStart`, `startsWith('<')`, `toLowerCase().includes('<svg')`) is a byte walk: JS whitespace skipped with `head_space` (the `[u8]` form of [ghwatch](../ghwatch/) `space_width`), then an ASCII-folded `<svg` scan. U+FFFD from an invalid sequence is neither whitespace nor `<`, and no non-ASCII character lower-cases to `<`, `s`, `v` or `g`, so the raw bytes decide the same.
- `safe_name(base)` takes the host's `basename(path)` and builds one String (forbidden bytes are ASCII, so replacing keeps every length and the 180-byte cut is found first). The `'.'` / `'..'` test is unreachable after the trailing strip. `copy_name(name)` decides `name === safeName(name) && !COPY_TEMPORARY.test(name)` without building a String.
- `memory_file_name`: `name.length <= 255` counts UTF-16 units from the UTF-8 bytes.
- `memory_head(text) -> Head { kind, description }` (both `Option<String>`, owned: a borrowed struct result is GAPFIX-14 stage 5). The lazy `[\s\S]*?` group ends at the first `\r?\n---`; `^\s*type:\s*(.+)$` matches when everything before the last line terminator (`\r`, U+2028, U+2029) of the rest is whitespace and something follows it; the value is the JS-trimmed rest, quotes stripped (no terminator can remain inside), cut at 200 UTF-16 units.
- `readRuleChunkAt`: the file read and handle checks stay host. rs/llvm refuses f64 parameters (LG-26), so the host turns `offset` / `maxBytes` into `Option<i64>` (non-finite -> None, else `Math.floor` saturated to i64). `chunk_window(offset, max_bytes, size) -> Option<Window { start, length }>` (None = `too-large`) and `chunk_plan(window, start, size) -> Option<Cut { from, to, next, more }>` (None = `not-text`); the fatal decode is `utf8_valid` (= `str::from_utf8`).
- Hand Rust and Pruv share the same shape. Pruv-only guards the verifier needs and that never fire: `is_char_boundary` after an ASCII byte (`safe_name`, `clean`, `memory_head`), the terminator-width bound in `clean`, `to < from` in `chunk_plan`.

Entries: `image_type`, `mpeg_frame`, `audio_header`, `header_media`, `safe_name`, `copy_name`, `memory_file_name`, `memory_head`, `complete_utf8_end`, `chunk_window`, `chunk_plan`.

## Known differences (KD)

- KD-1: Node's `'ascii'` decoder drops the high bit (`Buffer.from([0xd2, 0x49, 0x46, 0x46]).toString('ascii') === 'RIFF'` on Node 26.4), so `imageType` accepts high-bit look-alikes of `RIFF` / `WEBP` / `GIF8`. The port compares bytes; the judge's spec swaps those two lines to `'latin1'`.
- KD-2: `memoryHead`'s `.slice(0, 200)` can cut a surrogate pair and keep the lone high half (UTF-8 output turns it into U+FFFD); the port cuts before the whole character; the spec drops a trailing lone high surrogate after the slice.
- Host work, not ported: file IO, `realpath`, `openRegular`, `verifyOpenFile`, `basename`, `extname`, `fileKind`, the JS number conversion of `offset` / `maxBytes`.

## Oracle

Lair's own code: Node checks the SHA-256 of the exact line ranges at `dc75b4738`: `src/shared/file-types.ts` 16, `src/backend/office-thumbnail.ts` 21-23, `src/backend/files.ts` 23, 36, 38-50, 60-62, 80-87, 172, 210-217, 224-259, 262-264, 266-279, 282-288, 409-421, 427-454, 461-466, 468-497, then runs them type-stripped with stubs (see the top of `judge.mjs`). Every case is answered by the KD spec (the same lines with the three swaps); `--count` reports how many cases JS and the spec disagree. Cases are fixed grids (every MPEG header byte pair with a step, reserved and long names, frontmatter layouts, chunk offsets / sizes including `NaN`, `Infinity`, negatives, fractions and a 2 MiB file, ZIP and near-ZIP heads against Office-looking names, control characters around the extension). `run.py` computes `office_name` with a Python copy of Node's posix `extname`; the judge runs the real `extname` line, so every case checks the copy plus seeded random heads, names, memory files and rule files.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with `git show dc75b4738:<path>`) or `--lair-copy DIR` holding `src/backend/files.ts`, `src/backend/office-thumbnail.ts` and `src/shared/file-types.ts` at the pinned commit.

```sh
python3 bench/l3/mediahead/run.py --only cases --seed 1 --random 10000
python3 bench/l3/mediahead/run.py --only mutants
python3 bench/l3/mediahead/run.py --smoke
```

`--smoke` equals `--only perf`: time, allocation count, peak live heap and process max RSS per cell, with the ratio to hand Rust. Cells (brief sizes): header_media M 1000000 x 64-byte heads (13 kinds, the 13th a ZIP head; `office_name` true on a quarter of the calls), L 10000 x 64 KB text heads (PDF and SVG scans); audio_header M 1000000 (Ogg pages, MPEG and ADTS frames); safe_name M 1000000 names (3/4 of 64 bytes with forbidden characters, 1/4 of 244 bytes of Hangul for the 180-byte cut); memory_head M 200000 x 2 KB; chunk_plan M 1000000 window + cut + UTF-8 checks of 256-byte windows.
