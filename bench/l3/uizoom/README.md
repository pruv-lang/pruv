# LMAP-OP UI zoom steps

Ports five verdicts from `createUiZoom` at Lair commit `ea9c703a`. The Rust and Pruv public functions share names, order and branch structure.

| Lair file and lines | Port function or host handling | Compared on original code |
|---|---|---|
| `src/desktop/ui-zoom.ts:43-50` | `zoom_saved_index(version_ok: bool, is_number: bool, table_index: i64, reset_index: i64) -> i64` | yes |
| `src/desktop/ui-zoom.ts:83-88` | `zoom_step_index(current: i64, direction: i64, n_steps: i64, reset_index: i64) -> i64` | yes |
| `src/desktop/ui-zoom.ts:89-91` | `zoom_set_index(is_number: bool, table_index: i64) -> i64` | yes |
| `src/desktop/ui-zoom.ts:75-81` | `zoom_change_plan(next: i64, current: i64) -> i64` | yes |
| `src/desktop/ui-zoom.ts:94-98` | `zoom_action_steps(browser_consumed: bool) -> bool` | yes |
| `src/shared/ui-zoom.ts:1-2` | host zoom table and exact value comparison | yes |
| `src/desktop/ui-zoom.ts:51-73` | save scheduling and flush, page apply, window-button fit | yes |
| `src/desktop/ui-zoom.ts:99-102` | IPC registration | no |

| Function | Inputs and result |
|---|---|
| `zoom_saved_index` | The table index when the version is the number 1 and the zoom is a number found in the table; otherwise the reset index. |
| `zoom_step_index` | Direction `-1` is previous, `1` is next, `0` is reset. At either end a move in that direction keeps the current index. |
| `zoom_set_index` | The table index when the value is a number in the table; otherwise `-1`, meaning skip the change. |
| `zoom_change_plan` | `0` same zoom; `1` schedule save, apply and notify. |
| `zoom_action_steps` | `false` when the browser consumed the action, otherwise `true` and the app steps its zoom. A missing browser callback, or one returning `undefined`, counts as not consumed. |

The host keeps the 13 zoom factors `[0.5, 0.67, 0.75, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3]` as `f64`. An exactly equal value becomes its index; no match passes `-1`. Reset is index `5`. The current zoom is always a table value and adjacent values differ by at least 0.01, so the original `1e-6` comparison and reversed array copy are replaced by index increments; all indexes are compared in all three directions. Passing indexes into the Pruv entries avoids the rs/llvm `f64` restriction LG-26. The Rust host uses `u8` for bytes and `usize` for array indexing. The five verdict functions take only the interface types `bool` and `i64`.

One Rust host model handles the cached stored value, browser calls, page apply and notify counts, and save scheduling and flush on change. Python encodes the original bytes of the input file and the stored version and zoom JSON values as harness input. For each case Node prepares a real file in a fresh directory and flushes after one action. Output has the form `factor|applies|notifies|saved|browser`; `saved` is 1 when the file text changed after flush, and `browser` is the comma-joined list of call arguments.

`run.py` checks the whole 104-line desktop file and the whole 9-line shared file by line count, first line and SHA-256 prefix. Desktop import 5 gets a `.ts` extension and import 7 is routed to a call-recording stub; all other original bytes are kept. Node strips the type-only imports and reads and writes files through the real `node:fs`. The judge checks that the window-button fit record equals the page apply record and that the notify channel is `lair:ui-zoom`.

There are no known intentional, bug-caused or accidental behaviour differences. The compared scope is the explicit flush before the timer fires plus normal file I/O.

## Running

Run from the repository root with Node 26.4 and the Pruv Rust compiler.

```sh
python3 bench/l3/uizoom/run.py --only cases
python3 bench/l3/uizoom/run.py --only mutants
python3 bench/l3/uizoom/run.py --only mutants --no-verify --mutants 0:4
python3 bench/l3/uizoom/run.py --only perf --rounds 11 --cells S,M
```

By default the Lair source is read with `git show ea9c703a:<file>` from a local Lair repository; without one, `lair-copy/` is used. `--lair-copy DIR` selects a copy. Output goes to `work/`.

Default cases are 1,209 combinations of 31 stored initial values and 39 actions, plus 5,000 seeded random cases. Rust and Pruv are each compared with the Node result on rs/rust and rs/llvm; mutants run on rs/rust. S is a smoke measurement of 1,024 `zoom_step_index` calls, M folds the step, change and browser-consumed verdicts over 100,000 generated states. Lane order alternates every round; median time, allocation count and checksum are recorded. LMAPJE-P1, LMAPKR-P1 and LMAPLG-P1 are the reference rows for small entries and bool arguments; LMAPIW-P1 and LMAPKF-C1 do not apply.
