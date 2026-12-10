# LMAP-DB / LMAP-YO: app log text (Lair @ dc75b4738)

The text part of Lair's app log: the log folder name, the body `writeLog` appends (split, trimEnd, drop empty, cut at
`MAX_LINE` UTF-16 units, one `${at} [${source}] ` line each), the echo text, the dropped notice, the `logStream` line
splitter, the text lines of `readEnd` and the newest-first merge of `readLogTail`. Hand Rust first
(`hand/applogtext.rs`), Pruv in the same structure (`root.pruv`), contracts pin the boundaries. Node runs the whole Lair
file as the judge. LMAP-YO re-pinned it from 0db0d8f2 to dc75b4738 and re-ported it in Rust shape.

## Pieces (Lair commit dc75b4738, `src/backend/app-log.ts`)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `LOG_FILES` | 12 | `log_file_count() -> usize`, `log_file(i: usize) -> str` |
| `MAX_LINE` | 14 | `max_line() -> usize` (2000; hot loops call it directly) |
| `LogSource` | 9 | `enum LogSource { Main, Backend, Speech, Screen, Terminal }`; `source_name(source)`, `push_source` |
| `logDirectory` | 27-29 | `log_directory(data_dir) -> String` (posix join with `logs`) |
| `writeLog` body and echo | 87-112 | `ws_len_before`, `trim_end_at` (the exact JS trimEnd set), `units`, `push_cut`, `log_body(source, at, text)` (one scan, one String, no line array), `echo_text(text) -> Option<String>` (`None` = no line left) |
| `writeLog` dropped notice | 87-112 | `dropped_notice(at, dropped: u64)` |
| `logStream` `consume` | 114-145 | `struct Step { lines: Vec<String>, rest: String, oversized: bool }`, `fits`, `line_end`, `push_trimmed`, `first_part`, `consume`; entries `stream_write(source, rest, oversized, chunk) -> Step`, `stream_end(source, rest, oversized) -> Step` |
| `readEnd` text part | 155-173 | `tail_lines(text, cut)` (`cut` = the read started inside the file: drop the first piece) |
| `readLogTail` merge | 176-195 | `copy_line`, `tail_merge(newer, file_lines, count)` (built once in order, `vec_reserve`; `count` stays signed) |

The hand's `find_nl` is the Pruv builtin `find_byte(t, 10, lo, len(t))`; the structure check maps it.

Not ported (the host keeps them): `stamp` / `utcOffset` (the host passes `at`, LMAPBB-G2), file I/O, `openAppLog`,
rotation, `append`, `redact` / `redactProviderKeys`, `forward`, the `StringDecoder` (the port takes `str` pieces;
LMAPAT-G1 for the Buffer decode), the `dropped` counter (harness.rs keeps it as a host would; `D` cases replay failed
writes), the `keep` filter and every try/catch.

The judge's `lair.ts` is the whole file at dc75b4738 (sha256 asserted) with edits by line number, each line checked by a
sha256 prefix (run.py `LINE_EDITS`, no Lair line is kept in this folder): the two redaction imports become identity fns,
`append` records its text and throws while `probe.fail` (so the real dropped path runs), the stamp is `probe.at`, the
stream object shows `rest` and `oversized`, and one export line is added. `readEnd` and `readLogTail` run for real on
files the judge writes in a temp folder (removed at the end).

## Run

```
python3 bench/l3/applogtext/run.py --only cases --random 3000   # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/applogtext/run.py --only mutants               # root.pruv and harness mutants on rs/rust
python3 bench/l3/applogtext/run.py --only perf [--backend B] [--cells 10000:9,1000000:3]
```

`cases` needs Node 26 and the Lair checkout (`git show dc75b4738:...`), or `--lair-copy DIR` holding
`src/backend/app-log.ts` at that commit. Outputs go to `work/` (ignored). Every run also checks the structure.

Case forms (harness.rs `case!`, judge.mjs `one`): `C` tables; `P` logDirectory; `B` one logLine body; `D` a sequence of
writes that fail or succeed (the text of each append: notice, then body); `S <source>` a chunk sequence (per write:
lines handed on, rest left, `oversized`, echo text; then the same for `end()`); `T` readEnd's lines on a file (cut or
whole); `R` readLogTail over the three files (`!` = missing). Texts over 64 bytes compare as `#<bytes>:<FNV-1a 32>`.

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| `split(/\r?\n/).map(trimEnd).filter(Boolean)` | intent | split on `\n` only; trimEnd drops the `\r` before it, so the lines are the same |
| `trimEnd` is the Unicode white space set (NBSP, U+1680, U+2000..200A, U+2028/9, U+202F, U+205F, U+3000, BOM) | intent | the exact set on UTF-8 bytes; U+0085, U+200B, U+180E, U+2060 stay (pinned), 0 differ |
| `line.slice(0, MAX_LINE)` counts UTF-16 units | intent | units counted from UTF-8 lead bytes (lines of at most 2000 bytes skip the count) |
| the cut can keep a lone high surrogate (written as U+FFFD) | bug (Lair) | KD-1: the whole astral char is dropped (1999 units) |
| backend: a rest over `MAX_LINE` units is dropped up to the next line end | intent | same (`Step.oversized`; the rest is empty while it is set) |
| backend: a whole line over `MAX_LINE` units inside one chunk is dropped | intent | same |
| backend lines keep their `\r` (it counts toward the 2000 units) | intent kept | same; `log_body` trims it later |
| other sources: a rest over `MAX_LINE` units goes on as a line, uncut | intent | same; rest becomes empty |
| other sources: one final `\r` is removed from each line handed on | intent | same (`line_end`) |
| `end()` with nothing left still hands one empty line to `keep` | accident kept | same (`stream_end` gives `[""]`; the log body drops it) |
| `echo` runs only when a line is left, also after a failed write | intent | `echo_text` is `Option`; the host calls it whatever the write did |
| `readEnd` splits on `\n` only; a cut read drops the first piece | intent | same |
| `count <= 0` or a need over the file's lines (`slice(-need)`) | intent | same three cases; `count <= newer` takes nothing |
| `path.join` normalizes `.`, `..`, `//` | out of range | the host passes a normalized folder; those inputs are not cases |

## Structure (hand vs root.pruv)

| point | difference |
|---|---|
| fns (23) and their order | none (checked by every run) |
| types (`LogSource`, `Step`), parameter and result types | none |
| `find_nl` | the hand's stand-in for the builtin `find_byte` |

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | bug (Lair) | `line.slice(0, MAX_LINE)` can end on a high surrogate; the file write turns the lone half into U+FFFD. The port cuts at the code point boundary before it. | spec.ts (cut one unit earlier when unit 1999 is a high surrogate) |

## Results (2026-12-10, Mac)

- Source: app-log.ts at dc75b4738, 195 lines, sha256 match; every edited line asserted.
- Cases: 4601 = 3461 generated (pins, MAX_LINE-sized lines with emoji / Hangul at the cut, long and CRLF-split chunk
  runs for all five sources, 3000 random, seed 1) + 1140 fixed (each of U+0000..U+001F, `"`, `\`, U+2028, U+2029,
  U+FEFF and the empty text as a whole chunk, inside a line and at chunk ends). By form: C 1, P 13, B 1341, D 110,
  S 2279, T 495, R 362. rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**. KD judged by
  spec: 78 (KD-1: B 41, S 37). A lone surrogate cannot enter a `str`, so it stays on the host side.
- Mutants (rs/rust): 29 of 29 killed: 28 of root.pruv (9 rejected by the verifier, 19 by cases) and 1 of the harness's
  dropped counter (by `D` cases).

### Perf (smoke, PC Linux, tree c436bf5a + LMAP-YO, 2026-12-10)

Smoke only, counted in REMEAS-n. M = 10,000 calls (9 rounds), L = 1,000,000 calls (3 rounds); ratio = Pruv / hand
(median ns). The lines lane times `stream_write` returning a `Step` (every fifth stream is backend).

| lane | cell | rs/rust time | rs/llvm time | max RSS rust / llvm | allocs and peak heap |
|---|---|---|---|---|---|
| body (`log_body`) | M | 0.792 | 0.777 | 1.000 / 1.000 | equal |
| body | L | 0.789 | 0.831 (rerun 0.780) | 1.000 / 0.998 | equal |
| lines (`stream_write`) | M | 0.964 | 0.982 | 1.000 / 1.000 | equal |
| lines | L | 0.966 | 1.217 (rerun 0.976) | 1.000 / 0.998 | equal |

One cell was over 1.0x once (rs/llvm lines L, GAPS LMAPYO-P1); a second run of the same build gave 0.976.

## Contracts

- `max_line` `== 2000`, `log_file_count` `== 3`; `log_file(i < 3)` and `source_name` lengths per index / variant.
- `log_directory`: exactly `4` for empty, `len + 4` after a `/`, else `len + 5`.
- `ws_len_before`: 0..3, within `end - lo`, exact on ASCII. `push_cut`: at most `out + (hi - lo) + 3` bytes, exact when
  the line is at most 2000 bytes.
- `log_body`: `len(at) <= 256`; empty text gives empty; at most `300 * (len + 1)` bytes. `echo_text`: empty text gives
  `None`; a `Some` is not empty.
- `dropped_notice`: `dropped < 1e12`; at least `len(at) + 41` bytes.
- `fits`: a text of at most 2000 bytes fits. `line_end`: drops at most one byte, none on backend.
- `consume` / `stream_write` / `stream_end`: at most `len + 1` lines; the rest never grows past `rest + chunk`; an
  `oversized` backend step has an empty rest; other sources never change `oversized` in a write; `end` leaves an empty
  rest, `oversized` false and at most one line.
- `tail_lines`: no longer than the text. `tail_merge`: exact length in the three cases.

## Gaps and notes

- LMAPBB-G2: no clock / time zone in Pruv; the host passes `at`.
- LMAPAT-G1: Buffer decoding stays in the host; the port takes the decoded text.
- SPEC R-6e-31f-1 (as LMAP-AV): a `vec_get::<String>` slot view may only be a direct `str` argument of a user fn
  (`foreign_owned_type` for `string_from(vec_get(..))`), so `tail_merge` copies through `copy_line`.

## Perf (PC Linux, REMEAS-5, K=5, old port at 0db0d8f2) — history

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, M cell only (`--cells 10000:9`, 9 rounds); the default cells, including L, hit the 600 s per-run timeout and are not measured; WSL 1-min load 0.8-1.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | body 10000 | 0.785 (0.782-0.788) | at or under hand |
| rs/rust | lines 10000 | 0.975 (0.969-0.977) | at or under hand |
| rs/llvm | body 10000 | 0.817 (0.813-0.823) | at or under hand |
| rs/llvm | lines 10000 | 0.979 (0.977-0.982) | at or under hand |

## Perf (PC Linux, REMEAS-10, K=3, old port at 0db0d8f2) — history

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with the harness's default round count; WSL 1-min load 2.3-10.8 at run start (loaded: 1 of 3 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | body 1000000 | 0.786 (0.757-0.825) | at or under hand |
| rs/rust | lines 1000000 | 0.973 (0.959-0.976) | at or under hand |
| rs/llvm | body 1000000 | 0.816 (0.789-0.859) | at or under hand |
| rs/llvm | lines 1000000 | 0.978 (0.956-1.019) | noise band (under median) |
