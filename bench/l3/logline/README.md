# LMAP-BI: log line text (Lair @ a82308fe)

`logText`, the `EXPECTED_REFUSALS` table, `refusalCode` and the line texts of `logRequestFailure` / `logNotice`
(`src/backend/runtime-log.ts`, the whole file, 74 lines). Hand Rust first (`hand/logline.rs`), Pruv in the same
structure (`root.pruv`), contracts pin the boundaries. Node runs the Lair lines as the judge (LMAP-O form).

## Pieces (Lair commit a82308fe)

| Lair source | lines | Port (hand and root.pruv, same order) |
|---|---|---|
| `logText(text, maximum = 300)` | 9-12 | `default_maximum` (300), `first_line` (byte bounds of the first line whose trim is not empty, trimmed; `(0, 0)` for `?? ''`), `cut_line` (`slice(0, maximum)` + `…` in UTF-16 units), `log_text(text, maximum, keys, escaped, home)` |
| `EXPECTED_REFUSALS` | 18-40 | `expected_refusal(i) -> str` (Set order, `""` past the end), `refusal_count` (21), `is_expected(code)` (one compare per entry in Set order, LMAPBB-G1) |
| `refusalCode(error, pending)` | 46-55 | `lair_head` (`/^(LAIR_[A-Z_]+)(?::\|$)/` as a byte test, the head end or 0), `refusal_of` (0 none, 1 `code`, 2 head, 3 `receipt-pending`), entries `refusal_code_has` / `refusal_code_text` (the `string \| undefined` result as one entry per field, LMAPAH-G1) |
| `logRequestFailure(kind, error, loggable, pending)` | 58-70 | `refusal_line(kind, code)` = `요청 거절 · {kind} · {code}`, `push_line`, `error_line(kind, has_stack, stack, text, keys, escaped, home)` = `요청 처리 오류 · {kind} · {stack ?? logText(text)}` |
| `logNotice(message)` | 72-74 | `notice_line(message, keys, escaped, home)` = `실행부 알림 · {logText(message)}` |

Host side (not ported, crosses as params): `error.code` read and `typeof code === 'string'` (`has_code`, `code`),
`instanceof Error` (`is_error`) and `error.message` / `String(error)` (`message`), the `pending(error)` callback
result, `loggable(...)` and the `error.stack?.replace(...)` result (`has_stack`, `stack`: an empty stack is not
nullish, so it is a pair, not a plain `str`), `console.*`, and the module state the callees read: `everKeys` /
`everKeysEscaped` (`keys`, `escaped`) and `homedir()` (`home`).

Callees, copied unchanged with their private fns from main (never ported again):
- `redact_provider_keys(text, keys, escaped)` from `bench/l3/keyredact/root.pruv` (and its hand). The only edit:
  keyredact's `redacted()` is renamed `provider_redacted()` (and its one use), because diagredact has its own
  `redacted()`; both return `<redacted>`.
- `redact_text(text, home)`: copied from bench/l3/diagredact as of Pruv 396c5c76 (LMAP-AZ form, Lair 5a1b2e62);
  diagredact moved to dc75b4738 in LMAP-AAB.
- Lair `src/backend/provider-accounts.ts` and `src/backend/diagnostics.ts` are unchanged between 5a1b2e62 (the commit
  those two ports were judged at) and a82308fe (`git log 5a1b2e62..a82308fe -- <both files>` is empty). The judge
  copy re-asserts the keyredact ranges and diagredact pieces against a82308fe.

Constants are fns (`default_maximum`, `refusal_count`; LMAPAL-G2). No `Option<String>` param (LMAPAS-G1 does not
apply: `has_code` / `has_stack` pairs). `keys` / `escaped` are read `Vec<String>` params, a host view on rs/llvm
(LG-LLVM-6).

## Run

```
python3 bench/l3/logline/run.py --only cases              # judge (Node 26) vs hand and Pruv, rs/rust and rs/llvm
python3 bench/l3/logline/run.py --only mutants            # root.pruv mutants on rs/rust
python3 bench/l3/logline/run.py --only perf --rounds 15   # M / L vs hand
```

`cases` needs Node 26 and the Lair checkout (`git show a82308fe:...`), or `--lair-copy DIR` holding the three
`src/backend/` files at that commit. The judge copy (`work/lair/`): `lair.ts` = runtime-log.ts whole (line count and
sha256 asserted), its two import lines pointed at `provider.ts` (the keyredact ranges + glue) and `diagnostics.ts` (the
diagredact pieces + a `homedir` stand-in), one appended export line; `spec1.ts` = KD-1, `spec.ts` = KD-1 + KD-3.
Every run also checks the structure (fn names of root.pruv and hand in file order).

## TS behaviour rows

| row | kind | what | port |
|---|---|---|---|
| first non-blank line, trimmed, then provider keys, then pattern redaction, then cut | intent | redact before cutting so a secret is not half kept; first line first so the cost is bounded by that line | same |
| `?? ''` when no line is non-blank | intent | empty log text | `(0, 0)` |
| cut in UTF-16 units, `…` appended only when longer than `maximum` | intent | | `units`, `cut_line` |
| KD-1: `trim()` is the JS white space set (U+00A0, U+FEFF, U+2028, U+3000, ...) | accident | the port trims ASCII 9..13 and 32 (`is_ws`); judged by `spec1.ts` (1293 KD1 rows) | ASCII |
| KD-3: `slice(0, maximum)` can cut a surrogate pair and leave a lone high surrogate before `…` | bug | not valid UTF-8 text; the port cuts on a code point boundary (the pair is dropped whole); judged by `spec.ts` (106 KD3 rows) | code point cut |
| `typeof code === 'string'` + table, then `LAIR_` head of `error.message` only for `Error`, then `pending` | intent | order kept; head only when `is_error` | `refusal_of` |
| regex `$` without `m` is end of text only (`LAIR_STALE\nmore` has no head) | intent | | `i == len(m)` |
| `LAIR_RECEIPT_MISMATCH` not in the table | intent (doc comment) | an error line | same |
| an empty `stack` (`''`) is not nullish: the error line ends in `· ` with no text | accident | kept | `has_stack` |
| `maximum` < 0 | out of scope | no caller passes one (11 call sites use the default) | `requires 0 <= maximum` |
| a text over 1 GiB (`MAX_TEXT`) after key or pattern redaction | out of scope | the port returns `""` | guard |

## Results (seed 1, 4000 random + boundary cases)

- Judge: 8431 cases (C 1, L 3793, N 580, Q 2474, F 1583); kd column 7032 `-`, 1293 KD1, 106 KD3, 0 lone surrogates.
- rs/rust: 8431 cases, 0 unexplained differences. rs/llvm: 8431 cases, 0 unexplained differences.
- Mutants (rs/rust): 20 of 20 detected: a table entry text, a `has` entry, the head class without `_`, a space ending
  the head, the code not checked against the table, the head read for any value, the whole message as the head, the
  pending text, an astral char counted as 1 unit, `<=` to `<` at the cut, the ellipsis, an empty first line accepted,
  the trim set (space only, no tail trim), keys unused, no pattern redaction, the stack branch flipped, the notice and
  refusal marks, the default 299.
- Structure: 78 fns in root.pruv and hand, same names in the same order.

## Perf (PC Linux lane, `linuxrun.sh`, 15 rounds, median ns per round, ratio = Pruv / hand)

M: `logText` on a 300 B one-line error (1000 calls per round), `refusalCode` on 1 message (1000 calls per round).
L: `logText` on a 1 MB multi-line error whose first line (about 4 KB, after two blank lines) holds key 42 of 100;
`refusalCode` on 10,000 messages (driver loop). 100 keys of 20-60 bytes, no escaped forms.

| backend | cell | ratio | allocs pruv / hand | gate |
|---|---|---|---|---|
| rs/rust | logText M | 0.740 | 19000 / 18000 | on |
| rs/rust | logText L | 0.760 | 20 / 19 | on |
| rs/rust | refusalCode M | 0.868 | 1000 / 1000 | on |
| rs/rust | refusalCode L | 0.916 | 6849 / 6849 | on |
| rs/llvm | logText M | 0.875 | 18000 / 18000 | on |
| rs/llvm | logText L | 0.942 | 19 / 19 | on |
| rs/llvm | refusalCode M | 1.011 | 1000 / 1000 | on |
| rs/llvm | refusalCode L | 0.957 | 6849 / 6849 | on |

All cells are at or under 1.05, so LGLLVM6-V1 (100-key read view) and VEC-PUSH-1 / LMAPAY-P1 (no `vec_push` here)
are not hit. The one extra alloc per `logText` call on rs/rust is the copied callee code, not this piece.

Finding: a `-> str` fn returning a literal is a `String::from` copy on rs/rust. The first `is_expected` looped over
`expected_refusal(i)` (as the hand did) and measured 5.0-5.7x on rs/rust (14 allocs per message) and 3.5-4.2x on
rs/llvm; it now compares against each literal in Set order, in hand and Pruv alike.

## Gaps cited

- LMAPBB-G1: no `HashSet` on rs/llvm, the Set is a fixed table + linear find.
- LMAPAH-G1: `refusalCode`'s `string | undefined` result is two entries (`refusal_code_has`, `refusal_code_text`).
- LMAPAL-G2: constants as fns.
- LMAPAS-G1: not hit (pairs instead of `Option<String>` params).
