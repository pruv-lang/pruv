# bench/l3/importcsv — LMAP-AI: import checks

Six Lair checks on imported bytes and names, ported from the Lair source at commit **657ef63e**
(`/Users/spica4345/Projects/lair`, read only). Hand Rust came first (`hand/importcsv.rs`); the Pruv port (`root.pruv`)
keeps its structure, same functions in the same order (run.py checks the names). Node only judges the output.

| Lair source (657ef63e) | Port | What it does |
|---|---|---|
| `src/desktop/browser/import/csv.ts:5-31` `parseCsv` | `parse_csv` (+ `end_row`, state `Rows`) | RFC 4180 rows: quoted fields with `""` and line breaks, CR / LF / CR LF, a leading BOM, blank lines dropped |
| `csv.ts:33-57` `URL_NAMES`..`OTP_NAMES`, `mapPasswordRows` | `map_password_rows` (+ `same_name`, `find`, `owned`, `cell`) | header columns by name (trimmed, lower-cased); `null` without a url or password column; url / otpauth trimmed |
| `src/desktop/browser/import/protocol.ts:5` `ImportLogin` (type only, copied) | `Logins` fields | |
| `src/documents/zip.ts:2-21` `zipUncompressedTotal` | `zip_uncompressed_total` (+ `u16le`, `u32le`) | sum of the central directory sizes; `null` damaged, `Infinity` zip64 shapes |
| `src/documents/decode.ts:14` `looksBinary` | `looks_binary` | a NUL in the first 8 KiB |
| `src/desktop/browser/format.ts:3-6` `safeDownloadName` | `safe_download_name` (+ `dropped`, `dot_space`) | drop `\` `/` and controls, trim `.` and white space, cut at 200 UTF-16 units, `download` if empty |
| `src/shared/code-completion.ts:13-19` `completionBlockedName` | `completion_blocked_name` (+ `same_at`, `ends_with`) | the last path name is `.env*`, `.dev.vars`, `secrets.yml`, `*.pem/key/cert/crt` (any case), or empty |

Skipped as the brief says: `decodeBytes` (euc-kr), `formatBytes` (`toFixed`), the rest of protocol.ts.

Shapes: `string[][]` is flat `Vec<String>` cells + `[i64]` row ends (exclusive cell index), as LMAP-E (LMAPAI-G1: a
nested `Vec<Vec<String>>` result is not admitted). `{ items: ImportLogin[] } | null` is `Logins { found, url, username,
password, otpauth, has_otp }`, one vector per field (`has_otp[k]` false when item k has no `otpauth`). The `endRow`
closure is a private fn over an `inout` state record. `number | null | Infinity` is `i64` with `ZIP_DAMAGED = -1` and
`ZIP_UNKNOWN = -2` (65534 * (2^32 - 2) fits i64 and a double exactly).

## Run

```
python3 bench/l3/importcsv/run.py --only cases      # 4160 cases (boundaries + 4000 random), Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/importcsv/run.py --only mutants    # 39 string mutants of root.pruv (rs/rust)
python3 bench/l3/importcsv/run.py --only perf --rounds 41   # M/L cell (n = 2000, 20000) vs hand
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show 657ef63e:...`), or `--lair-copy DIR` holding the
six `src/` files at that commit. run.py copies the judged lines (97 lines in 6 pieces, each asserted once against the
file) into `work/lair/lair.ts` (+ `protocol.ts`), and `spec.ts` = the same lines with the port's KD rules; judge.mjs runs
both. It also checks the four header-name arrays of root.pruv and the hand against the TS literals. On rs/llvm the
whole file is refused with the exact error below, then the part above the `ENTRIES` line is compiled and run; the two
entries print `wait`. Outputs go to `work/` (ignored).

## Results (2026-12-04, PC Linux lane)

- rs/rust: 4160 cases, 0 unexplained differences; KD judged by spec: 624 (P 191, S 431, K 2).
- rs/llvm: refused as expected, `codegen/unsupported_type` "host entry crate::parse_csv has owned collections in its
  signature, which have no C ABI" (the first entry; map_password_rows has the same shape). The core runs: 4160 cases,
  0 unexplained differences, 1867 C / P cells `wait`.
- Mutants 39/39 killed: 28 detected by cases, 11 rejected by the prover (contracts pin white space, ASCII lower case,
  the dropped bytes, the 8192 window, the 200 cut, the separator scan, the empty-row drop, the null rule). Two first
  picks were equivalent and replaced (comments in run.py): `quote_open` without `len(field) == 0` (a closing quote is
  never followed by `"`), and CR LF skipping LF -> CR (the LF would only end a dropped one-empty-field row).
- Perf, median of 41 rounds, ratio Pruv / hand, allocations per round equal on every row. The PC lane is shared and
  noisy: an earlier 9-round run gave rs/rust M 1.35 / 1.36 / 1.12 / 1.43 (blocked / csv / logins / names) and rs/llvm L
  blocked 0.84, so single rows move by ±0.4; a quiet-lane run is carried.

| Back end | Cell | n | Pruv ns | hand ns | ratio | allocs Pruv / hand |
|---|---|---|---|---|---|---|
| rs/rust | blocked (n paths) | 2000 | 27,942 | 29,953 | 0.933 | 0 / 0 |
| rs/rust | csv (one CSV of n rows) | 2000 | 627,861 | 656,816 | 0.956 | 10814 / 10814 |
| rs/rust | logins (n rows) | 2000 | 240,058 | 243,732 | 0.985 | 7239 / 7239 |
| rs/rust | names (n names) | 2000 | 965,111 | 1,002,461 | 0.963 | 8593 / 8593 |
| rs/rust | zip (n entries) | 2000 | 3,513 | 4,597 | 0.764 | 0 / 0 |
| rs/rust | blocked | 20000 | 490,962 | 526,943 | 0.932 | 0 / 0 |
| rs/rust | csv | 20000 | 7,615,084 | 7,593,124 | 1.003 | 108100 / 108100 |
| rs/rust | logins | 20000 | 2,934,720 | 2,984,303 | 0.983 | 72057 / 72057 |
| rs/rust | names | 20000 | 11,228,699 | 11,392,702 | 0.986 | 85793 / 85793 |
| rs/rust | zip | 20000 | 38,742 | 49,774 | 0.778 | 0 / 0 |
| rs/llvm | blocked | 2000 | 29,487 | 34,397 | 0.857 | 0 / 0 |
| rs/llvm | names | 2000 | 1,005,947 | 1,052,255 | 0.956 | 8593 / 8593 |
| rs/llvm | zip | 2000 | 3,692 | 5,086 | 0.726 | 0 / 0 |
| rs/llvm | blocked | 20000 | 755,948 | 527,117 | 1.434 | 0 / 0 |
| rs/llvm | names | 20000 | 10,931,093 | 11,301,187 | 0.967 | 85793 / 85793 |
| rs/llvm | zip | 20000 | 40,549 | 56,566 | 0.717 | 0 / 0 |

rs/llvm csv / logins wait (hand only: 664,198 / 248,663 at 2000).

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `u16le`, `u32le`, `zip_uncompressed_total` | `&[u8]` in, `i64` out (two sentinels) | EOCD scan back over the 64 KiB window; one record loop | none |
| `looks_binary` | `&[u8] -> bool` | one byte loop over `min(len, 8192)` | none |
| `is_space`, `lower`, `dropped`, `dot_space` | `u8` in | none | none |
| `safe_download_name` | `&str -> String` | trim front, cut scan (UTF-16 units from lead bytes), trim back, copy kept runs | one `String`, `push_str` per kept run |
| `same_at`, `ends_with`, `completion_blocked_name` | `&str` in, `bool` out | last-separator scan back; ASCII compare loops | none |
| `end_row`, `parse_csv` | `&mut Rows` / `inout Rows`; `&str -> Csv` | one byte loop; field text appended in runs `text[lo..i]` | one `String` per cell (moved into `cells`), `ends` push per row |
| `same_name`, `find`, `owned`, `cell`, `map_password_rows` | `&[String]` + `&[i64]` in, `Logins` out | header scan per name table; one row loop | one `String` per output field |

## Intent / bug / accident

- parseCsv. Intent: RFC 4180 with `""` escapes and quoted line breaks, blank lines skipped, BOM dropped. Accidents
  kept as TS does them: a `"` opens a quote only at the start of a field (`a"b` keeps the quote); text after a closing
  quote joins the field (`"a"b` -> `ab`); an unclosed quote runs to the end; a lone CR ends a row; a row of one empty
  field (`\n\n`, but also a row that is just `""`) is dropped.
- mapPasswordRows. Intent: columns by header name, null without url or password. Accidents kept: the first matching
  column wins; short rows give `''`; username and password are not trimmed, url and otpauth are; an otpauth that trims
  to empty is absent; rows of a header-only file give an empty item list.
- zipUncompressedTotal. Intent: a size check before unzipping. Accidents kept: the last EOCD signature in the window
  wins even inside a comment; a record that overlaps the end record is read as one (pinned by a case).
- looksBinary, completionBlockedName: no surprises; an empty last name (`a/`) is blocked.
- safeDownloadName. Accident -> KD-3: `slice(0, 200)` can leave a lone high surrogate.
- Bugs: none found.

## Known differences (spec judge)

| Row | TS | Port | Cases (seed 1) |
|---|---|---|---|
| KD-1 | `\s` and `trim()` include Unicode white space (U+00A0, U+3000, U+FEFF, U+2028, ...) | ASCII 9..13 and 32 | most of P 191, S 431 |
| KD-2 | `toLowerCase()` maps non-ASCII (U+212A KELVIN -> `k`, U+0130) | ASCII A-Z only | K 2 (`x.Key`) |
| KD-3 | `slice(0, 200)` cuts inside a surrogate pair (lone high surrogate, then U+FFFD in UTF-8) | stops before a char that would cross 200 units | S (`'x' * 199 + '😀'`) |

## Gaps

- LMAPAI-G1 (new): a nested `Vec<Vec<String>>` result (`string[][]`) is not admitted; flat cells + row ends instead.
- rs/llvm: `parse_csv`, `map_password_rows` wait (LG-27 LLVM half, Vec<String> in a host entry signature; LG-LLVM-2).
