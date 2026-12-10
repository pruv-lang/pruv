# Step 0: redesign list

- JS number byte counts become `u64`; counts and indexes become `usize`.
- String states and localization keys become enums.
- Objects and optional fields become structs and `Option`.
- reduce/filter/some become iteration over a borrowed list that ends early where possible.
- Map/Set and cloned key lists stay on the host; key positions are chosen in input order.
- Date.now and async sleep belong to the host; the core decides whether to wait.
- Electron callbacks, file exceptions and name/path/size string assembly belong to the host.
- UTF-16 string indexing is outside this decision scope.
- The list-missing check cleans up orphaned retired keys, so it is kept as an `Option`.

## Behavior classification

- Intent. While in progress, reserve the larger of received bytes and the known total. A finished entry adds only received bytes. A value exactly equal to the byte limit is allowed, and a start is refused when 20 other in-progress or done files already exist.
- Intent. An in-progress entry keeps the list alive. Display lines keep input order and an in-progress entry adds a trailing notice.
- No bug or accidental behavior of the original was chosen to be changed.
- JS decision inputs (bytes and sums) are below 2^53. Operating limits are 100/200 MiB. The Rust sum saturates at the u64 maximum.
- Pruv base commit is 8e35e063. Lair source is 5f14b25b.
- Re-pin (LMAP-AAI, 2026-12-10): Pruv base commit is e0185868 (plus LMAP-AAH). Lair source is dc75b4738.

## Language and verification gaps

| Proposed ID | Backend | Unported scope and reproduction | Rust-only cases |
|---|---|---|---:|
| LMAPQY-G1 | rs/rust, rs/llvm | `Entry.total: Option<u64>` in `request_bytes` is rejected with `parse/small_int_unsupported` (P11, LMAPQL-G1 family). | 172 |
| LMAPQY-G2 | rs/rust, rs/llvm | `[State]` in `file_count_refused` and `any_running` is rejected with `type/type_argument`, a public `Vec<State>` argument with `type/entry_signature` (LMAPQM-G1 family). | 176 + 157 |
| LMAPQY-G3 | rs/rust, rs/llvm | `Option<Vec<State>>` in `droppable_lists` and `retire_keys` is rejected with `type/foreign_owned_type`, a `Vec<usize>` result with `parse/small_int_unsupported` (LMAPLA-G1, LMAPQL-G7 family). The per-key retire/drop verdicts are ported. | 152 + 152 |

Run on PC Linux through `linuxrun.sh` (worked from the main session; the worker's own sandbox could not start it). Per backend, 1,181 Rust reference cases and 372 Pruv cases, 0 differences, 0 known differences. The Pruv contract caught all 14 mutants at the rs/rust proof stage. The list operations excluded add up to 809 cases.

RUST_SHAPE_RESET §8 line: QY agentdl - hand Rust implements the whole scope; both Pruv backends verify the scalar verdicts; the list operations remain in G1-G3.

## Perf smoke · PC Linux

Time is the round median, alloc count the Rust allocator counter median, heap the maximum extra live heap during a round, RSS the process peak. Each column is a Pruv/hand ratio.

| cell | backend | time | alloc | heap | RSS | status |
|---|---|---|---|---|---|---|
| request_bytes L (1M) | rs/rust, rs/llvm | - | - | - | - | unported G1 |
| droppable_lists L (100k) | rs/rust, rs/llvm | - | - | - | - | unported G3 |
| over_limit tiny | rs/rust | 0.998x | 1.000x (0/0) | 1.000x (0/0) | 1.000x | |
| over_limit tiny | rs/llvm | 0.993x | 1.000x (0/0) | 1.000x (0/0) | 1.000x | |
| file_count_refused M (1,024) | rs/rust, rs/llvm | - | - | - | - | unported G2 |

No measured cell is over 1.0x. `over_limit` is the tiny entry to compare with LMAPJE-P1 and LMAPJP-P1 in REMEAS. The hand-only reference times (for the future port): request_bytes L 7.8 ms, droppable_lists L 1.2 ms, file_count_refused M 0.23 ms.

## Re-port (REPORT-2, 2026-12-08): LMAPQY-G1

`request_bytes` is ported with `Entry { state, received: u64, total: Option<u64> }` (R-6p-23) on both back ends, the hand Rust shape. The harness gives rs/llvm the record Vec as `PruvOwned<pruv_elements::Entry>` (`--cfg pruv_llvm`). Cases on the Mac: 1,181 hand, 544 port, 637 hand-only (G2/G3: `C A D R`), 0 unexplained, per back end. Mutants 17/17 (3 new: `progress_received_only`, `done_zero`, `closed_counts`).

Perf smoke, PC Linux WSL, --release, hand/Pruv alternating K=5, 7 rounds each: `request_bytes` L (1M) rs/rust 1.104x time, rs/llvm 1.071x; allocs 0/0, heap 0/0. RSS 1.94x is the harness (the Pruv lane holds the hand entries and their converted copy). G2 / G3 stay open (`Vec<State>` entry params still `type/entry_signature`).

## Re-pin to dc75b4738 in Rust shape (LMAP-AAI, 2026-12-10)

| ID | State | Rust-only cases |
|---|---|---:|
| LMAPQY-G1 | closed (REPORT-2) | 0 |
| LMAPQY-G2 | closed: `Vec<State>` entry accepted on both back ends (main 7e6fc6ef); `file_count_refused` and `any_running` ported | 0 |
| LMAPQY-G3 | open, workaround: `Option<Vec<State>>` record field is still refused, so `List` holds `present` + `states` | 0 |

Every operation is ported: 1,181 generated + 133 fixed cases per back end on the Mac, 0 unexplained differences, 1 by spec (the byte sum saturates at the u64 maximum). Mutants 22/22. Structure check: 0 differences over 14 functions and 5 types.

Perf smoke, PC Linux WSL, main e0185868 + LMAP-AAH/AAI, hand/Pruv alternating K=5, 7 rounds. Ratios are Pruv/hand.

| cell | backend | time | allocs | peak heap | RSS | gap row |
|---|---|---|---|---|---|---|
| request_bytes L (1M) | rs/rust | 1.166x | 0/0 | 0/0 | 1.000x | LMAPAAI-P1 |
| droppable_lists L (100k) | rs/rust | 1.647x | 1.000x (150) | 1.000x | 1.000x | LMAPAAI-P2 |
| over_limit tiny | rs/rust | 1.000x (1.0004) | 0/0 | 0/0 | 1.000x | LMAPAAI-P3 |
| file_count_refused M (1,024) | rs/rust | 1.026x | 0/0 | 0/0 | 1.000x | LMAPAAI-P4 |
| request_bytes L (1M) | rs/llvm | 1.256x | 0/0 | 0/0 | 1.000x | LMAPAAI-P5 |
| droppable_lists L (100k) | rs/llvm | 33.07x | 6668.7x (150 → 1,000,310) | 10.05x | 1.637x | LMAPAAI-P6 |
| over_limit tiny | rs/llvm | 1.001x (1.0005) | 0/0 | 0/0 | 1.000x | LMAPAAI-P7 |
| file_count_refused M (1,024) | rs/llvm | 1.658x | 0 → 1,000 | 0 → 8,192 B | 1.000x | LMAPAAI-P8 |

Causes of the cells over 1.5x (read from generated code, not profiled): the rs/rust wrapper walks every list once more to check the element lengths (P2); the rs/llvm bindings copy each `Vec<State>` into a new Vec, per call (P8) and per list element (P6). The RSS 1.94x of REPORT-2 is gone: each perf lane now builds only its own input.
