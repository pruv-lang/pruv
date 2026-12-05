# LMAP-BC: async question reply build (Lair @ 5a1b2e62)

The reply text Lair sends back to an engine for `request_user_input_async` questions: each non-blank answer becomes a
`{"answer","question","questionItemId"}` row, the question CR/LF-flattened and cut to 512 UTF-8 bytes on a char
boundary, the rows a JSON array between the OPEN and CLOSE tags (`buildAsyncReply`, `clipQuestion`). Hand Rust first
(`hand/asyncreply.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair
lines as the judge.

## Pieces (Lair commit 5a1b2e62)

| Lair source `src/shared/async-reply.ts` | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `OPEN` / `CLOSE` / `ITEM_KIND` / `QUESTION_BYTES` | 6 / 7 / 8 / 10 | four const fns (LMAPAL-G2): `open`, `close`, `item_kind` (`-> str`), `question_bytes` |
| `AsyncReplyEntry` | 12 | per-field columns (LMAPAM-P1): `item_ids: Vec<String>`, `indexes: Vec<i64>`, `questions: Vec<String>`, `answers: Vec<String>` |
| `clipQuestion` (private, exported for the judge) | 15-29 | `utf16_len` (JS `.length` by hand), `flatten` (`replace(/[\r\n]/g, ' ')`), `utf8_size`, `cut_bytes` (the code point walk), `clip_question` |
| `buildAsyncReply` | 31-39 | `is_space`, `trim_lo`, `trim_hi` (ASCII `trim()`, KD-1), `hex_digit`, `push_unit`, `push_json_text` (JSON.stringify string body by hand), `item_id_json` (`JSON.stringify([ITEM_KIND, itemId, index])`), `push_answer`, `build_async_reply` |

Not ported: `parseAsyncReply`, `answerLines`, `asyncReplyDisplay` (and the i18n imports, lines 3-4, which only they
use). The judge runs 32 lines in 2 pieces, each asserted once against the file at 5a1b2e62, plus one appended line
exporting the constants and `clipQuestion`.

Port notes:
- JSON text by hand (LG-25 runs on rs/llvm): `"` `\` and the controls below 0x20 escaped, `\b \t \n \f \r` short,
  the rest `\u00XX` lowercase; DEL, U+2028/2029 and non-ASCII as is (what `JSON.stringify` writes). The item id is
  stringified, then escaped again as the `questionItemId` string. The index is written with `string_push_int`.
- `flat.length * 3 <= 512`: `utf16_len` counts UTF-16 units from UTF-8 lead bytes (two for a lead >= 0xF0).
- The code point walk in UTF-8: `bytes` sums the TS size rule per char (4 for a pair, 1/2/3 by code point); the TS
  `end` in UTF-16 units is the byte offset of the first char that does not fit, so `truncate(end)` is the same cut.
- `push_answer` takes the whole answer and the trimmed range: a `Vec<String>` element can only be passed whole as a
  borrowed text argument (`subview` of an element is `foreign_owned_type`).
- Length guard: the elements of a `Vec<String>` are not readable in a contract, so per-element length requires on the
  entry cannot be written. `build_async_reply` checks the room of each row against the 2^40 String bound at run time
  (`6*answer + 6*question + 36*item id + 4096`) and returns `''` if a row would not fit (never taken: that is a
  terabyte reply). The hand has no such check. The entry keeps one O(1) requires (equal column lengths).

## Run

```
python3 bench/l3/asyncreply/run.py --only cases             # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/asyncreply/run.py --only mutants           # root.pruv mutants on rs/rust
python3 bench/l3/asyncreply/run.py --only perf --rounds 9   # build M (16 entries) / L (10,000) with 2 KB questions,
                                                            # clip M (2 KB) / L (1 MB) vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show 5a1b2e62:...`), or `--lair-copy DIR` holding
`src/shared/async-reply.ts` at that commit. Outputs go to `work/` (ignored). Every run also checks the structure (fn
names of root.pruv and hand in file order). The `C` case compares the four constants with the TS literals. The
compiler is `PRUVC_RS` or `pruvc-rs/target/release/pruvc`.

Cases: the `Q` pins hit the fast path bound (170/171 units, 85/86 pairs), the 512-byte cut in ASCII and with a 2/3/4
byte char across it, CR / LF / CRLF anywhere, U+07FF/U+0800/U+FFFF/U+10000 borders; the `B` pins hit blank answers in
each ASCII space and in Unicode spaces (KD-1), JSON escapes in answers and item ids, negative / zero / 2^53-1 indexes,
the empty list, rows dropped at the start / middle / end, and every `Q` pin as a question. 3000 random cases on top
(seed 1).

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | intent | `answer.trim()` also strips Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port trims ASCII white space only. An answer of only NBSP is dropped in Lair and kept as a row in the port; `' a '` keeps its NBSP. | spec.ts (ASCII trim) |
| KD-2 | unreachable | A lone surrogate in a question counts 3 bytes in the TS walk (`charCodeAt` of the half) and is written as `\udXXX` by `JSON.stringify` in an answer or item id. A Rust / Pruv `str` holds no lone surrogate (the host decodes it to U+FFFD before the call), so these inputs do not exist on the port side. | not generated (0 cases) |
| KD-3 | intent | `index: number`: the TS writes any number (`1.5`, `1e21`, `NaN` as `null`); the port takes an integer `i64` and writes its decimal text. Item indexes are small integers in Lair. | integer indexes only |

No bug or accident rows.

## Results (2026-12-04)

- cases: 3149 (C 1, Q 1247, B 1901), 0 unexplained differences on rs/rust and rs/llvm; KD-1 judged by spec in 831.
- mutants (rs/rust): 20/20 killed (12 detected by cases, 8 rejected by the verifier: ensures 5, call_requires 2,
  overflow 1).
- structure: 18 fns in root.pruv and hand, same names in the same order.
- perf (Mac, load ~13, not a quiet lane: ratios carried, rerun on a quiet lane), median ns per call, Pruv / hand:

| backend | cell | Pruv | hand | ratio | allocs Pruv/hand per round | gate |
|---|---|---|---|---|---|---|
| rs/rust | build M 16 e / 2 KB | 37,688 | 38,769 | 0.97 | 23750/21875 | on (entry requires O(1); +3 allocs per call, below) |
| rs/rust | build L 10,000 e / 2 KB | 18,603,416 | 21,286,084 | 0.87 | 16022/16019 | on |
| rs/rust | clip M 2 KB | 1,782 | 3,600 | 0.50 | 512/512 | on |
| rs/rust | clip L 1 MB | 646,917 | 733,667 | 0.88 | 1/1 | on |
| rs/llvm | build M | 28,309 | 29,509 | 0.96 | 21875/21875 | off: three `Vec<String>` params next to `str` (LMAPAU-P1 rewrap) |
| rs/llvm | build L | 19,938,916 | 18,017,208 | 1.11 | 16022/16019 | off (LMAPAU-P1) |
| rs/llvm | clip M 2 KB | 1,619 | 1,699 | 0.95 | 512/512 | on |
| rs/llvm | clip L 1 MB | 670,250 | 644,042 | 1.04 | 1/1 | on (noisy Mac; carried) |

## Gaps

- rs/rust: a `pub fn ... -> str ! alloc` const fn is emitted as a `String` entry, and calls inside the module go
  through it, so `build_async_reply` allocates for `item_kind()`, `open()` and `close()` (+3 allocs per call; rs/llvm
  does not). A borrowed static result for in-module calls would remove it.
- Contracts pin lengths, char boundaries, the ASCII cut (`cut_bytes`: an ASCII text cuts at `min(len, 512)`), trim
  ranges, the escape length bounds and the reply's last byte (`>`). The byte mapping of `flatten` (CR/LF to space,
  the rest kept) was written as two quantified invariants and the solver timed out (canceled) on them, so it is
  judged by the cases, not pinned.
- The rs/rust entry has no element-level requires (they cannot be written, see the length guard), so there is no
  LMAPI-N2 forall re-check on the perf gate; the guard costs a few adds per row.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | build 16e/2048b | 0.925 (0.878-0.992) | at or under hand |
| rs/rust | clip 2048b | 0.973 (0.896-1.089) | noise band (under median) |
| rs/rust | build 10000e/2048b | 0.935 (0.896-1.193) | noise band (under median) |
| rs/rust | clip 1048576b | 0.948 (0.926-1.065) | noise band (under median) |
| rs/llvm | build 16e/2048b | 0.955 (0.904-1.002) | noise band (under median) |
| rs/llvm | clip 2048b | 0.960 (0.807-1.000) | at or under hand |
| rs/llvm | build 10000e/2048b | 0.962 (0.843-1.038) | noise band (under median) |
| rs/llvm | clip 1048576b | 1.003 (0.849-1.072) | noise band (over median) |
