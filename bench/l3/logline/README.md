# LMAP-AED · Runtime log lines

The port follows Lair `fc77541762ba81e87b48a98e6652b2d1523e753c`. The 74-line
`src/backend/runtime-log.ts` has the same Git blob as at `a82308fe`
(`3c756027bca923cd3e49d7654f29433315616e17`).

| Lair source | Lines | Port |
|---|---:|---|
| `logText` | 9–12 | `first_line` returns `Option<Line>` with `usize` byte offsets. `log_text` passes the trimmed view to `mask_line`, which masks provider keys, reads diagnostics' `Redacted.text`, and truncates by UTF-16 units. |
| `EXPECTED_REFUSALS` | 18–40 | `expected_refusal` returns `Option<String>` in Set order. `refusal_count` is 21 and `is_expected` makes the membership comparisons in the same order. |
| `refusalCode` | 46–55 | `refusal_code` takes the host's optional string code and returns `Option<String>`. It tries a listed code, the `LAIR_` head of an Error message, and the pending result, in that order. |
| `logRequestFailure` | 58–70 | `refusal_line` and `error_line` render the output. The host selects the route and supplies the optional stack, which takes precedence when present, including an empty stack. |
| `logNotice` | 72–74 | `notice_line` uses the default 300-unit limit. |

The provider block is the paired `bench/l3/keyredact` implementation at Pruv
`f0d1bbed`, through `redact_provider_keys`, with its marker getter renamed
`provider_redacted`. It keeps separate key and escaped-key vectors, the
`Vec<Run>` of byte spans, and left-first tie ordering. The judged provider
ranges are 15–16, 27, 171–186, 212–218, and 248–340. The oracle supplies
`tablesOf` to build the same failure table for a form.

The diagnostic block is the paired `bench/l3/diagredact` implementation at
the same Pruv commit. Its `Redacted` result includes the text and counts from
the ordered passes, starting with the cookie pass. The oracle loads
diagnostics lines 11–14, 47, and 249–280 with a stub for `homedir`.

## Judge

`run.py` checks the full SHA-256 for all nine ranges, using UTF-8 lines joined
with LF and no final LF. It separately checks the runtime file's line count
and final LF. It rewrites the two imports and applies two normalization rules
with exact syntax match counts. KD-1 trims ASCII whitespace. KD-3 drops a
whole code point when the UTF-16 cut would split a surrogate pair.

The harness translates its wire fields into typed arguments. Node reads the
exception's type, code, message and stack and observes the console output.
Use the pinned Lair checkout or pass a copy of the three source files with
`--lair-copy DIR`.

```sh
python3 bench/l3/logline/run.py --only cases --lair-copy DIR
python3 bench/l3/logline/run.py --only mutants --lair-copy DIR
python3 bench/l3/logline/run.py --only structure
python3 bench/l3/logline/run.py --only perf --rounds 9
```

The default judge uses 8,431 historical rows and 22 fixed rows on both
backends, with hand Rust checked against the same oracle. Fixed rows check the
full text for cookie headers, first-line selection, provider precedence,
cuts around the replacement length, and absent versus empty stacks.
The mutation gate exercises the 20 existing mutations and two additions,
omitting the cookie pass and cutting before masking. The shape check verifies
the paired source digests, the fields and variants of all nine types, and the
ordered control and allocation operations in 76 functions.

## Smoke workloads

M uses a 300-byte error line and one refusal message, each repeated 1,000
times per timing round. L uses a 1 MiB multiline error with a roughly 4 KiB
first nonblank line and 10,000 refusal messages. Both log workloads use 100
provider keys. Time is recorded in alternating lane order. A separate runner
records allocation events, peak live heap above the input baseline, and max
RSS per lane.
