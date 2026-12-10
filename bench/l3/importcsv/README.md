# bench/l3/importcsv — LMAP-AI / LMAP-XS / LMAP-ZZ: import checks

Six Lair checks on imported bytes and names, ported from the Lair source at commit **dc75b4738** (read only). Hand Rust
came first (`hand/importcsv.rs`); the Pruv port (`root.pruv`) keeps its structure, same functions in the same order
(run.py checks types, fns and per-fn loop / push counts). Node only judges the output. No Lair source text is kept in this folder: run.py slices the
line ranges below from the pinned files.

| Lair source (dc75b4738) | Port | What it does |
|---|---|---|
| `src/desktop/browser/import/csv.ts:5-31` `parseCsv` | `parse_csv -> Vec<Vec<String>>` (+ `end_row`, private state `Rows`) | RFC 4180 rows: quoted fields with `""` and line breaks, CR / LF / CR LF, a leading BOM, blank lines dropped |
| `csv.ts:33-57` `URL_NAMES`..`OTP_NAMES`, `mapPasswordRows` | `map_password_rows` (+ `same_name`, `find`, `owned`, `cell`) | header columns by name (trimmed, lower-cased); `null` without a url or password column; url / otpauth trimmed |
| `src/desktop/browser/import/protocol.ts:6` `ImportLogin` (type only) | `Login` | |
| `src/documents/zip.ts:2-21` `zipUncompressedTotal` | `zip_uncompressed_total` (+ `u16le`, `u32le`) | sum of the central directory sizes; `null` damaged, `Infinity` zip64 shapes |
| `src/documents/decode.ts:14` `looksBinary` | `looks_binary` | a NUL in the first 8 KiB |
| `src/desktop/browser/format.ts:2-7` `stripDownloadName`, `safeDownloadName` | `safe_download_name` (+ `dropped`, `dot_space`) | drop `\` `/` and controls, trim `.` and white space, cut at 200 UTF-16 units, `download` if empty |
| `src/shared/code-completion.ts:13-19` `completionBlockedName` | `completion_blocked_name` (+ `same_at`, `ends_with`) | the last path name is `.env*`, `.dev.vars`, `secrets.yml`, `*.pem/key/cert/crt` (any case), or empty |

Not ported: `shownDownloadName` (format.ts:9, host side: it takes the `redact` callback), `decodeBytes` (euc-kr),
`formatBytes` (`toFixed`), the rest of protocol.ts. `safe_download_name` stays one pass; splitting out a
`strip_download_name` as the TS now does would add an intermediate `String`.

## Shapes (LMAP-XS, old -> new)

| TS | Old port (657ef63e) | Now |
|---|---|---|
| `string[][]` | `Csv { cells: Vec<String>, ends: Vec<i64> }` | `Vec<Vec<String>>` on both, as entry result (LG7-7) and read param (LG7-8, 5d5c5573); LMAP-XS had a `Row` wrapper |
| `{ items: ImportLogin[] } \| null` | `Logins { found, url, .., has_otp }` (a vector per field) | `Option<Vec<Login>>`, `Login { url, username, password: String, otpauth: Option<String> }` |
| `number \| null \| Infinity` | `i64` with `-1` / `-2` | `enum ZipTotal { Damaged, Unknown, Bytes(u64) }` |
| `findIndex` | `i64`, `-1` | `Option<usize>` |
| positions, bytes | `i64` | `usize`, `u8` |

## Run

```
python3 bench/l3/importcsv/run.py --only structure  # types, fns, per-fn loops / pushes: root.pruv vs hand
python3 bench/l3/importcsv/run.py --only cases      # 5359 cases (1183 fixed LMAPWXWY-T1 + 16 row tables + boundaries + 4000 random), Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/importcsv/run.py --only mutants    # string mutants of root.pruv (rs/rust)
python3 bench/l3/importcsv/run.py --only perf --rounds 9    # M/L cells (n = 2000, 20000) vs hand: time, allocations, peak heap
```

`cases` and `mutants` need Node 26 (type stripping) and the Lair repo (`$LAIR_REPO`, default `~/Projects/lair`), or
`--lair-copy DIR` holding the six `src/` files at dc75b4738. `--pruvc PATH` picks the compiler. run.py asserts each
range by number and sha256, writes the judged
line ranges into `work/lair/lair.ts` (+ `protocol.ts`), and `spec.ts` = the same lines with the port's KD rules;
judge.mjs runs both. It also checks the four header-name arrays of root.pruv and the hand against the TS literals.
Outputs go to `work/` (ignored).

## Results (2026-12-10, LMAP-ZZ, compiler of main 5d150359)

- Cases (Mac): 5359 on rs/rust and rs/llvm, 0 unexplained differences, every entry on both; KD judged by spec: 665
  (P 216, S 447, K 2).
- Mutants (Mac, rs/rust): 44/44 killed, 31 by cases and 13 by the verifier. The two equivalent first picks stay
  documented in run.py.
- Perf smoke (PC Linux, 9 rounds, hand and Pruv alternating; not a counted measurement). Ratio = Pruv / hand. Memory is
  one pass; where one number is shown, both sides are equal.

| Cell | n | rs/rust time | rs/llvm time | allocs | peak heap B |
|---|---|---|---|---|---|
| blocked | 2000 | 0.939 | 1.016 | 0 | 0 |
| blocked | 20000 | 1.066 | 1.037 | 0 | 0 |
| csv | 2000 | 1.051 | 1.021 | 14803 | 576133 |
| csv | 20000 | 1.003 | 1.047 | 148086 | 6053974 |
| logins | 2000 | 1.030 | 1.153 | 7200 (llvm 7202) | 343338 (llvm 567920) |
| logins | 20000 | 1.068 | 1.326 | 72002 (llvm 72004) | 5490302 (llvm 8236977) |
| names | 2000 | 0.931 | 0.896 | 8593 | 648 |
| names | 20000 | 0.913 | 0.900 | 85793 | 654 |
| zip | 2000 | 0.993 | 0.987 | 0 | 0 |
| zip | 20000 | 0.976 | 0.996 | 0 | 0 |

- rs/llvm `logins`: the two extra allocations are the row-header block (24 B per row over 32 rows, LMAPLG78-G2) and the
  result `Vec<Login>` moved into the host layout. With the LMAP-XS `Vec<Row>` shape this cell had 92018 allocations and
  2.08x peak heap at n = 20000 (LMAPXS-P10).
- Every cell over 1.0x has a GAPS row (LMAPZZ-P1..P11).

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `u16le`, `u32le`, `zip_uncompressed_total` | `&[u8], usize` in; `u32`; `ZipTotal` out | EOCD scan back over the 64 KiB window (`Option<usize>`); one record loop | none |
| `looks_binary` | `&[u8] -> bool` | one byte loop over `min(len, 8192)` | none |
| `is_space`, `lower`, `dropped`, `dot_space` | `u8` in | none | none |
| `safe_download_name` | `&str -> String` | trim front, cut scan (UTF-16 units from lead bytes), trim back, copy kept runs | one `String`, `push_str` per kept run |
| `same_at`, `ends_with`, `completion_blocked_name` | `&str`, `usize` in, `bool` out | last-separator scan back; ASCII compare loops | none |
| `end_row`, `parse_csv` | `&mut Rows` / `inout Rows`; `&str -> Vec<Vec<String>>` | one byte loop; field text appended in runs `text[lo..i]` | one `String` per cell, one `Vec` per row, all moved |
| `same_name`, `find`, `owned`, `cell`, `map_password_rows` | row `&[String]` (Pruv: read `Vec<String>`), `[&str; N]`; `&Vec<Vec<String>> -> Option<Vec<Login>>` | header scan per name table; one row loop | one `String` per output field, one `Vec<Login>` |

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
| KD-1 | `\s` and `trim()` include Unicode white space (U+00A0, U+3000, U+FEFF, U+2028, ...) | ASCII 9..13 and 32 | most of P 216, S 447 |
| KD-2 | `toLowerCase()` maps non-ASCII (U+212A KELVIN -> `k`, U+0130) | ASCII A-Z only | K 2 (`x.Key`) |
| KD-3 | `slice(0, 200)` cuts inside a surrogate pair (lone high surrogate, then U+FFFD in UTF-8) | stops before a char that would cross 200 units | S (`'x' * 199 + '😀'`) |

## Gaps

- LMAPAI-G1: closed for this folder by LG7-7 / LG7-8 (5d5c5573): no `Row` wrapper.
- LMAPLG78-G1: the two row locals have different names (`header`, `line`).
- LMAPCB-G1: no `[str]` slice, so `find` takes the name table as `[str; N]` (const generic, same in the hand).
- K14G2-S1: on rs/llvm `safe_download_name` returns `PruvText`; the harness reads it through its `Out` trait.
