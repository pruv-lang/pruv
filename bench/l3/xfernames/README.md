# bench/l3/xfernames — LMAP-AD: transfer names and text cuts from Lair

Lair source: `/Users/spica4345/Projects/lair` at commit **657ef63e** (657ef63e1320da98ee1498670afb17dae220bfff), read only.
Only the pure functions are ported; there is no IO.

| Piece (Lair 657ef63e) | Hand Rust (`hand/xfernames.rs`) | Pruv (`root.pruv`) |
|---|---|---|
| `src/backend/transfer/folder.ts` `entryPathValid` | `entry_path_valid(&str) -> bool` | `pub fn entry_path_valid(path: str) -> bool` |
| folder.ts `linkInside` | `link_inside(&str, &str, bool) -> bool` (the stack is a depth counter) | `pub fn link_inside(dir: str, target: str, windows: bool) -> bool`, same counter |
| folder.ts `RESERVED`, `badWindowsName` | `reserved(&[u8])`, `bad_windows_name(&str) -> bool` | `fn reserved(w: str, end)`, `pub fn bad_windows_name(part: str) -> bool` |
| folder.ts `safeRootName` | `safe_root_name(&str, i64) -> String` | `pub fn safe_root_name(name: str, platform: i64) -> String`; `platform` is an i64 code, `PLATFORM_WIN32 = 1` (LMAPK-N2: an enum param on a host entry) |
| folder.ts `safeComputerName` | `safe_computer_name(&str) -> String`, hand code-point loop | same loop over `name.chars()` |
| `src/backend/requests/common.ts` `cutTitle` | `cut_title(&str, i64) -> String` | `pub fn cut_title(text: str, max: i64)` + driver `cut_title_default_test(text)` for the default `max = 48` |
| `src/backend/requests/ai-result.ts` `alignOffset`, `clipChars` (with `isHigh/LowSurrogate`) | `align_offset(&[u16], i64)`, `clip_chars(&[u16], i64) -> &[u16]` + `clip_chars_len_test` | `[u16]` (UTF-16 units); `clip_chars` returns `ref [u16] from(text)`, not a host entry (LMAPA-G3), so the driver `clip_chars_len_test` is |
| `src/documents/sheets.ts` `colLetters` | `col_letters(i64) -> String` (insert at 0) | `string_prepend_char`; `Math.floor((n - 1) / 26)` with `n >= 1` is i64 division (LG-20 avoided) |
| sheets.ts `csvName` | `csv_name(&str) -> String` | two scans + `subview` |
| `src/remote/phone-contract.ts` `utf8ByteLength` | `utf8_byte_length(&[u16]) -> i64` | `[u16]` |

Contracts pin the boundary values of each piece (37 `ensures`), for example: `entry_path_valid` is false for `""`, a
leading or trailing `/` and `"."`; `link_inside` is false for an empty or absolute target; `bad_windows_name` is true
for a trailing `.`/space or a control first byte; `safe_root_name` is never empty, gives `folder` for `""` and keeps the
length off Windows; `safe_computer_name` gives `computer` for `""`; `cut_title` never grows the text and gives `""` for
`max == 0`; `align_offset` and `clip_chars` are pinned exactly; `col_letters` gives `""` for `col <= 0` and
`64 + col` for `1..=26`; `utf8_byte_length` is between `len` and `3 * len`.

## Boundary decoding

- `str` pieces (names, paths, titles) take valid Unicode only: the harness decodes the judge's UTF-16 units with
  `String::from_utf16(..).unwrap()`, so lone surrogates are not generated for them.
- `alignOffset`, `clipChars` and `utf8ByteLength` work on UTF-16 units, so they take `[u16]` and the cases include
  lone and paired surrogates.
- Callers of `clipChars` and `cutTitle` pass `max >= 0` (`requires`). `colLetters` requires `col <= 10^12` (the
  loop's length bound; a sheet column is at most 16384). `cutTitle`, `safeRootName` and `safeComputerName` require
  input below 2^30 bytes (the push bound; LMAPI-N2 checks entry requires at run time).

## Intent / bug / accident

| TS behaviour | Kind | Port |
|---|---|---|
| `RESERVED` with `/i` (non-unicode): folds ASCII letters only (`ſon`, Kelvin `K`, `İ`, full-width `ｃ` are not reserved) | intent | ASCII A-Z fold; cases include those letters |
| `badWindowsName` tests the device name on `part.split('.')[0]` (`CON.txt`, `con.a.b` are bad) | intent | same |
| `COM¹`/`LPT²` are not matched by `com[1-9]`, though Windows reserves them | bug (in Lair), kept | same as TS; cases include `com¹` |
| `safeRootName` keeps trailing `.`/space off Windows, strips them on Windows | intent | same |
| `safeComputerName` caps at 64 code points (`[...clean]`), not 64 UTF-16 units | accident (the cap is a length guard) | code points, same as TS |
| `\s`, `trim`: the JS white space set (9-13, 32, 160, 5760, 8192-8202, 8232, 8233, 8239, 8287, 12288, 65279) | intent | hand `js_space` with exactly that set (Rust `is_whitespace` differs: it has U+0085, lacks U+FEFF), so no KD row |
| `cutTitle` counts UTF-16 units and steps back over a split surrogate pair | intent | units counted per char (2 for `>= 0x10000`); cut at the char boundary |
| `cutTitle`: `space > max / 2` is a float compare | intent | `2 * space > max`, exact for integers |
| `cutTitle` negative `max` / non-integer `max` | accident, not ported | `requires 0 <= max` |
| `csvName('.a')` is `표` (the whole name is an extension) | accident, kept | same |
| `utf8ByteLength`: a lone surrogate counts 3 bytes (U+FFFD) | intent | same |
| `colLetters`: `col <= 0` gives `""` | intent | same, pinned by `ensures` |

KD rows: none. Every TS behaviour above is matched exactly, so the judge has no known differences.

## Structure

| | Hand | Pruv |
|---|---|---|
| Loops | one byte loop per scan (path pieces, link depth, Windows name, csv ends), one `chars()` loop per name builder, one `chars()` loop in `cut_title` | same |
| `cut_title` | one walk: builds `plain` and records `fit` / `space_byte` as byte lengths of `plain` at a push, then `truncate` | same (`string_truncate`; the cut points are char starts because they are lengths of `plain` at a push) |
| Allocation | `String::with_capacity(len)` for the three name / title builders, `String::new` + `insert(0, c)` for columns | `string_with_capacity(len(..))`, `string_new` + `string_prepend_char` |
| Results | `clip_chars` returns a slice of the input | `ref [u16] from(text)` |

Structure difference: none.

## Results (2026-12-04, Mac)

- Judge: 14 pieces, 63 lines cut from the Lair copy; `run.py` checks each piece is a run of lines of the copy.
- Cases: 24802 (boundaries + 2000 random rounds, seed 1) on rs/rust and rs/llvm: 0 unexplained differences, no known
  differences.
- Mutants: 20 of 20 killed (13 detected by the cases, 7 rejected by the verifier).
- Perf (Mac under load, not a quiet lane; median of 9 rounds, ratio = Pruv / hand):

| Cell | n | rs/rust | rs/llvm |
|---|---|---|---|
| path (`entry_path_valid` + `link_inside`) | 10k / 200k | 0.57 / 0.84 | 0.99 / 0.98 |
| names (`safe_root_name` + `safe_computer_name`) | 10k / 200k | 1.19 / 1.03 | 1.45 / 1.44 |
| title (`cut_title`, 48) | 10k / 200k | 0.97 / 0.88 | 2.17 / 2.12 |
| cols (`col_letters` 1..=n) | 10k / 200k | 1.06 / 1.07 | 2.39 / 2.48 (3x the allocations of hand) |

LG-LLVM-3 rerun (2026-12-04, PC Linux lane, median of 9; allocations equal to hand in every cell on both back ends):

| Cell | n | rs/rust | rs/llvm |
|---|---|---|---|
| path | 10k / 200k | 0.97 / 0.96 | 1.01 / 1.01 |
| names | 10k / 200k | 1.09 / 1.09 | 1.30 / 1.28 |
| title | 10k / 200k | 1.06 / 1.09 | 1.71 / 1.78 |
| cols | 10k / 200k | 1.07 / 1.03 | 1.10 / 1.02 |

LMAPAD-N1: the 3x allocations of `col_letters` on rs/llvm came from the String grow rule. The inline grow took the exact
needed size for the first push, so each `string_prepend_char` / `push_char` on an empty String grew 1 -> 2 -> 4 bytes.
llvmgen now applies Rust's `RawVec` minimum non-zero capacity (8 for bytes) on the amortized path, and pushes the
char's UTF-8 bytes straight into the buffer (no per-char temporary). Allocations now equal hand. `cut_title` is still
~1.7x on rs/llvm with equal allocations (the `chars()` decode and per-push length guards); carried in work/lgllvm3 NOTES.

## How to run

```
python3 bench/l3/xfernames/run.py                 # cases, mutants, perf
python3 bench/l3/xfernames/run.py --only cases    # judge + both backends
python3 bench/l3/xfernames/run.py --only mutants
python3 bench/l3/xfernames/run.py --only perf --sizes 10000,200000 --rounds 9
python3 bench/l3/xfernames/run.py --lair-copy DIR # a dir holding the five files at 657ef63e (lanes without the Lair repo)
```

Needs `node` (with `stripTypeScriptTypes`), `rustc`, the built `pruvc-rs` and, for rs/llvm, the LLVM tools that
`bench/l3/supervisor/common.py` finds.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | cols n=10000 | 1.048 (0.672-1.682) | noise band (over median) |
| rs/rust | names n=10000 | 0.884 (0.865-0.953) | at or under hand |
| rs/rust | path n=10000 | 0.942 (0.725-1.033) | noise band (under median) |
| rs/rust | title n=10000 | 0.964 (0.931-0.993) | at or under hand |
| rs/rust | cols n=200000 | 1.038 (1.003-1.172) | over hand in every run |
| rs/rust | names n=200000 | 0.951 (0.916-0.956) | at or under hand |
| rs/rust | path n=200000 | 0.927 (0.821-1.074) | noise band (under median) |
| rs/rust | title n=200000 | 0.997 (0.991-1.031) | noise band (under median) |
| rs/llvm | cols n=10000 | 1.000 (0.657-1.018) | noise band (under median) |
| rs/llvm | names n=10000 | 1.025 (0.957-1.355) | noise band (over median) |
| rs/llvm | path n=10000 | 0.931 (0.719-0.949) | at or under hand |
| rs/llvm | title n=10000 | 1.410 (1.034-1.791) | over hand in every run |
| rs/llvm | cols n=200000 | 0.980 (0.957-1.105) | noise band (under median) |
| rs/llvm | names n=200000 | 1.023 (0.945-1.088) | noise band (over median) |
| rs/llvm | path n=200000 | 0.944 (0.909-1.012) | noise band (under median) |
| rs/llvm | title n=200000 | 1.395 (1.082-1.415) | over hand in every run |
