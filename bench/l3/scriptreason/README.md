# LMAP-NF — script reason and needs

This benchmark ports four pure decisions from Lair commit `417befa1` in `src/backend/automation/script-host.ts`.

| Entry | Pinned source | Result |
| --- | --- | --- |
| `stderr_reason` | `stderrReason`, lines 105–116 | Two half-open byte ranges in the input. The host joins nonempty ranges with one space and uses undefined for an empty result. |
| `text_ok` | `text`, line 93 | Acceptance for string kind `1` with positive UTF-16 length up to the supplied maximum. The source default is 2,000. |
| `whole_kind` | `whole`, lines 119–120 | `-1` for undefined (kind `0`), `-2` for invalid, or the accepted integer. The host assigns kind `2` to safe integers and kind `1` to other present values. |
| `needs_plan` | `needsOf`, lines 123–135 | Four integers per accepted item. These are the source index, name start, name end, and own label byte length (`-1` selects the name). |

The three needs limits come from `src/shared/task-actions.ts` lines 28–37, with `needsMax = 20`, `needNameMax = 64` and `needLabelMax = 200` at lines 32–34. The entry takes the limits as parameters. The host packs UTF-8 names and labels into two strings and supplies interleaved byte lengths in source order. Empty or non-string names have length zero. Missing and non-string labels use a negative length. A present empty string has length zero and remains an own label. The adapter supplies complete pairs aligned to UTF-8 character boundaries. Scalar length checks bound proof arithmetic without an elementwise entry requirement.

`runScript` (137–574), including spawn, clocks, pipes, and the unknown JSON result-line read, stays on the host. The same applies to `rearmScriptClocks` (87–89), `saveShot` (577–591), and `readShot` (595–602).

## Scans and units

The stderr scan retains byte ranges for the last eligible line, last error, first stack location, last Python location, and first script suffix. It compares the selected contents before either cut. The suffix recognizer remembers whether the current digit group starts at an eligible colon and whether the previous group can extend into it. The Python recognizer stops at the first dot-excluded line terminator and accepts any closing quote after a nonempty path followed by the literal suffix and an ASCII digit. Fixed fixtures and generated traces judge both recognizers against the pinned regexes.

Both ports use the ECMAScript whitespace and line terminator byte patterns for trim and stack prefixes. A supplementary UTF-8 scalar counts for two UTF-16 units. The prefix and suffix cuts preserve character boundaries and omit the partial scalar if the source cut splits its surrogate pair. The judge counts each such projection before comparing. Lone surrogates in source inputs are outside the UTF-8 transport.

## Running the gate

Use Node with `node:module.stripTypeScriptTypes`, the Rust Pruv compiler, rustc, and clang for LLVM. The oracle verifies SHA-256 for every executed source line. The local ignored `.lair-copy` has the two files in their original paths and can be transferred to a machine without the Lair checkout.

```sh
python3 bench/l3/scriptreason/run.py --lair-copy bench/l3/scriptreason/.lair-copy [--perf --rounds 3]
```

Set `PRUVC_RS`, `RUSTC` or `CLANG` if the tools are outside PATH. The driver uses temporary files under this benchmark. The default gate verifies the Pruv source for both backends and judges both Pruv backends and hand Rust. It builds the mutants without proof verification so rejection must come from the runtime comparison. `--hand-only` exercises the oracle and reference on systems without Pruv.

On the home PC (Linux), the default seed `2026` and `--random 2000` gave 4,621 cases per lane for hand Rust, Pruv rs/rust and Pruv rs/llvm, with zero mismatches. The oracle applied 64 UTF-16 cut projections.

| Entry | Cases |
| --- | ---: |
| `stderr_reason` | 2,240 |
| `text_ok` | 104 |
| `whole_kind` | 175 |
| `needs_plan` | 2,102 |

All five Rust-backend mutants were detected. The mismatch counts were 811 for first error, 2 for last stack place, 7 for shortening the pick cap, 10 for rejecting the inclusive integer maximum, and 421 for retaining duplicates.

## Notes

The ownership search found no matches for `script-host.ts`, `stderrReason`, or `needsOf` in `bench/l3/**/README.md` on local `main` or the six locally available refs unmerged into main (`lair/pc-first-{2ae2,3122,b25c,b394,e1d9}` and `lair/task-a622`).

| Gap row | Status |
| --- | --- |
| LMAP-T (KD) | UTF-16 slices that split a supplementary character are compared after dropping the partial character. |
| LMAPHS-G1 | Literal search and ASCII-insensitive matching use byte loops in both ports. |
| LMAPCF-G1 | ECMAScript whitespace and line terminators use fixed byte patterns. The judge covers the whitespace set. |
| LMAPJU-G1 | The stderr entry returns integer ranges. The host slices and joins the original text. |
| LMAPKF-C1 | Scalar contracts cover the verdict tables. Stderr proves a four-slot result. Needs proves the zero-cap and empty-layout boundaries and the maximum output size. Exact selection, cut offsets, and needs acceptance remain judge-checked. |
| LMAPJJ-P1, LMAPJE-P1 | `--perf` prints smoke ratios (3 rounds, PC Linux, smoke only, owed to REMEAS-n). rs/rust: stderr_reason L 1.391x, needs_plan M 0.863x, text_ok tiny 1.018x, whole_kind tiny 0.992x. rs/llvm: 0.919x, 0.892x, 1.256x, 2.099x. The two tiny cells above 1.5x on llvm have identical function bodies in hand and Pruv (rs/rust ratio is 0.992x). The llvm backend links the Pruv function as a separate object, so the call is not inlined into the timing loop (tiny-call boundary, LMAPJE-P1). |
| LMAPJF-P1 | The scans retain candidate ranges instead of collecting all lines, so the per-line push shape is outside the gate. |

The correctness fixtures include multi-thousand-line stderr traces, needs lists with mixed invalid rows and duplicates near the count cap, and tiny scalar calls. Host IO is outside the gate.
