# Claude compaction failure reason, summary cut, message text and minimal summary argv

This LMAP-NM piece ports the pure decisions in Lair `src/backend/claude-compact.ts` and `src/backend/claude-summary.ts`
at commit `d0be5789` (identical to `417befa1` for these files). Pinned line numbers (re-read at that commit; they differ
slightly from the scan): compact `count` 25-27, `failureError` 31-35, `messageText` 38-44, the summary cut 159-161
(`SUMMARY_LIMIT` 18, `SUMMARY_CUT_NOTE` 19); summary `count` 25, `MINIMAL_SYSTEM` 29, `minimalArgs` 47-54. The Node
judge asserts each copied line against the Lair copy, then runs the real TypeScript (types stripped) with fake host facts
(`object` shape, `wire`, `WireError`, the channel settings of the account).

Host (not ported): JSON reads and `object()`, `WireError`/`wire`, `channelSettings` and its cache, `JSON.stringify` of the
settings (passed as text), `trim()`, the cut note text and its length, the child process and stream plumbing.
Cited, not ported: the constants at compact 9-19 and summary 10-19 (`SUMMARY_LIMIT` 60000, the 22-unit cut note,
`MINIMAL_SYSTEM`). The judge asserts the 60000, the 2000 and the `MINIMAL_SYSTEM` text against `root.pruv`.

JS `length` / `slice` count UTF-16 units. They are counted once from the UTF-8 bytes: a continuation byte adds 0, a lead
byte >= 240 adds 2, any other byte 1. The cut stops before a code point that would pass the limit.

## Encoding

| Entry | Inputs and results |
| --- | --- |
| `compact_failure` | 0 empty (no reason), 1 raw contains `Not enough messages` (byte loop), 2 error prefix. |
| `compact_reason` | `raw.slice(0, 2000)` as whole code points. |
| `summary_keep` | Bytes kept of the trimmed summary: `value.length > 60000` is a cut exactly when keep < len. The host adds the note and the tail length (22). |
| `message_text` | kind 0 string content (`text`), 2 array, 1 anything else (empty). For an array the host sends `joined` (the texts of the `type === 'text'` blocks with a string `text`, concatenated) and `lens` (byte length per array element, -1 for a skipped element). The entry joins with `\n\n`. |
| `count_opt`, `count_or_zero` | kind 1 holds an exact integer (an i64), other kinds carry no number (non-number, NaN, fraction, Infinity, beyond i64 on either side); result -1 / 0 when not a safe non-negative integer. |
| `minimal_args` | The argv joined by NUL (the host splits on NUL; the empty `--tools` value survives). `--model <m>` only when the model is not `default`; `--resume <id> --fork-session` only with a thread id. |

## Known differences (KD)

- KD-1 (gap-free): none beyond the encodings above; a host value never reaches an entry unvalidated (`MODEL` / `SESSION_ID` regexes run first, and neither allows NUL).
- KD-2: a code point straddling the 2000 / 60000 cut is dropped by the port; the TypeScript `slice` keeps its lone high surrogate (which the host would send as U+FFFD). The judge compares the spec (`slice` minus a trailing lone high surrogate) and asserts the real value in `compact.failureError` / `cutSummary`.
- KD-3: `count(-0)` is `-0` in TypeScript and 0 here; the judge compares with `+ 0`.
- Host: strings with lone surrogates cannot reach a `str`; the judge does not send them.

## Gaps cited

LMAPHS-G1 (substring find is a byte loop in both hand and Pruv), LMAPKF-C1 (the exact join of `message_text` and the argv
bytes of `minimal_args` are not pinned by contracts: `message_text` pins the length for kinds 0 and 1 and an upper bound
for arrays; `minimal_args` pins exact length only for `default` without a thread, bounds otherwise; `cut_at` cannot pin
"over the limit means a cut" because a `str` is not known to be valid UTF-8, so `summary_keep` pins only the short
range), LMAPJE-P1 (tiny `minimal_args`), LMAPIZ-P1 (the `lens` slice plus joined text instead of a `Vec<String>`).

## Results

Check on PC Linux (`linuxrun.sh`, slot run of `run.py --lair-copy`): 1118 fixtures, 0 unexplained differences on rs/rust
and on rs/llvm for both the hand Rust and the Pruv lane; 14/14 mutants killed on both backends (8 by the judge, 6 by
verification).

Perf smoke, PC Linux (5 rounds, median; `sol` = Pruv, ratio = Pruv / hand). Smoke only; cells over 1.0x are owed to REMEAS-n.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `compact_failure` M (4 MiB raw, needle at the end) | 0.96x | 0.65x |
| `compact_reason` M (4 MiB raw) | 1.00x | 1.03x (owed to REMEAS-n) |
| `summary_keep` M (3.3 MB text) | 1.11x (owed to REMEAS-n) | 0.90x |
| `message_text` M (20000 blocks) | 0.78x | 0.71x |
| `minimal_args` tiny | 1.03x (owed to REMEAS-n) | 1.05x (owed to REMEAS-n) |

Largest cell 1.11x: no cell reaches 1.5x, so no cause row is owed.

## Running

```sh
python3 bench/l3/claudetext/run.py --lair-copy <dir holding src/backend/claude-compact.ts and claude-summary.ts>
python3 bench/l3/claudetext/run.py --lair-copy <dir> --perf
```

rs/llvm builds pass `--cfg llvm` so the harness reads the owned `String` through `as_slice()`.
