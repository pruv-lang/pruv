# bench/l3/pathcmp — LMAP-Y: path compare

Lair's path comparison helpers, ported from the Lair source at commit **657ef63e**
(`/Users/spica4345/Projects/lair`, read only). Hand Rust came first (`hand/form.rs`, `hand/cmp.rs`, `hand/pieces.rs`);
the Pruv ports (`form.pruv`, `cmp.pruv`, `pieces.pruv`) keep its structure. Node only judges the output.

| Lair source `src/backend/path-compare.ts` (657ef63e) | Port | What it does |
|---|---|---|
| `DRIVE_RELATIVE` (16), `windowsForm` (19) | `form::windows_form` (+ `long_prefix`, `unc_prefix`, `device_prefix`, `drive_root_at`, `drive_relative_at`); entry `cmp::windows_form -> Option<String>` | `/` → `\`, `\\?\UNC\` → `\\`, `\\?\X:\` → `X:\`, other `\\?\` and any `\\.\` → none, drive-relative `X:` → none, drive letter upper-cased |
| `comparePaths` (33) | `form::compare_paths` (+ `compare_forms`, `eq_ignore_ascii_case`, `fold_eq`); entry `cmp::compare_paths(.., platform: i64) -> i64` | same / case / different (0 / 1 / 2) after `windowsForm` on win32 |
| `samePath` (46) | `form::same_path`; entry `cmp::same_path` | `compare_paths == same` |
| `withinKey` (98) | `form::within_key`; entry `cmp::within_key` | equal → `allowSame`; else prefix test with one separator added unless the root key already ends with it |
| `LONG_UNC_ROOT` (50), `rootOf` (53), `pathPieces` (59) | `pieces::long_unc_root`, `win32_root`, `root_len`, `run_end`, `next_piece`, `path_pieces_of`; entry `pieces::path_pieces(path, has_below, below, platform: i64) -> Vec<String>` | every prefix of the path that ends at a part, from the root down, joined without collapsing `..`; with `below`, only the pieces after the first one that is `samePath` to it |

Not ported (brief): `insideKey` / `withinPath` (`resolve` uses the cwd) and the fs functions.

Platform codes at the entries: 0 win32, 1 darwin, anything else other (the TS takes any `NodeJS.Platform`; every
value but `win32` / `darwin` compares as given, so the judge maps "other" to `linux`).

Three Pruv files, two roots: `form.pruv` is the shared child (`mod form;`); `cmp.pruv` holds the entries rs/llvm can
build, `pieces.pruv` the bare `Vec<String>` result that waited there (LG-27, since closed), so one gap did not block the other.
Both bindings go into one runner crate: the second root is built with `--cfg pruv_shared_host="<pkg>"` and without its own
runtime object, so the crate defines the `pruv_host_*` hooks once (LLVMSLOW-C2).

`rootOf` is written by hand: posix root `/` or empty; win32 `LONG_UNC_ROOT` first, then Node's `win32.parse(path).root`
(`\\server\share\`, `\\server\share` at the end, a lone `\` / `\\server`, `X:`, `X:\`). No Node root form reached by the
cases differs, so there is no root KD row.

## Run

```
python3 bench/l3/pathcmp/run.py --only cases     # 41249 generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/pathcmp/run.py --only mutants   # 9 string mutants of form.pruv / pieces.pruv (rs/rust)
python3 bench/l3/pathcmp/run.py --only perf --rounds 11 --sizes 10000,1000000   # M/L cell vs hand
```

`cases` needs Node 26 (type stripping) and the Lair checkout (`git show 657ef63e:src/backend/path-compare.ts`), or
`--lair-copy DIR` holding that file at that commit (the PC Linux lane has no Lair repo). The file imports only
`node:fs` / `node:path`, so the judge imports it as written. The judge prints three columns per case: the TS as
written, the TS with `normalize()` = identity, and the TS with also ASCII `toLowerCase()`; the last is the spec judge
of the known differences below. On rs/llvm `pieces.pruv` must fail with exactly `codegen/unsupported_type`; any other
error is a failure. Outputs go to `work/` (ignored).

## Intent / bug / accident

- Intent, kept: the windowsForm table above; `..` not collapsed; `\` is a separator only on win32; `withinKey` adds
  one separator unless the root key ends with it; a `below` that matches no piece keeps the whole list.
- Accidents, kept as the TS does them (no row): an empty `below` counts as no `below` (`!below`); `\\?\UNC\` with no
  server still becomes `\\` + rest; the darwin and other separator in `withinKey` is `/` only.
- Known differences (spec judge = third judge column):

| Row | TS | Port | Why | Cases reached |
|---|---|---|---|---|
| KD-1 | `toLowerCase()` is Unicode (`É`/`é`, `Σ`, Kelvin sign `K` → `k`, `İ`) | ASCII folding (`eq_ignore_ascii_case`); non-ASCII letters that differ only by case are `different` | accident: the TS meant "case only differs", neither rule is NTFS/APFS's own table; ASCII is what the port can state exactly | 353 |
| KD-2 | darwin `normalize('NFC')` both sides | compares bytes as given; the caller passes NFC text (LG-19: no NFC in Pruv or Rust std) | gap LG-19 | 135 (133 on rs/llvm: the waiting pieces cells) |

## Results (2026-12-04, PC Linux lane)

- rs/rust: 41249 cases, 0 unexplained differences; KD-1 353, KD-2 135 judged by spec.
- rs/llvm: both roots run (LG4b, 2026-12-07): 41249 cases, 0 waiting, 0 unexplained. (Before LLVMSLOW-C2 `pieces.pruv`
  waited (LG-27), then failed to link with a duplicate `pruv_host_alloc`.)
- Mutants 9/9 killed: 3 rejected by the prover (UNC length, device prefix → none, posix `\` not a separator are pinned
  by contracts), 6 detected by cases (drive upper-case, same-root separator, darwin separator, UNC share separator,
  `below` drain end, `X:/` drive root).
- Perf, PC Linux lane (load 6.9 on 20 threads, shared, not quiet; a quiet-lane run is carried), median of 11, ratio
  Pruv / hand. Inputs: n win32 path pairs (drive, long, UNC, `/` mixed, half of them case-changed); `pieces` takes
  `below` = the first half of the other path.

| Back end | Cell | n | Pruv ns | hand ns | ratio | allocs Pruv / hand |
|---|---|---|---|---|---|---|
| rs/rust | compare (win32) | 10,000 | 1,761,446 | 1,610,610 | 1.094 | 20000 / 20000 |
| rs/rust | pieces (win32) | 10,000 | 7,343,179 | 7,326,487 | 1.002 | 193531 / 193531 |
| rs/rust | compare | 1,000,000 | 189,097,001 | 157,571,945 | 1.200 | 2000000 / 2000000 |
| rs/rust | pieces | 1,000,000 | 771,261,062 | 755,112,782 | 1.021 | 19317395 / 19317395 |
| rs/llvm | compare | 10,000 | 2,250,485 | 1,546,272 | 1.455 | 34614 / 20000 |
| rs/llvm | compare | 1,000,000 | 233,581,142 | 161,775,202 | 1.444 | 3482302 / 2000000 |
| rs/llvm | pieces | — | not re-measured since LLVMSLOW-C2 (cases run) | | | |

rs/llvm `compare` allocates more than hand although no `String` leaves the entry; the extra allocations are in the
generated boundary, not in the port (rs/rust is equal). Carried as an observation for the LLVM bundle.

## Structure table (hand Rust vs Pruv Rust output): 0 differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `is_sep`, `is_letter`, prefix tests, `drive_root_at`, `drive_relative_at` | bytes in, `bool` out | none | none |
| `windows_form` | `&str -> Option<String>` | one byte loop, run copies | one `String::with_capacity(n - start + 2)`, `push_str` / `push` |
| `compare_forms`, `eq_ignore_ascii_case` | `&str`, `&str` → enum / `bool` | hand std `eq_ignore_ascii_case`; Pruv the same byte loop (`fold_eq`) | none |
| `compare_paths`, `same_path` | `&str`, `&str`, enum → enum / `bool`; win32 forms owned, compared borrowed | none | two `windows_form` on win32, none elsewhere |
| `within_key` | `&str`, `&str`, `bool`, enum → `bool` | Pruv `eq_range`, hand `starts_with` | none |
| `run_end`, `long_unc_root`, `win32_root`, `root_len` | `&str` → index | `run_end` byte loop | none |
| `next_piece` | `&str` prev + part → `String` | none | one `String::with_capacity(prev + part + glue)` |
| `path_pieces_of`, `path_pieces` | `&str`, flag + `&str`, enum / code → `Vec<String>` | part loop; `below` scan | `Vec::new` + one `String` per piece; `drain(..k + 1)` on the first `same_path` match |

Spellings forced by the language, same structure: the enums cross the entries as codes (LMAPK-N2); `below?: string`
is a flag + `str` (R-6e-31a); contracts cannot call `str` functions or read `Vec<String>` elements, so Pruv spells
out `is_char_boundary` at ASCII cut points and `len(last piece) <= MAX_PATH + 1` before reusing it (both always true
at run time); `if platform != X {` is a local `bool` in both (parser reads the path as a struct literal).
