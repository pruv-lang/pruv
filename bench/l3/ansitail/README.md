# ANSI display and policy tails

These ports use Lair commit `8bd72631` and structure-matched hand Rust as the performance reference.

| Pruv entry | Lair function in `src/backend/engine-install.ts` | Behavior |
| --- | --- | --- |
| `strip_decoration(line: str) -> String` | `stripOneDecorationLine` | Remove a standalone leading mark and its following horizontal whitespace while keeping indentation. |
| `trim_utf16_tail(text: str) -> String` | `trimUtf16Safe` | Keep up to 8,000 UTF-16 units, dropping a whole character if it crosses the cut. |
| `bounded_tail(current: str, piece: str) -> String` | `boundedTail` | Keep the suffix of two borrowed inputs. An empty piece preserves the entire current value. |
| `last_lines(text: str, count: i64) -> String` | `lastLines` | Drop trailing LF bytes and copy the last `count` lines. Count is nonnegative. The Lair default is 8. |
| `sanitize_display(data: str) -> String` | `sanitizeDisplayText` | Clean terminal sequences and CR/LF, strip each line into a single builder, and trim the result. |

`root.pruv` starts with the unchanged [terminal cleaner](../../l0/term_plain.pruv), including its private helpers. State 0 encodes plain mode without a pending escape or CR. It matches the pinned `freshAnsState()` with `applyCrLf(false, ...)`. The judge checks the initial state and compares the complete sanitized value against the TS body, final line, and UTF-16 trim.

One allocation difference from the hand Rust remains. The reused cleaner predates borrowed views: it copies each kept character with `substr` and copies the whole result again with `string_to_str`. The hand `term_plain` pushes the borrowed slice and returns its builder. The copy here stays unchanged, so `sanitize_display` pays that cost until the L0 piece is reshaped.

From this directory, run `python3 run.py --only structure`. For both back ends, run `python3 run.py --only cases` and `python3 run.py --only mutants`. Without a local Lair checkout, pass `--lair-copy /path/to/pinned-copy` containing `src/backend/engine-install.ts`. The judge authenticates excerpt ranges against hashes from the pin, checks each copied line, and strips types from the isolated oracle with Node 22.13 or newer. Set `PRUVC_RS` to a compiler binary or let the runner find or build the release compiler offline. All generated files go under `work/`.

Run `python3 run.py --only perf --rounds 7` for the M sanitize cell and the L trim and last-lines cells. Use `--cells sanitize_display:200,trim_utf16_tail:1000,last_lines:1000` to set repetitions per round. The harness alternates lane order and reports median nanoseconds per call.

| ID | Domain difference | Spec check |
| --- | --- | --- |
| KD-1 | A JavaScript string can contain an isolated UTF-16 surrogate. The UTF-8 `str` inputs cannot represent one. | The judge checks preservation by the raw operations away from the cut, the low-surrogate skip at the cut, and removal by sanitize. It also checks that UTF-8 encoding substitutes U+FFFD for either isolated surrogate. |

The unchanged `term_plain` exposes a length bound. The verifier rejected an exact sanitize postcondition for input `"a"` with `verify/ensures: cannot prove postcondition (line 308) in crate::sanitize_display`, allowing an abstract terminal-cleaner result of `"b"`. The Node comparison checks byte preservation for the full sanitize pipeline.
