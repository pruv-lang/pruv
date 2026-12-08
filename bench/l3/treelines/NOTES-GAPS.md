# Step 0: redesign list

- UTF-16 indexing -> walk the UTF-8 bytes, count UTF-16 units, cut at a scalar boundary.
- JSON records and string ids -> the host resolves ids once and passes `Option<usize>` parents and a struct slice.
- String role Sets -> compare directly against constant functions; line choice is an enum.
- Dynamic attributes and name sources -> the host reads them as typed facts and passes them in.
- Exceptions, Promise, CDP -> the host collects the inspection results.
- Defensive rechecks -> the parent-forest contract guarantees termination; the walk stops at an already marked ancestor.
- Slice copies -> return a borrowed prefix of the host-normalized text.
- String ref keys -> compare as struct keys; string serialization is host work.

Intent: hide protected fields and their ancestors' names, and choose lines per role.
KD-1 removes a lone high surrogate left by UTF-16 clipping.
KD-2: the host rejects cyclic input on which the ancestor check might not terminate.

Pruv base: 8e35e06393a75a7fe4c5f09850926059c90ede56.

## Results

Run on PC Linux through `linuxrun.sh` (worked from the main session; the worker's own sandbox could not start it). Hand Rust 2,189 cases, rs/rust and rs/llvm 1,141 each, 0 unexplained differences. Protected field 519, line choice 585, role 37 on both backends. Hand-only: ancestor marking 519, selected root 518, forest contract 2, ref key 9. KD 60 = 58 UTF-16 clips + 2 cycles.

Mutants 11/11 killed: `no_static_dedup` and `early_clip` by the Node comparison, the other 9 by the verifier.

## Proposed gap rows

| Row | Status |
|---|---|
| LMAPQX-G1 | `contains_field` 519 and `under_protected` 518 cases are hand-only. Records with `Option<usize>` parent were kept. `Option<usize>` is P11 (LMAPQN-G1/LMAPQO-G1); the LLVM record-Vec boundary is LMAPQL-G1/LMAPKW-G1. `contains_field` L is off-gate on both backends. |
| LMAPQX-G2 | The 9 `nodeKey` cases are hand-only. The ref key keeps borrowed frame/session strings and an optional frame record. Borrowed records and nested Option at the entry are the LMAPQU-G1..G4/LMAPQL-G2 family. |
| LMAPQX-V1 | No verifier fact derives the next char boundary from a UTF-8 leading byte, so `clip_name` keeps a boundary check. The proof pins prefix, byte bound, whole short input and hiding. The maximal prefix at 120 UTF-16 units is confirmed by Node spec cases. LMAPHA-G1/LMAPKF-C1 family. |
| LMAPQX-M1 | C-runtime allocations on rs/llvm may not reach the Rust global allocator counter. alloc/heap are Rust-instrumented; RSS is the process peak. LMAPJD-M1 family. |
| LMAPQX-P1..P3 | Measured on Linux, see the table: P1 `protected_nodes` L, P2 `line_choice` M, P3 role compare tiny. Largest: `protected_nodes` L rs/llvm 3.16x time, `line_choice` M rs/llvm 2.03x time; cause not isolated. |

## Perf smoke · PC Linux

Ratios are Pruv / hand Rust. Time is the round median; alloc/heap come from the Rust allocator counters; RSS is the process peak.

| cell | backend | time | alloc | peak heap | max RSS |
|---|---|---|---|---|---|
| protected_nodes L · 100,000 nodes | rs/rust | 1.163x | 1.000x | 1.000x | 1.214x |
| protected_nodes L · 100,000 nodes | rs/llvm | 3.165x | 1.000x | 1.000x | 1.214x |
| contains_field L · depth 100,000 | both | off-gate | off-gate | off-gate | off-gate |
| line_choice M · 2,000 lines | rs/rust | 1.099x | 1.000x | 1.000x | 1.000x |
| line_choice M · 2,000 lines | rs/llvm | 2.031x | 1.000x | 1.000x | 1.000x |
| role compare tiny | rs/rust | 1.058x | 1.000x | 1.000x | 1.000x |
| role compare tiny | rs/llvm | 1.104x | 1.000x | 1.000x | 1.000x |

Smoke max 3.165x (`protected_nodes` L rs/llvm time). Every cell above 1.0x is in GAPS.md (LMAPQX-P1..P3). The tiny role compare is the LMAPJE-P1 / LMAPJP-P1 call boundary.

RUST_SHAPE_RESET §8 line: QX treelines - protected verdict / line choice / role sets match on both backends; parent forest and ref key hand-only; PC Linux smoke measured, rs/llvm over 1.0x.

## Re-port (REPORT-2, 2026-12-08): LMAPQX-G1, GAPFIX7-A

`contains_field` and `under_protected` are ported with `Topology { parent: Option<usize> }` (R-6p-23). Cases on the Mac: hand 2,189, rs/rust and rs/llvm 2,180 each (only the 9 ref-key cases stay hand-only), 0 differences. Mutants 15/15 (4 new: `mark_nothing`, `stop_at_parent`, `under_inverted`, `under_no_walk`). The proof-only `below` bound in the `while let` walk is GAPS row REPORT2-G1.

Perf smoke, PC Linux WSL, --release, hand/Pruv alternating, 7 rounds, changed cell only:

| cell | backend | time | alloc | peak heap | max RSS |
|---|---|---|---|---|---|
| contains_field L · depth 100,000 | rs/rust | 1.041x | 1.000x | 1.000x | 1.500x |
| contains_field L · depth 100,000 | rs/llvm | 1.319x | 1.000x | 1.000x | 1.500x |

The RSS ratio is the harness: the Pruv lane holds the hand input and its converted copy before timing; the timed call allocates the same as hand.
