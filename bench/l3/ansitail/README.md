# ANSI display and policy tails

These ports use Lair commit `dc75b4738` (`engine-install.ts` is byte-identical to the previous pin `8bd72631`, so no output changed) and structure-matched hand Rust as the performance reference.

| Pruv entry | Lair function in `src/backend/engine-install.ts` | Behavior |
| --- | --- | --- |
| `strip_decoration(line: str) -> String` | `stripOneDecorationLine` | Remove a standalone leading mark and its following horizontal whitespace while keeping indentation. |
| `trim_utf16_tail(text: str) -> String` | `trimUtf16Safe` | Keep up to 8,000 UTF-16 units, dropping a whole character if it crosses the cut. |
| `bounded_tail(current: str, piece: str) -> String` | `boundedTail` | Keep the suffix of two borrowed inputs. An empty piece preserves the entire current value. |
| `last_lines(text: str, count: usize) -> String` | `lastLines` | Drop trailing LF bytes and copy the last `count` lines. The Lair default is 8. |
| `sanitize_display(data: str) -> String` | `sanitizeDisplayText` | Clean terminal sequences and CR/LF, strip each line into a single builder, and trim the result. |
| `term_plain(state: AnsState, data: str) -> String` | `plainFromAnsi` + `applyCrLf` | Text kept from one chunk, starting in `state`. |
| `term_state(state: AnsState, data: str) -> AnsState` | the state both leave behind | State to carry into the next chunk. |

The cleaner at the top of `root.pruv` comes from [bench/l0/term_plain.pruv](../../l0/term_plain.pruv), which packs its state into an `i64`. Here it is `AnsState { mode: Mode, skip_lf: bool }`, each step returns `Step { state, emit: Emit }`, and the classified character is `Unit { kind: UnitKind, code: u8 }`. `sanitize_display` starts from `Mode::Plain` with no pending CR, which matches the pinned `freshAnsState()` with `applyCrLf(false, ...)`. The judge checks that initial state, and its `walk` cases carry the state across two or three chunks and compare both the text and the final state with the TS functions.

Pruv and hand Rust have the same types and functions in the same order, with one difference: the code-point decode in `decoration_cut` / `is_decoration` uses `i64` in Pruv and `u32` in Rust, because `&`, `<<` and `|` are refused on small integers (LMAPXT-G1).

From this directory, run `python3 run.py --only structure`. For both back ends, run `python3 run.py --only cases` and `python3 run.py --only mutants`. Without a local Lair checkout, pass `--lair-copy /path/to/pinned-copy` containing `src/backend/engine-install.ts`. The judge authenticates excerpt ranges against hashes from the pin, checks each copied line, and strips types from the isolated oracle with Node 22.13 or newer. Set `PRUVC_RS` to a compiler binary or let the runner find or build the release compiler offline. All generated files go under `work/`.

Run `python3 run.py --only perf --rounds 7` for the M sanitize cell and the L trim, last-lines and 1 MiB `term_state` cells. Use `--cells sanitize_display:200,trim_utf16_tail:1000,last_lines:1000,term_state:20` to set calls per pass. Each lane runs in its own process, lanes alternate, and the runner reports Pruv / hand for time, allocations, peak heap and max RSS.

| ID | Domain difference | Spec check |
| --- | --- | --- |
| KD-1 | A JavaScript string can contain an isolated UTF-16 surrogate. The UTF-8 `str` inputs cannot represent one. | The judge checks preservation by the raw operations away from the cut, the low-surrogate skip at the cut, and removal by sanitize. It also checks that UTF-8 encoding substitutes U+FFFD for either isolated surrogate. |

`term_plain` exposes only a length bound. The verifier still rejects an exact sanitize postcondition for input `"a"` (`verify/ensures: cannot prove postcondition ... in crate::sanitize_display`). The Node comparison checks byte preservation for the full sanitize pipeline.

LG-USIZE: positions usize, bytes u8
