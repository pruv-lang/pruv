# LMAP-BW: share page markdown (Lair @ e148099a)

The text side of the shared-chat web page `src/web/share.ts`: the block split of `renderMarkdown`, the inline spans of
`appendInline`, and the two base64 decoders. Hand Rust first (`hand/sharemd.rs`), Pruv in the same structure
(`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge.

## Pieces (Lair commit e148099a, `src/web/share.ts`, 234 lines, sha256 ab9c53dd58102c67...)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `renderMarkdown` | 90-151 | `markdown_blocks(source) -> Vec<String>`, helpers `line_end`, `line_next`, `fence_open`, `fence_close`, `table_row`, `heading_marks`, `item_kind`, `item_text`, `dot_all` |
| `appendInline` | 77-88 | `inline_spans(source) -> Vec<String>`, helpers `flatten_links`, `token` |
| `base64urlToBytes` | 30-36 | entries `base64url_ok(value) -> bool` / `base64url_to_bytes(value)` (LG-11 shape: flag + bytes, bytes empty when it throws) |
| `base64ToBytes` | 38-43 | entries `base64_ok(value) -> bool` / `base64_to_bytes(value)` |

Shared helpers: `is_ws` (KD-1), `is_lang` (`[\w+#.-]`), `push_span`, `push_byte`, `skip_ws`, `is_b64_ws`, `b64_value`,
`data_len` (atob's forgiving-base64 check, the count of data chars or -1), `decode` (4 chars to 3 bytes).

Token forms. Blocks: `P<text>` paragraph (lines joined by `\n`), `H<2|3|4><text>` heading, `C<lang>\n<body>` fenced
code, `T<rows>` table run (shown raw in a `pre`), `U` / `O` then `\n<item>` per item for a bullet / ordered list.
Inline: `t<text>` text between, `c<code>` code span, `s<strong>` strong run, over the text after link flattening.

Host side (not ported): the DOM (`el`, `document`, append), `appendInline` being called on each P / H text and list
item (the host runs `inline_spans` on them), download, unlock (crypto, fetch), the `when` formatting and `render`.

Params are `str`, results `Vec<String>` / `bool` / bytes (`Vec<u8>` on rs/rust, `PruvOwned<u8>` on rs/llvm). Every
entry runs on both back ends. No `HashSet` (LMAPBB-G1), literal bytes compared directly,
no text-constant fn call per element (STR-LIT-1), builders are `s = string_push_str(move s, t)` / `vec_push(move w, x)`.
Texts are UTF-8 and scanned by byte: every delimiter is ASCII, so byte cuts land where the TS cuts UTF-16 units.

Contracts: `is_ws` is exact; `line_next` pins the text end (`len + 1` exactly at the end); `heading_marks` is 0..6 and
leaves room for the white space; `fence_close` is false under 3 bytes; `markdown_blocks` gives at least one token for
a text starting with a capital letter and none for an empty text (so neither always-empty nor always-something passes);
`data_len` / `decode` pin the length (`len(out) == p / 4 * 3`) and the url / plain split. They reject 5 of the 19
mutants on their own; behaviour is pinned by the judge cases and the other 14.

## Run

```
python3 bench/l3/sharemd/run.py --only cases              # judge (Node) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/sharemd/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/sharemd/run.py --only perf --rounds 25   # M / L vs hand, both back ends
```

Needs `~/.cargo/bin` on PATH (pruvc-rs), Node and the Lair checkout (`git show e148099a:src/web/share.ts`), or
`--lair-copy DIR` holding `src/web/share.ts` at that commit. The judge copy (`work/lair/`): `blocks.ts` = a fake
`document` + an `appendInline` stand-in that records its text, then lines 17-22 and 90-151 as written; `inline.ts` =
the fake `document`, lines 17-22 and 77-88 as written; `b64.ts` = lines 30-43 as written; each with a small glue
export. The line count and sha256 prefix of the file are asserted. `spec.*` = KD-1 applied (`\s`, `[^)\s]` and
`trim()` as ASCII 9..13 and 32); `spec.b64.ts` is the Lair text unchanged. Every run also checks the structure (fn
names of root.pruv and hand in file order).

## TS behaviour rows

| row | kind | what | port |
|---|---|---|---|
| lines split on `\r\n`, `\r` and `\n` | intent | | `line_end`, `line_next` |
| each line tried in order: fence, blank, table, heading, list item, paragraph | intent | | `markdown_blocks` |
| fence `^\s*```\s*([\w+#.-]*)\s*$` opens a code block; its body is raw lines until a `^\s*```\s*$` line or the end; the closing line is eaten | intent | an open fence runs to the end of the text | `fence_open`, `fence_close` |
| a run of `^\s*\|` lines is one table, shown raw | intent | | `table_row` |
| heading `^(#{1,6})\s+(.*)$`, level `min(4, max(2, n + 1))`: `#` h2, `##` h3, `###`..`######` h4 | intent | the page title owns h1 | `heading_marks` |
| list item `^\s*(?:([-*])\|(\d+\.))\s+(.*)$`; items of the same kind join one list; another kind or any other line closes it; the numbers are dropped | intent | | `item_kind`, `item_text` |
| paragraph: other lines joined by `\n` until a blank or a block line | intent | | `para` |
| `(.*)$` does not match across U+2028 / U+2029 (`.` stops there), so such a line is not a heading or item and falls to paragraph | accident | kept | `dot_all` |
| `[label](url)` flattened to `label (url)` before the inline pass; a url with white space or `)` is left as is | intent | | `flatten_links` |
| inline `` `([^`]+)` `` code and `\*\*([^*]+)\*\*` strong, left to right; empty or `*`-holding runs stay text | intent | | `inline_spans` |
| base64url: `-` to `+`, `_` to `/`, then `=` padding by `value.length % 4`, which counts white space too, so a url value with white space can pad wrong and throw | accident | kept (the host never sends white space) | `data_len` |
| atob: forgiving base64 (ASCII white space 9, 10, 12, 13, 32 skipped; `=` only at the end; a non-ASCII char throws) | intent | | `is_b64_ws`, `b64_value`, `decode` |
| KD-1: `\s` / `trim()` are the JS white space set (U+00A0, U+FEFF, U+2028, U+3000, ...) | accident | the port uses ASCII 9..13 and 32 (`is_ws`); judged by `spec.*` (1520 KD1 rows: B 1135, I 385) | ASCII |
| a text over 1 GiB (`MAX_TEXT`) | out of scope | builders stop growing | guard |

## Results (seed 1, 4000 random + boundary cases, Mac)

- Judge: 13083 cases (B 5878, I 2450, U 2385, S 2370); kd column 11563 `-`, 1520 KD1.
- rs/rust: 13083 cases, 0 unexplained differences. rs/llvm: 13083 cases, 0 unexplained differences.
- Mutants (rs/rust): 19 of 19 killed. Rejected by verify (5): CR not white space, `#` not a language char, `#######`
  as a heading, VT as base64 white space, a 4n+1 data length accepted. Detected by cases (14): CR CR read as CR LF,
  U+2029 allowed by `.`, the h3 / h4 cut, a digit-less `.` item, the list kind check, the closing fence not eaten, a
  one-line table run, white space in a link url, empty code, empty strong, the url `-` / `_` map, the two-`=` strip,
  padding by the data count, the 3-char tail byte. Two first drafts were equivalent mutants (`marks >= 4`, `next < n`) and were replaced.
- Structure: 26 fns in root.pruv and hand, same names in the same order.

## Perf (Mac only, PC remeasure owed; hand and Pruv alternate per round, median ns, ratio = Pruv / hand)

M: `markdown_blocks` on a 40-line reply (x1000), `inline_spans` on 1 line (x10,000). L: 10,000 lines each (x1).
The Mac load average was 60 to 68 during every run (other sessions), so single 9-round runs swing.

| backend | cell | run 1 (9) | run 2 (9) | run 3 (9) | run 4 (25) | allocs pruv / hand | gate |
|---|---|---|---|---|---|---|---|
| rs/rust | blocks M | 0.961 | 0.976 | 0.988 | 0.980 | 39000 / 39000 | on |
| rs/rust | inline M | 1.629 | 0.963 | 0.999 | 0.909 | 50000 / 50000 | on |
| rs/rust | blocks L | 0.966 | 0.961 | 0.946 | 0.969 | 8383 / 8383 | on |
| rs/rust | inline L | 0.973 | 0.971 | 1.146 | 0.955 | 50355 / 50355 | on |
| rs/llvm | blocks M | 0.998 | 0.868 | 1.023 | 1.095 | 39000 / 39000 | off (run 4 over 1.05: LG-LLVM-8) |
| rs/llvm | inline M | 1.183 | 0.995 | 1.168 | 1.173 | 50000 / 50000 | off (3 of 4 runs over 1.05: LG-LLVM-8) |
| rs/llvm | blocks L | 1.008 | 1.020 | 0.971 | 0.987 | 8383 / 8383 | on |
| rs/llvm | inline L | 1.053 | 0.760 | 1.059 | 0.846 | 50355 / 50355 | off (runs 1 and 3 over 1.05: LG-LLVM-8) |

The rs/rust cells are at or under hand in the 25-round run; the over-1.0 single runs (inline M run 1, inline L run 3)
are under the Mac load and the PC lane owes a quiet remeasure. The rs/llvm inline M cell is over 1.05 in three of four
runs: it is recorded here, cites LG-LLVM-8 and stays off the gate.

## Rules cited

- KD-1: ASCII white space is a KD row (`is_ws`, judged by `spec.*`).
- STR-LIT-1: no text-constant fn call per element (literal bytes compared directly).
- LMAPAL-G2: not hit (the ported lines hold no Lair constant; `MAX_TEXT` is the port's own size guard).
- LMAPBB-G1: no `HashSet`.
- LG-11: the throwing decoders cross as flag + bytes entries.
- LG-LLVM-8: rs/llvm blocks M, inline M and inline L over 1.05 are recorded and off the gate; the rs/rust cells stay on.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | blocks M | 0.954 (0.922-0.988) | at or under hand |
| rs/rust | inline M | 0.856 (0.839-0.867) | at or under hand |
| rs/rust | blocks L | 0.968 (0.955-0.983) | at or under hand |
| rs/rust | inline L | 0.926 (0.913-0.937) | at or under hand |
| rs/llvm | blocks M | 0.958 (0.956-0.973) | at or under hand |
| rs/llvm | inline M | 1.076 (1.074-1.090) | over hand in every run |
| rs/llvm | blocks L | 1.003 (0.992-1.006) | noise band (over median) |
| rs/llvm | inline L | 0.996 (0.956-1.005) | noise band (under median) |
