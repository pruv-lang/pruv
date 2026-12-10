# mdpage (LMAP-AR, re-pinned and re-shaped by LMAP-XZ): markdown read paging

Lair commit **dc75b4738**. Ported: `src/desktop/browser/read-markdown.ts` `mdCopyFits` (l377) and `mdPage` (l381), with
`READ_OUTPUT_BYTES` (`read-limits.ts` l9) and the ko / en texts of `src/shared/engine-text-browser-results.ts`
(truncated l36, mdNotInstruction l374, mdArea l375, mdNext l384, mdEnd l386, mdEmpty l387, mdFrames l389) as fixed
tables. Not ported: the page script (`markdownScript`, its `plain()` and URL marks), `parseMarkdownRead`,
`settleMarkdownUrls`, `protectedRevision` (host / page side).

Change since 6b68cbdf: the copy key has a secret revision (`MdCopy.secretRevision?`), and `mdCopyFits` also requires
`(copy.secretRevision ?? 0) === (key.secretRevision ?? 0)`. `mdPage` is the same text.

| file | what |
|---|---|
| `hand/mdpage.rs` | hand Rust, written first |
| `root.pruv` | the port, same fns in the same order (`run.py` checks the names) |
| `judge.mjs` | Node runs the pinned Lair lines (`lair.ts`, assembled by run.py) |
| `harness.rs` | runs hand and Pruv per case line; `perf` lanes |
| `run.py` | source ranges asserted by line number and sha256, case generation, compare, mutants, perf |

Run: `python3 bench/l3/mdpage/run.py [--only cases|mutants|perf] [--lair-copy DIR]`
(`--lair-copy` = a folder with the four `src/` files at dc75b4738, for lanes without the Lair repo).

## Shape

| TS | hand Rust | Pruv | difference |
|---|---|---|---|
| `EngineLanguage` strings | `enum Lang { Ko, En, Ja, Zh }` | same | none |
| `MdArea` strings | `enum MdArea { Main, Article, Body, Whole }` | same | none |
| `MdCopy \| null` + key | per-field params, `has_copy: bool`, `doc: u64`, `secretRevision?` → `Option<u64>` | same | none |
| `RT.*` entries | one fn per entry, `match language` | same | none |
| offsets, counts, `frames`, `room` | `usize`; bytes `u8` | same | none |
| `lastIndexOf` → -1 | `newline_back -> Option<Cut>` | same | none |
| byte walk | `&[u8]` | `str` param, `str_bytes` view inside (the cut needs `str` for the boundary facts) | none in structure |
| `Math.min` | `min_units` | same (LMAPF-G2) | none |

`has_copy: bool` stays because a top-level `Option<record>` entry param is refused (LMAPPLAN119-G1).

- Text is UTF-8 where TS counts UTF-16 units. Offsets stay in units; a unit → byte prefix walk (`locate`, `fit`,
  `newline_back`) replaces `text.slice` and `Buffer.byteLength`. The binary search and the "step back off a high
  surrogate" line are one forward walk that never ends inside a pair, and `lastIndexOf('\n', end - 1)` only searches
  bytes `[start, end)`: a newline at or below `start` never passes the 3/4 test.
- `newline > start + (end - start) * 0.75` → `4 * (newline - start) > 3 * (end - start)` (exact: all integers, 0.75 is
  exact in binary).
- `room` is negative in TS when the head is huge; here it is 0 (`if used <= READ_OUTPUT_BYTES - 160 { .. }`). Both give
  an empty fit, because every character is at least one byte.
- The offset is the host's conversion of the JS number: NaN, negative and fractional offsets are `Math.floor`, then
  negative / NaN → 0, too large → `usize::MAX`; the port takes `min(offset, n)`. run.py converts the boundary offsets
  (0, -0, -1, 0.5, n−1, n, n+1, 1e300, ±inf, NaN, 2^53, mid-pair) and feeds the same number to TS and the port. The
  caller (preview-browser.ts) only passes offsets > 0 or the literal 0.

## Known differences

| row | kind | TS | port | judge |
|---|---|---|---|---|
| KD-2 | intent (UTF-8 has no lone surrogate) | a page can hold a lone surrogate: start between the halves of a pair, or the `end <= start → start + 1` fallback over a pair when the head is huge | U+FFFD (EF BF BD) | equal after UTF-8: `Buffer.from` writes EF BF BD, and `Buffer.byteLength` counts it 3 bytes, as `fit` does. Flagged by `!isWellFormed()` |

A lone surrogate in an input text, head or session id cannot be written in a `str`; that is the host's side.

## Checks (LMAP-XZ, pruvc of main ea8f3c2b)

- Source: 58 lines in 11 ranges match dc75b4738.
- Cases: 8879 (4636 single pages, 63 chains, 4180 `mdCopyFits`, of which 526 are fixed cases: U+0000–U+001F, `"`,
  `\`, U+2028, U+2029, U+FEFF alone / at the start / at the cut / in the head / on one side of a session id; a newline
  exactly at the 3/4 point; a mid-pair start that fills the room; very large frame counts). Every `mdCopyFits` row runs
  with 7 pairs of secret revisions. **rs/rust and rs/llvm: 0 unexplained differences**, KD-2 430.
- Verified build on both back ends (no `--no-verify`).
- Mutants (28 string edits of root.pruv, verified build): 28/28 killed (Mac). 7 rejected by the contracts (bytes_8192,
  fits_doc, fits_whole, fits_session, secret_drop, secret_none_1, secret_for_doc), 21 detected by the cases (5 of them
  as a crashed or timed-out runner: start_plus, start_clamp, fallback_lt, tail_next, next_int).
- Perf smoke (PC Linux, compiler main ea8f3c2b, verified, 11 rounds; Pruv / hand). Allocations (9, 64, 133, 64 per
  round) and peak heap (8474 B) are equal in every cell.

| lane | bytes | rs/rust | rs/llvm |
|---|---|---|---|
| chain (read 0 → end) | 64 KB | 1.155 | 1.042 |
| spread (64 offsets) | 64 KB | 1.155 | 1.169 |
| chain | 1 MB | 1.073 | 1.109 |
| spread | 1 MB | 0.948 | 1.169 |

## Gaps met

- LMAPXZ-P1..P7: the seven cells over 1.0x (GAPS.md).
- LMAPPLAN119-G1: no top-level `Option<record>` entry param (`has_copy: bool`).
- K14G2-S1: the `String` result is `PruvText` on rs/llvm; the harness reads both through `as_str()`.
- LMAPAR-G1 and LG-20 / LMAPF-G3 no longer apply: the f64 offset is gone.
