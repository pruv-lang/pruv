# Send / stop summaries (stopsum)

Pinned Lair commit `dc75b4738`, files `src/backend/app-actions.ts`, `src/backend/common.ts` and `src/shared/i18n/wire.ts` (the judge checks all three sha256 sums and asserts every cut line).

| Port | TypeScript lines |
| --- | --- |
| `had_running_turn(turns)` | app-actions.ts 433–435 (`hadRunningTurn`) |
| `send_stop_summary(...)` | app-actions.ts 442–488 (`sendStopSummary`) |
| `explain_reply(...)` | app-actions.ts 1010–1014 (`explainReply`) |
| `leftover_line(...)` | app-actions.ts 2789–2805 (`leftoverLine`) |
| private text helpers | app-actions.ts `tx` 282, `isRecord` 299; common.ts 60–64 (`describeReceived`); wire.ts 31–34 (`wire`) |

Each entry writes the `JSON.stringify` text of the value Lair returns, in one pass into one reserved `String`. `send_stop_summary` and `explain_reply` return `{"unchanged":true}` where Lair returns the input untouched; the host keeps the original then. `leftover_line` returns `Option<String>`. `wireLocal` is stubbed in the judge to `"@<lang>"` plus the JSON of the wire value, so the i18n pair is compared as text.

| Shape | Reason |
| --- | --- |
| Queue, turns and steers are flat `Vec<record>` inputs; `target`, `queue` and `turns` are plain parameters | Top-level `Option<record>` parameters are refused (LMAPPLAN119-G1, rechecked in Step 0). A nested `Vec<Steer>` inside `Vec<Turn>` compiles. |
| `fallback_id` is `str` / `&str` | A `String` parameter becomes a runtime-specific type in the llvm binding. |
| `push_steer_state` takes the Vec and an index | A nested `vec_get(...).field` String is not accepted where `str` is expected. |
| Counts are `usize` | `u32` counts are not available (LMAPWB-G1). |
| Writes stop at 2^39 bytes | The guards prove the push bounds; the judged range never reaches them. Same in hand. |

## Known differences

None. 4692 judged cases (`send_stop_summary` 1805, `had_running_turn` 297, `explain_reply` 1075, `leftover_line` 1515), 0 differences on rs/rust and rs/llvm.

```sh
cd bench/l3/stopsum
python3 run.py --lair-copy /path/to/pinned/lair --rounds 5
```

Use `--only structure`, `--only cases`, `--only mutants`, or `--only perf`. Use `PRUVC_RS` or `CLANG` to select an installed compiler. Generated files go in `work/`. Smoke perf cells: `send_stop_summary_S` (1e6), `_M` (1e4), `_L` (100), `explain_reply_S` (1e6), `leftover_line_S` (1e6).

## Mutants

`run.py` carries 61 text mutants of `root.pruv`. Four candidates are left out as equivalent over the judged domain: `wire_guard` (`arg` is empty or a key of at least five characters, so `> 0` and `> 1` agree), `started_turn` (the turn is found by id, so its id equals the request id), and `explain_obj` / `explain_timeout` (aborted and timeout replies are strings and carry no key, so the key test fails either way).
