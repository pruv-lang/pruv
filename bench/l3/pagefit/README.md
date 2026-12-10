# LMAP-HY / LMAP-YB: paging AI results under a size budget

Pure decisions ported from Lair commit `dc75b4738` into hand Rust (`hand/pagefit.rs`) and Pruv (`root.pruv`) in the
same Rust shape: enums for kinds and verdicts, a record or payload enum for page ranges, `Option` for "no next page".

| Lair source | Entries |
| --- | --- |
| `src/renderer/screen-ai-result.ts:41-54` | `cut_end`, `shown`, `shown_tail`, `shown_reason` |
| `screen-ai-result.ts:90-113` | `page_offset -> Option<usize>`, `paged_data -> Paged` |
| `src/desktop/transfer/coordinator.ts:55-69`, `src/shared/app-action-wire.ts:92`, `src/backend/requests/ai-result.ts:5` | constant fns |
| `coordinator.ts:72-87`, `ai-result.ts:47-62` | `safe_offset`, `fit_page -> FitPage` |
| `coordinator.ts:89-148` | `fits_inline`, `default_path_kept`, `folder_paths_kept`, `preview_keep -> Keep`, `preview_side`, `preview_continue` |
| `coordinator.ts:163-199` | `peer_check -> Peer` (`kind: Option<Kind>`), `error_code -> TransferError`, `progress_action -> Progress` |

`end` is exclusive and `next: None` means no further page. `Paged::Null` is where Lair returns `null`.
Rust would write `Option<Page>` there; that result is refused on llvm when the record has an `Option<usize>` field
(GAPS LMAPPLAN138-G1), so both sides use the payload enum. `fill_count` follows the `fillLists` loop for a single list.

The host keeps JSON serialisation and byte sizes, object building (including dropping `theme` / `themeNames` and
clearing thumbnails), IPC, connection lookup, timers and `messageOf`. Sizes are the host's non-negative byte counts
(`u64`). `progress_action` takes timestamps within +/-1e15 ms.

## Structure (hand vs Pruv)

Same 7 types, and the same 32 functions in the same order with the same visibility (`run.py` checks the functions);
0 shape differences.

## Text units and known differences

Lengths are UTF-16 unit counts, computed from UTF-8 bytes (continuation byte 0, four-byte lead 2, otherwise 1).
U+E000 marks a cut and U+E001 marks a removed prefix.

| Row | Difference from Lair | Judged against |
| --- | --- | --- |
| KD-1 | A JS slice can keep half a surrogate pair; the port drops the whole character. Lone surrogates in inputs stay host-side. | Lair output with the lone surrogate removed |
| KD-2 | JS `trim()` also removes Unicode spaces; the port trims bytes 9-13 and 32. | ASCII-only trim, then compare |
| Domain | `shown_tail` takes `max >= 2` (`slice(-0)` in JS returns the whole string). | excluded from cases |

Contracts pin ASCII cut positions, lengths and mark bytes. For arbitrary UTF-8 a copy is only guaranteed when
`2 * len(text) <= max` (LG-24 family); the Node judge checks exact mixed UTF-8 output.

## Run

```sh
python3 bench/l3/pagefit/run.py
python3 bench/l3/pagefit/run.py --lair-copy DIR --seed 2026 --random 200
python3 bench/l3/pagefit/run.py --perf --rounds 9
```

`--lair-copy` is a folder holding the four pinned source files at their original relative paths. `PRUVC_RS` selects a
prebuilt compiler. The Node judge runs the SHA-256 pinned Lair lines on boundary, fixed odd-input and seeded random
cases, compared with hand Rust and Pruv on rs/rust and rs/llvm; seven mutants must be rejected by the verifier or
fail a case on each back end.

## Perf

Numbers measured before the Rust-shape re-port (REMEAS-6, REMEAS-10 on main 2e90513a, `Vec<i64>` packets) do not
apply to this code. Smoke numbers for this shape:

PC Linux, 2026-12-10, compiler of main a6de6f3, 15 rounds, WSL 1-min load 12.6 at start (loaded). Ratio = Pruv / hand.
Allocations per call and peak heap are equal in every cell (0 / 128 B; `shown L` 1 / 1 MiB).

| cell | rs/rust | rs/llvm |
|---|---|---|
| paged_data L | 1.003 | 1.472 |
| fit_page L | 0.686 | 0.691 |
| shown L | 0.986 | 0.994 |
| fits_inline M | 0.940 | 1.042 |

Cells over 1.0x have GAPS rows LMAPYB-P1..P3.
