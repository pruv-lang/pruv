# Browser relay queue

## Step 0 redesign

- Replace `Array.from` with a UTF-8 lead-byte count. The preview scan stops at the first omitted lead byte.
- Leave object spread and string concatenation in the host. The host keeps the `Pending` item and appends text when the verdict permits it.
- Leave the Promise queue, WeakMap, callbacks, toast, and `t()` in the host.

The source is Lair commit `9045eacf`. The fixture pins `src/renderer/browser-relay-queue.ts` lines 1–81 and `src/shared/input-limits.ts` line 5.

| File | Role |
| --- | --- |
| `root.pruv`, `hand/relayq.rs` | Pruv and hand Rust ports of the pure decisions |
| `judge.mjs`, `lair-lines.ts` | Check the pinned lines individually and execute the original count function and expressions in a Node VM with fake i18n and util imports |
| `harness.rs` | Replay cases and measure alternating Rust and Pruv rounds with matching checksums |
| `run.py`, `pruv.json` | Generate deterministic and seeded cases, build the backends, and check four mutants |

| Entry | Result |
| --- | --- |
| `remote_text_total_max()` | 20,000 |
| `code_points(text)` | Unicode code point count from Lair's `countOf` text arm |
| `merge_verdict(has_last, started, last_is_text, input_is_text, last_count, added, max)` | 1 to append when the last item is waiting, both inputs are text, and the sum is at most `max`. Otherwise 0 for a new item. |
| `preview(text, max_points)` | Original text if it fits. Otherwise the first `max_points` whole code points followed by U+2026. |
| `preview_cut(text, max_points)` | 1 when the preview omits code points, otherwise 0 |
| `is_release(kind, phase)` | 1 for mouse (kind 1) and up (phase 1), otherwise 0 |

Run from the repository root with Rust and Node providing `node:module.stripTypeScriptTypes`. The LLVM backend also needs Clang.

```sh
python3 bench/l3/relayq/run.py --lair-copy /path/to/pinned-copy --hand-only
python3 bench/l3/relayq/run.py --lair-copy /path/to/pinned-copy --backend both
```

The Lair copy needs both source files at their original paths and defaults to `_lair` under this directory. Use `--backend rs/rust`, `--backend rs/llvm`, or `--backend both`. Choose `--only cases|mutants|perf` to isolate a phase. `--seed` and `--random` control the random cases, and `--rounds` controls the timing repeats. `--pruvc` defaults to `PRUVC_RS` or the repository's `pruvc-rs/target/release/pruvc`.

Case tokens use 0/1 flags and `x`-prefixed UTF-8 hex strings. Results use decimal integers or the same string encoding. The four mutants reject an exact-limit merge, count continuation bytes as points, omit the ellipsis, or reverse the mouse phase check. Each must fail verification or differ from the Node judge.

## Known differences and gaps

The VM substitutes explicit preview and merge limits for boundary tests. Lair supplies 80 and 20,000 at runtime. The judge injects pending state and numeric counts at the merge condition, including combinations that the queue cannot produce. The port accepts nonnegative merge counts and limits up to 10¹² per argument, text up to 1,048,576 UTF-8 bytes, and nonnegative preview limits. The contracts pin merge and release decisions, empty and zero-limit previews, full-fit sizes, and ASCII boundaries. The judge compares exact bytes for Unicode previews.

JavaScript can hold lone surrogates, which cannot occur in UTF-8 text. Combining marks and ZWJ sequence components count as separate code points. A byte begins a code point when `(b & 0xC0) != 0x80`. Hand Rust walks bytes and positions as `u8` and `usize` (LMAPHE-S1). Conversion to `i64` is at the scalar result boundary for the point count.

The four queue flags stay in one `merge_verdict` entry because Lair evaluates them in one condition. The small-call and bool-argument gaps LMAPJE-P1 / KR-P1 / LG-P1 apply to the merge smoke cell. Timings have no pass/fail ratio. The cells are `code_points L` on 1 MB of mixed-width UTF-8, `merge_verdict M` on 100,000 tuples (smoke only), and `preview L` on the same text with early cut, late cut, and exact fit.
