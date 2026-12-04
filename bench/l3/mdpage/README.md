# mdpage (LMAP-AR): markdown read paging

Lair commit **6b68cbdf**. Ported: `src/desktop/browser/read-markdown.ts` `mdCopyFits` (l352) and `mdPage` (l356), with
`READ_OUTPUT_BYTES` (`read-limits.ts` l9) and the ko / en texts of `src/shared/engine-text-browser-results.ts`
(truncated l31, mdNotInstruction l363, mdArea l364, mdNext l373, mdEnd l375, mdEmpty l376, mdFrames l378) as fixed
tables. Not ported: `markdownScript`, `parseMarkdownRead`.

| file | what |
|---|---|
| `hand/mdpage.rs` | hand Rust, written first |
| `root.pruv` | the port, same fns in the same order (`run.py` checks the names) |
| `judge.mjs` | Node runs the exact Lair lines (`lair.ts`) and the spec (`spec.ts` = lair.ts + KD-1 edit) |
| `harness.rs` | runs hand and Pruv per case line; `perf` lanes |
| `run.py` | source pieces asserted once each at 6b68cbdf, case generation, compare, mutants, perf |

Run: `python3 bench/l3/mdpage/run.py [--only cases|mutants|perf] [--no-verify] [--lair-copy DIR]`
(`--lair-copy` = a folder with the four `src/` files at 6b68cbdf, for lanes without the Lair repo).

## Shape

- `MdCopy` → per-field params. `mdPage` reads only `area`, `text`, `truncated`, `frames`; `sessionId`, `doc`,
  `whole`, `frameRefs` are not read by it. `mdCopyFits(copy | null, key)` →
  `md_copy_fits(has_copy, copy_session, copy_doc, copy_whole, key_session, key_doc, key_whole) -> bool`.
- `EngineLanguage` → i64 (0 ko, 1 en, 2 ja, 3 zh; ja / zh fall back to ko as `engineText` does). `MdArea` → i64
  (0 main, 1 article, 2 body, 3 whole).
- Text is UTF-8 where TS counts UTF-16 units. Offsets stay in units; a unit → byte prefix walk (`locate`, `fit`,
  `newline_back`) replaces `text.slice` and `Buffer.byteLength`. The binary search becomes one forward walk (the byte
  length only grows with the end), and `lastIndexOf('\n', end - 1)` only searches bytes `[start, end)`: a newline at or
  below `start` never passes the 3/4 test.
- `newline > start + (end - start) * 0.75` → `4 * (newline - start) > 3 * (end - start)`. All values are integers, so
  `x > s + 0.75 d` ⇔ `4x > 4s + 3d` exactly (0.75 = 3/4 is exact in binary, and `(end - start) * 0.75` is exact for
  `end - start < 2^51`).
- `offset` f64: `Math.min(Math.max(0, Math.floor(offset)), n)` → `!(offset > 0.0)` → 0, `offset >= f64(n)` → n,
  else `i64(offset)` (truncation = floor for positive values, LG-20a form). NaN reads 0 (KD-1).
- `pub const` is not exported → `read_output_bytes()` fn. Integer text with `string_push_int` (LG-25).

## Known differences (judged by spec)

| row | kind | TS | port | judge |
|---|---|---|---|---|
| KD-1 | accident | offset NaN: `start` NaN → empty body (`mdEmpty`), tail end / truncated, no frames line | start 0 | spec `Math.floor(Number.isNaN(offset) ? 0 : offset)`. The caller (preview-browser.ts) only calls with offset > 0, so NaN is unreachable there. 29 cases |
| KD-2 | intent (UTF-8 has no lone surrogate) | a page can hold a lone surrogate: start between the halves of a pair, or the `end <= start → start + 1` fallback over a pair when the head is huge | U+FFFD (EF BF BD) | equal after UTF-8: `Buffer.from` writes EF BF BD for a lone surrogate, and `Buffer.byteLength` counts it 3 bytes; `fit` counts it 3 too, so the cut is the same. Flagged by `!isWellFormed()`: 420 P + 6 chain cases |

## Results (2026-12-04, pruvc at 9da9393e)

- Source: 58 lines in 11 pieces match 6b68cbdf once each.
- Cases: 4897 (4258 single pages, 63 chains read from 0 to the end, 576 `mdCopyFits`): boundaries around `room`
  (2/3/4-byte chars across the cut, 4 heads × 2 languages), the 3/4 newline threshold ±2, offsets 0, -0, -1, 0.5,
  n−1, n, n+1, 1e300, ±inf, NaN, 2^53, mid-pair, heads that make room −500..6, frames −1/0/1/5/12, all
  language × area, plus 3000 random pages over 50 random mixed texts.
- **rs/rust: 0 unexplained differences** (hand and Pruv), KD-1 29, KD-2 426. Built with `--no-verify` (below).
- **rs/llvm: wait.** `{'stage': 'codegen', 'line': 328, 'col': 5, 'code': 'unsupported_type', 'message': 'f64 (P18a)
  needs the Rust backend'}` — `md_page(..., offset: f64, ...) -> String` is a host entry with an f64 param and a
  String result; `llvmgen.rs f64_llvm_error` allows f64 params on host entries only with a unit / scalar / flat
  record / `vec<f64>` result (same gate as LG-26). Row LMAPAR-G1.
- Verify: every fn verifies except `start_of`: `verify_unknown: solver gave up proving postcondition (line 204)
  0 <= result && result <= n` at `return i64(offset)` (the branch with `0.0 < offset < f64(n)`). LG-20 / LMAPF-G3.
  So the cell runs `--no-verify`, which also keeps every `requires` as a runtime check.
- Mutants (25 string edits of root.pruv, `--no-verify`, so none can be rejected by the verifier): 16 run.
  Detected 12: bytes_8192, room_160, lang_en, area_body, start_pos, start_clamp, locate_half, fit_le, end_back,
  nl_ratio, nl_units, fallback_lt. **Survived 4**: fit_low3, fit_high3 (`used + 3` → `+ 4` on a lone half: differs
  only when room left is exactly 3), fit_mid (an end inside a pair → plain stop: the next step `end -= 1` gives the
  same end), nl_ge (`>` → `>=`: needs a newline exactly at the 3/4 point with `4 | 3(end-start)`). Not yet shown
  equivalent or killed. Not run (2-hour cap): low_fffd, frames_start, frames_pos, tail_trunc, tail_next, next_int,
  fits_doc, fits_whole, fits_session (`--mutants 16:25`).
- Perf (Mac, load ~20, `--no-verify` so runtime requires checks included; median of 7; ratio Pruv / hand):

| lane | bytes | ratio | allocs Pruv / hand |
|---|---|---|---|
| chain (read 0 → end) | 64 KB | 1.071 | 9 / 9 |
| spread (64 offsets) | 64 KB | 1.120 | 64 / 64 |
| chain | 1 MB | 0.905 | 133 / 133 |
| spread | 1 MB | 1.183 | 64 / 64 |

  Not a verified-build number: the gap is the `requires` checks in the per-byte helpers (`units_of`, `next_char`).

## Gaps met

- LMAPAR-G1 (LG-26 gate): f64 param + String result on a host entry refused on rs/llvm.
- LG-20 / LMAPF-G3: `i64(offset)` range not proved from `0.0 < offset < f64(n)`.
- LMAPAR-G2: two `let mark: str = <static text fn>(..)` with the same name in the two branches of one `if` →
  `static_text` "returns a static text view; bind it with `let x: str = ...`" at the first one (already bound that
  way); renaming them `cut_mark` / `end_mark` passes. Likely `static_str_locals` keyed by name (not checked further).
- Not gaps (rules met): a static text fn result must be bound with `let x: str` before `string_push_str`; a `pub`
  fn returning `str` is a host entry and needs `! alloc`; `string_eq` is not allowed in contracts.
