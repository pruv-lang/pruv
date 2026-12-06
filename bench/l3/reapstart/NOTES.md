# QR notes

Base: af782b74ebb42d5a562cfac6eaf8f2a6ac724d58. Delegations: none (this is the worker).

## Step 0 redesign

- Regex captures and JavaScript trim become exact literal and digit byte walks, with ECMAScript whitespace recognized at either edge.
- UTF-16 offsets become borrowed UTF-8 byte ranges. The stat parser skips the separator after the last parenthesis before counting spaces.
- JSON parsing and BOM removal stay with the host. Hold properties feed the clean, numeric-code and error-presence decisions in the exit handler.
- Object spread becomes a typed result-file policy. The host serializes the fields in source order, borrows the unchanged tail and supplies the clock.
- Callback errors become an explicit query-failure flag.
- Promise, clock, polling and signal operations become a typed ladder plan selected from host observations.
- Contracts pin decisions over supplied facts. Text decisions retain reachable failure branches.

## Scope and differences

No known output differences in the judged domain. The oracle covers the empty
stat token, nonnumeric stat tokens, JS trim characters, huge decimal strings,
malformed hold JSON, and non-string but present hold errors. The stat slice skips
one scalar after the closing parenthesis. If that scalar is supplementary, the
UTF-16 slice retains its low surrogate in field zero. Field 19 starts after 19
ASCII spaces and therefore has the same bytes and presence either way.

The ladder rows describe the plan at observation boundaries, with the Windows
initial observation taken after closing stdin. Actual early wakeups, taskkill,
signal delivery and stream draining belong to the host. The pinned exit callback
is exercised to observe the three hold decisions. Result-file policy covers the
optional localization field and write gate. Node verifies the original
serialization order and null defaults. The 1 MiB tail stays borrowed.

The span contracts cover result bounds, missing representations and positive
boundary witnesses. The stat contract also pins the token delimiters and the
absence of spaces inside a result. General field-index completeness and the
entire Unicode trim/regex equivalence are checked by the oracle.

## Verification

- Cases: 1,669 each on rs/rust and rs/llvm, with zero unexplained differences
  against the pinned Node oracle for both Pruv and hand Rust.
- Mutants: 4/4 killed. Rejecting negative unbound values failed 20 cases;
  reversing the platform digit check failed 232 cases. Inverting the localization
  condition and shortening the reap wait were rejected by verification.
- RUST_SHAPE_RESET §8 status: six entries, hand Rust/Pruv shape aligned,
  differential and mutation checks passed, performance measured as smoke only.

## Smoke, local macOS ARM64

The copy contains no PC Linux lane script. Tests and smoke ran in the copy on
macOS. The rs/llvm link used the shared helper with matching LLVM 23 ThinLTO.
`time -l` hit a sandbox-denied sysctl, so the macOS runner collected one
child's `ru_maxrss` per invocation. The table contains medians over seven
alternating rounds. Time measures the inner loop and RSS measures each process.

| Backend | Cell | Hand ms | Pruv ms | Time ratio | Hand KiB | Pruv KiB | RSS ratio |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| rs/rust | stat-M | 13.2079 | 13.1389 | 0.994773x | 1632 | 1632 | 1.000000x |
| rs/rust | body-L | 9.1368 | 9.1919 | 1.006024x | 2624 | 2624 | 1.000000x |
| rs/rust | reap-tiny | 20.9966 | 11.1943 | 0.533150x | 1584 | 1584 | 1.000000x |
| rs/rust | ladder-tiny | 12.5144 | 12.5561 | 1.003333x | 1584 | 1584 | 1.000000x |
| rs/llvm | stat-M | 12.9680 | 18.8147 | 1.450857x | 1616 | 1616 | 1.000000x |
| rs/llvm | body-L | 9.2604 | 9.8630 | 1.065071x | 2640 | 2640 | 1.000000x |
| rs/llvm | reap-tiny | 20.5731 | 11.6965 | 0.568531x | 1600 | 1600 | 1.000000x |
| rs/llvm | ladder-tiny | 12.5957 | 12.8387 | 1.019296x | 1600 | 1600 | 1.000000x |

The stat fixture is 4,096 bytes and exercises the last-parenthesis selection
and a short field scan. Body-L measures optional-field selection with a
resident 1 MiB tail. The body policy has no tail byte loop.

## GAPS rows

Every row below is smoke only, owed to REMEAS-n. Slow rs/llvm cells stay
off the performance gate. There was no 1.5x cell in either run.

| QR row | Cell | Time | RSS | Existing row and observation |
| --- | --- | ---: | ---: | --- |
| QR-P1 | rs/rust body-L | 1.006024x | 1.000000x | LMAPJE-P1 tiny flag/record decision family, despite the large borrowed host input. |
| QR-P2 | rs/rust ladder-tiny | 1.003333x | 1.000000x | LMAPJE-P1 tiny flag/record decision family. |
| QR-P3 | rs/llvm stat-M | 1.450857x | 1.000000x | LMAPQF-P1 / LMAPHS-G1 byte-scan family. The split is specific to rs/llvm, with rs/rust at 0.994773x. The preliminary run showed 1.452253x time and 1.009804x RSS (1632/1648 KiB), with the RSS increase absent on rerun (LMAPQA-P3 page-scale RSS). |
| QR-P4 | rs/llvm body-L | 1.065071x | 1.000000x | LMAPJE-P1 flag input and record return family. |
| QR-P5 | rs/llvm ladder-tiny | 1.019296x | 1.000000x | LMAPJE-P1 / LMAPJP-P2 tiny entry family. |
| QR-P6 | rs/rust stat-M, preliminary only | 1.017934x | 1.009901x | LMAPEE-P1 / LMAPQA-P3 run variation and page-scale RSS (1616/1632 KiB). The final run was 0.994773x time and 1.000000x RSS. |

No shared GAPS file was edited. No temporary copies outside this bench were
created.
