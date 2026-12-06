# LMAP-QP notes

Base af782b74ebb42d5a562cfac6eaf8f2a6ac724d58. Delegations: none (this is the worker).

## Step 0 redesign

- Count UTF-16 units at UTF-8 start bytes. Keep scalar boundaries when clipping names.
- Decode unknown objects into borrowed text and field facts. Keep account enumeration order and account-ID checks on the host.
- Use enums for verdicts and engine membership, and flags for optional properties.
- Replace wire exceptions with a limit verdict. Keep asynchronous filesystem work on the host.
- Keep reachable validation. Contracts pin scalar decisions and scan bounds.
- Scan borrowed lines instead of split/join allocation. Build paths from a host-normalized root. Return ordered summary indices.

## Known differences and scope

| ID | Input | Spec judge |
| --- | --- | --- |
| KD-1 | Lair can truncate a surrogate pair at UTF-16 unit 200. | Keep the longest scalar-aligned prefix of that result. The Node judge discards a dangling high surrogate only, including for the no-frontmatter display fallback. |

Engine flags, optional fields, and metadata decisions have exact scalar contracts.
Folder, ID and hash acceptance are pinned by byte predicates. Summary contracts
prove range, eligibility, ascending order and completeness. Frontmatter's
name selection and byte-for-byte output are judged by cases. The proof checks
scan bounds, the display length cap and the unclipped key length for short
no-frontmatter input. Path construction has length contracts and case-judged text.
Pruv `Vec<SummaryRow>` follows LMAPKW-G1. Its rs/llvm host binding consumes a
borrow of a typed `PruvOwned<SummaryRow>`; hand Rust takes a slice.

## Verification

- 759 Node oracle cases per backend, zero unexplained differences on rs/rust and rs/llvm.
- Four mutants killed. Folder punctuation, the account cap and the metadata cap
  are rejected by verification. First-name-wins is killed by 16 cases.
- Ran on Mac with `PRUVC_RS` set to the installed release compiler and Homebrew
  clang 23. The PC lane script writes outside this worktree, so it was skipped
  under the copy-only instruction. The supplied TS copy has no separate Git
  metadata. The judge validates source anchors in that copy.
- Removed the bench-local scratch builds, proof caches, and diagnostic IR after verification.
- Mac `time -l` hit a sandbox restriction reading `kern.clockrate`.
  A fresh Python process measured the RSS of each Rust child via `getrusage`.
  Linux runs use `/usr/bin/time -v`.

## Smoke, loaded Mac, five rounds

Time is median ns/call. RSS is peak KiB across the five child processes. Both
ratios are Pruv divided by hand. Measurements use `llvm_lto.bench_link_args`
for rs/llvm and alternate the lane order each round.

| Backend | Cell | Hand ns | Pruv ns | Time ratio | Hand RSS | Pruv RSS | RSS ratio |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| rs/rust | folder-tiny | 5.736 | 2.796 | 0.487447x | 1632 | 1648 | 1.009804x |
| rs/rust | copy-tiny | 50.281 | 33.693 | 0.670082x | 1632 | 1648 | 1.009804x |
| rs/rust | record-M | 45.167 | 21.125 | 0.467713x | 1888 | 1904 | 1.008475x |
| rs/rust | front-M | 1377.408 | 1280.231 | 0.929450x | 1664 | 1680 | 1.009615x |
| rs/rust | front-L | 22517.227 | 21855.273 | 0.970602x | 1840 | 1856 | 1.008696x |
| rs/rust | summary-L | 5926.947 | 6042.500 | 1.019496x | 2016 | 2048 | 1.015873x |
| rs/llvm | folder-tiny | 5.843 | 2.816 | 0.481960x | 1616 | 1648 | 1.019802x |
| rs/llvm | copy-tiny | 50.750 | 25.482 | 0.502103x | 1616 | 1664 | 1.029703x |
| rs/llvm | record-M | 45.337 | 19.217 | 0.423857x | 1872 | 1904 | 1.017094x |
| rs/llvm | front-M | 1344.236 | 1373.171 | 1.021525x | 1664 | 1696 | 1.019231x |
| rs/llvm | front-L | 23215.560 | 22993.333 | 0.990428x | 1840 | 1872 | 1.017391x |
| rs/llvm | summary-L | 6223.887 | 24432.220 | 3.925557x | 2016 | 2032 | 1.007937x |

### GAPS rows

Each row is smoke only, owed to REMEAS-12. RSS deltas are one to three
16 KiB pages; process RSS includes executable and runtime startup pages.

| ID | Cell | Metric | Pruv/hand | Existing GAPS row |
| --- | --- | --- | ---: | --- |
| QP-P1 | rs/rust folder-tiny | RSS | 1.009804x | LMAPQA-P3 |
| QP-P2 | rs/rust copy-tiny | RSS | 1.009804x | LMAPQA-P3 |
| QP-P3 | rs/rust record-M | RSS | 1.008475x | LMAPQA-P3 |
| QP-P4 | rs/rust front-M | RSS | 1.009615x | LMAPQA-P3 |
| QP-P5 | rs/rust front-L | RSS | 1.008696x | LMAPQA-P3 |
| QP-P6 | rs/rust summary-L | time | 1.019496x | LMAPEE-P1 |
| QP-P7 | rs/rust summary-L | RSS | 1.015873x | LMAPQA-P3 |
| QP-P8 | rs/llvm folder-tiny | RSS | 1.019802x | LMAPQA-P3 |
| QP-P9 | rs/llvm copy-tiny | RSS | 1.029703x | LMAPQA-P3 |
| QP-P10 | rs/llvm record-M | RSS | 1.017094x | LMAPQA-P3 |
| QP-P11 | rs/llvm front-M | time | 1.021525x | LMAPDV-P1 / LMAPEE-P1 |
| QP-P12 | rs/llvm front-M | RSS | 1.019231x | LMAPQA-P3 |
| QP-P13 | rs/llvm front-L | RSS | 1.017391x | LMAPQA-P3 |
| QP-P14 | rs/llvm summary-L | time | 3.925557x | LMAPKW-P1 / LMAPFB-P1 / LMAPJP-P1 |
| QP-P15 | rs/llvm summary-L | RSS | 1.007937x | LMAPQA-P3 |

The rs/llvm summary cell stays off-gate. Its typed entry performs 20,000
`pruv_check_bool` calls before the 10,000-row filter. A diagnostic build
removed only those two per-row calls from the generated IR and ran the
known-valid fixture with the same link path. Across nine alternating
trials the median fell from 22,394 ns to 6,077 ns per call, close to the
hand baseline. The normal build retains the typed checks and vector pushes.
The small front-M and rs/rust summary-L time deltas need a quiet remeasure.

## RUST_SHAPE_RESET §8 status

LMAP-QP customskills covers record and copy validation, frontmatter, project
path text and ordered summaries on both backends. Mac smoke recorded; Linux
remeasurement and rs/llvm summary binding cost remain open.
