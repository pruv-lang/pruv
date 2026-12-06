# LMAP-DB: app log text (Lair @ 0db0d8f2)

The text part of Lair's app log: the log folder name, the body `logLine` appends (split, trimEnd, drop empty, cut at
`MAX_LINE` UTF-16 units, one `${at} [${source}] ` line each), the dropped notice, the `logStream` line splitter, the text
lines of `readEnd` and the newest-first merge of `readLogTail`. Hand Rust first (`hand/applogtext.rs`), Pruv in the same
structure (`root.pruv`), contracts pin the boundaries. Node runs the whole Lair file as the judge.

## Pieces (Lair commit 0db0d8f2, `src/backend/app-log.ts`)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `LOG_FILES` | 12 | `log_file_count`, `log_file(i)` (table fns) |
| `MAX_LINE` | 14 | `max_line()` (2000; hot loops call it directly) |
| `LogSource` | 9 | a code: main 0, backend 1, speech 2, screen 3, terminal 4; `source_name(code)`, `push_source` (pushes the literal) |
| `logDirectory` | 26 | `log_directory` (posix join with `logs`) |
| `logLine` body | 75-98 | `ws_len_before`, `trim_end_at` (the exact JS trimEnd set), `units`, `push_cut`, `log_body` (one scan, one String, no line array) |
| `logLine` dropped notice | 75-98 | `dropped_notice(at, dropped)` |
| `logStream` `write` / `end` | 100-128 | `stream` (internal; two-piece scan, no concat of the whole text) + entries `stream_lines` / `stream_rest` (one per field, LMAPAH-G1), `stream_end` (`Option<String>`) |
| `readEnd` text part | 130-149 | `tail_lines(text, cut)` (`cut` = the read started inside the file: drop the first piece) |
| `readLogTail` merge | 151-170 | `copy_line`, `tail_merge(newer, file_lines, count)` (built once in order, `vec_reserve`) |

The hand's `find_nl` is the Pruv builtin `find_byte(t, 10, lo, len(t))`; the structure check maps it.

Not ported (the host keeps them): `stamp` / `utcOffset` (the host passes `at`, LMAPBB-G2), file I/O, `openAppLog`,
rotation, `append`, `redact` / `redactProviderKeys`, `forward`, the `StringDecoder` (the port takes `str` pieces;
LMAPAT-G1 for the Buffer decode), the `dropped` counter, the `keep` filter and every try/catch.

The judge's `lair.ts` is the whole file at 0db0d8f2 (sha256 asserted) with the two redaction imports as identity stubs,
three probe edits (the stamp is `probe.at`; `append` records its text and throws while `probe.fail`, so the real dropped
path runs; the stream object gets `get rest()`) and one export line. `readEnd` and `readLogTail` run for real on files
the judge writes in a temp folder (removed at the end).

## Run

```
python3 bench/l3/applogtext/run.py --only cases --random 3000   # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/applogtext/run.py --only mutants               # root.pruv mutants on rs/rust
python3 bench/l3/applogtext/run.py --only perf [--backend B] [--cells 10000:9,1000000:3]
```

`cases` needs Node 26 and the Lair checkout (`git show 0db0d8f2:...`), or `--lair-copy DIR` holding
`src/backend/app-log.ts` at that commit. Outputs go to `work/` (ignored). Every run also checks the structure.

Case forms (harness.rs `case!`, judge.mjs `one`): `C` tables; `P` logDirectory; `B` one logLine body; `D` the dropped
notice after failed writes; `S` a write sequence (per write: lines handed on, rest left; then the `end()` line); `T`
readEnd's lines on a file (cut or whole); `R` readLogTail over the three files (`!` = missing). Texts over 64 bytes
compare as `#<bytes>:<FNV-1a 32>`.

## Intent / bug / accident

| TS behaviour | kind | port |
|---|---|---|
| `split(/\r?\n/).map(trimEnd).filter(Boolean)` | intent | split on `\n` only; trimEnd drops the `\r` before it, so the lines are the same |
| `trimEnd` is the Unicode white space set (NBSP, U+1680, U+2000..200A, U+2028/9, U+202F, U+205F, U+3000, BOM) | intent | the exact set on UTF-8 bytes; U+0085, U+200B, U+180E, U+2060 stay (pinned), 0 differ |
| `line.slice(0, MAX_LINE)` counts UTF-16 units | intent | units counted from UTF-8 lead bytes (lines of at most 2000 bytes skip the count) |
| the cut can keep a lone high surrogate (written as U+FFFD) | bug (Lair) | KD-1: the whole astral char is dropped (1999 units) |
| a stream rest over `MAX_LINE` units goes on as a line, uncut (logLine cuts it later) | intent | same; rest becomes empty |
| a `\r` at a chunk end and `\n` at the next chunk head form one CRLF | accident kept | same (the head strips the rest's last `\r`) |
| stream lines are not trimmed or filtered (logLine does it) | intent | same |
| `readEnd` splits on `\n` only; a cut read drops the first piece | intent | same |
| `count <= 0` or a need over the file's lines (`slice(-need)`) | intent | same three cases; `count <= newer` takes nothing |
| `path.join` normalizes `.`, `..`, `//` | out of range | the host passes a normalized folder; those inputs are not cases |

## Known differences (KD)

| row | kind | what | judged by |
|---|---|---|---|
| KD-1 | bug (Lair) | `line.slice(0, MAX_LINE)` can end on a high surrogate; the file write turns the lone half into U+FFFD. The port cuts at the code point boundary before it. | spec.ts (cut one unit earlier when unit 1999 is a high surrogate) |

## Results (2026-12-05, Mac)

- Source: app-log.ts at 0db0d8f2, 170 lines, sha256 match; stubs and probes asserted once each.
- Cases: 3211 (C 1, P 13, B 1142, D 100, S 1079, T 499, R 377; pins, MAX_LINE-sized lines with emoji / Hangul at the cut,
  CRLF across chunks, rests over 2000 bytes vs 2000 units, 3000 random, seed 1).
  rs/rust: **0 unexplained differences**; rs/llvm: **0 unexplained differences**. KD judged by spec: 30 (KD-1, B).
- PC Linux lane: `linuxrun.sh` exit 91 (PC memory under 40% free), so the Mac run is the record.
- Mutants (rs/rust): 23 of 23 killed: 16 detected by cases, 6 rejected by `ensures`, 1 by `invariant_preserved`.
- Structure: 19 fns in root.pruv, 19 in hand (the hand's `find_nl` = builtin `find_byte`), same names in the same order.

### Perf (smoke, loaded; Mac load average 10-26; median ns; ratio = Pruv / hand)

Smoke only, counted in REMEAS-n. rs/rust: M 9 rounds, L 3 rounds; rs/llvm: M 9 rounds, L 1 round.

| lane | cell | rs/rust | rs/llvm | allocs per round (pruv / hand) |
|---|---|---|---|---|
| body (`log_body`) | M 10,000 calls | 1.296 | 0.859 | 75456 / 75456 |
| body | L 1,000,000 calls | 0.993 | 0.373 | 7539089 / 7539089 |
| lines (`stream_lines` + `stream_rest` per chunk) | M 10,000 calls | 0.666 | 0.982 | 853214 / 853214 |
| lines | L 1,000,000 calls | 0.621 | 1.071 | 84769852 / 84769852 |

Texts: 1..20 lines, CRLF / LF mixed, trailing spaces, about one line in 16 of 1,990..2,100 units with Hangul and emoji
around the cut; the stream lane feeds the same texts in random 1..400-byte chunks. A pool of 8,192 texts is reused
round-robin. No cell reaches 1.5x. The lines lane copies the growing rest per chunk on a long line (as `rest += chunk`
does in TS), the same in both lanes.

## Contracts

- `max_line` `== 2000`, `log_file_count` `== 3`; `log_file` / `source_name` lengths per index.
- `log_directory`: exactly `4` for empty, `len + 4` after a `/`, else `len + 5`.
- `ws_len_before`: 0..3, within `end - lo`, exact on ASCII. `push_cut`: at most `out + (hi - lo) + 3` bytes, exact when
  the line is at most 2000 bytes.
- `log_body`: source 0..4, `len(at) <= 256`; empty text gives empty; at most `300 * (len + 1)` bytes.
- `dropped_notice`: at least `len(at) + 41` bytes.
- `stream`, `stream_lines`, `stream_rest`: bounds; a chunk with no `\n` (short rest) gives no lines and `rest + chunk`.
  `stream_end`: exact. `tail_lines`: no longer than the text. `tail_merge`: exact length in the three cases.

## Gaps and notes

- LMAPAH-G1: a struct result is not an entry result; `stream` is internal with one entry per field.
- LMAPBB-G2: no clock / time zone in Pruv; the host passes `at`.
- LMAPAT-G1: Buffer decoding stays in the host; the port takes the decoded text.
- SPEC R-6e-31f-1 (as LMAP-AV): a `vec_get::<String>` slot view may only be a direct `str` argument of a user fn
  (`foreign_owned_type` for `string_from(vec_get(..))`), so `tail_merge` copies through `copy_line`.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, M cell only (`--cells 10000:9`, 9 rounds); the default cells, including L, hit the 600 s per-run timeout and are not measured; WSL 1-min load 0.8-1.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | body 10000 | 0.785 (0.782-0.788) | at or under hand |
| rs/rust | lines 10000 | 0.975 (0.969-0.977) | at or under hand |
| rs/llvm | body 10000 | 0.817 (0.813-0.823) | at or under hand |
| rs/llvm | lines 10000 | 0.979 (0.977-0.982) | at or under hand |

## Perf (PC Linux, REMEAS-10, K=3)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with the harness's default round count; WSL 1-min load 2.3-10.8 at run start (loaded: 1 of 3 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | body 1000000 | 0.786 (0.757-0.825) | at or under hand |
| rs/rust | lines 1000000 | 0.973 (0.959-0.976) | at or under hand |
| rs/llvm | body 1000000 | 0.816 (0.789-0.859) | at or under hand |
| rs/llvm | lines 1000000 | 0.978 (0.956-1.019) | noise band (under median) |
