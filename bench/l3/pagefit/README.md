# LMAP-HY: paging AI results under a size budget

Pure arithmetic ported from Lair commit `8bd72631` into hand Rust (`hand/pagefit.rs`) and Pruv (`root.pruv`) with the
same functions, loops and allocation spots (`run.py` checks function order and visibility).

| Lair source | Entries |
| --- | --- |
| `src/renderer/screen-ai-result.ts:41-54` | `cut_end`, `shown`, `shown_tail`, `shown_reason` |
| `screen-ai-result.ts:90-113` | `page_offset`, `paged_data` -> `[status, start, end, next]` |
| `src/desktop/transfer/coordinator.ts:49-63`, `src/shared/app-action-wire.ts:92`, `src/backend/requests/ai-result.ts:5` | constant fns |
| `coordinator.ts:66-81`, `ai-result.ts:47-62` | `safe_offset`, `fit_page` -> `[slim, start, end, next]` |
| `coordinator.ts:89-137` | `fits_inline`, `default_path_kept`, `folder_paths_kept`, `preview_keep`, `preview_side`, `preview_continue` |
| `coordinator.ts:152-188` | `peer_check` (0 ok, 1 offline, 2 outdated, 3 denied), `error_code` (0-5), `progress_action` |

`end` is exclusive and `next = -1` means no further page. `paged_data` status 1 is where Lair returns `null`.
`progress_action` returns -1 (ignore), 0 (send now), -2 (queue only) or the timer delay in ms.
`fill_count` follows the `fillLists` loop for a single list.

The host keeps JSON serialisation and byte sizes, object building, IPC, connection lookup, timers and `messageOf`.
Sizes are the host's non-negative byte counts. The three budget loops use wrapping subtraction on both sides instead of
a per-element `requires`, which would scan the whole list on every call. `progress_action` takes timestamps within +/-1e15 ms.

## Text units and known differences

Lengths are UTF-16 unit counts, computed from UTF-8 bytes (continuation byte 0, four-byte lead 2, otherwise 1).
U+E000 marks a cut and U+E001 marks a removed prefix.

| Row | Difference from Lair | Judged against |
| --- | --- | --- |
| KD-1 | A JS slice can keep half a surrogate pair; the port drops the whole character. | Lair output with the lone surrogate removed |
| KD-2 | JS `trim()` also removes Unicode spaces; the port trims bytes 9-13 and 32. | ASCII-only trim, then compare |
| Domain | `shown_tail` takes `max >= 2` (`slice(-0)` in JS returns the whole string). | excluded from cases |

Contracts pin ASCII cut positions, lengths and mark bytes. For arbitrary UTF-8 a copy is only guaranteed when
`2 * len(text) <= max` (LG-24 family); the Node judge checks exact mixed UTF-8 output.

## Run

```sh
python3 bench/l3/pagefit/run.py
python3 bench/l3/pagefit/run.py --lair-copy DIR --seed 2026 --random 200
python3 bench/l3/pagefit/run.py --perf --rounds 3
```

`--lair-copy` is a folder holding the four pinned source files at their original relative paths. `PRUVC_RS` selects a
prebuilt compiler. The Node judge runs the SHA-256 pinned Lair lines on boundary and seeded random cases, compared
with hand Rust and Pruv on rs/rust and rs/llvm; three early-stop mutants must fail on each back end.

## Perf (PC Linux, REMEAS-6, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06, tree df12298f (main 901fe8c7 plus the lairimport harness line), `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 24.4-53.4 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | paged_data L | 0.988 (0.910-1.083) | noise band (under median) |
| rs/rust | fit_page L | 0.756 (0.694-0.973) | at or under hand |
| rs/rust | shown L | 0.992 (0.902-1.005) | noise band (under median) |
| rs/rust | fits_inline M | 0.947 (0.927-1.000) | at or under hand |
| rs/llvm | paged_data L | 0.994 (0.970-1.090) | noise band (under median) |
| rs/llvm | fit_page L | 0.718 (0.681-0.792) | at or under hand |
| rs/llvm | shown L | 1.002 (0.936-1.015) | noise band (over median) |
| rs/llvm | fits_inline M | 1.000 (0.929-1.000) | at or under hand |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 7.5-11.2 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | paged_data L | 1.000 (0.990-1.003) | noise band (under median) |
| rs/rust | fit_page L | 0.685 (0.666-0.714) | at or under hand |
| rs/rust | shown L | 0.999 (0.995-1.003) | noise band (under median) |
| rs/rust | fits_inline M | 1.000 (0.808-1.132) | noise band (under median) |
| rs/llvm | paged_data L | 0.991 (0.991-1.018) | noise band (under median) |
| rs/llvm | fit_page L | 0.697 (0.685-0.700) | at or under hand |
| rs/llvm | shown L | 1.008 (0.951-1.014) | noise band (over median) |
| rs/llvm | fits_inline M | 1.000 (0.960-1.042) | noise band (under median) |
