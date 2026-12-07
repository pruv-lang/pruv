## Step 0 redesign

- `validOp` unknown object and dispatch switch → host operation enum and typed per-operation predicates.
- `str` and `count` JavaScript type and integer checks → host shape facts and UTF-16 lengths, with non-empty and range decisions in the port.
- Read arrays and fetch header objects → scalar summary records with counts, maximum lengths and non-empty flags.
- Click selector versus coordinates and wait selector/URL/expression presence → optional scalar facts with independent range and exclusivity checks.
- Fetch method and clear-site-data kind lists → host membership booleans.
- `fitResult` JSON serialization and `OpFailure` → host serialization plus a size-cap verdict.
- `guard` JavaScript template interpolation → a single owned string with the floored deadline appended in decimal.
- `outcomeOf` success record and thrown failures → a typed outcome enum with the ambiguous count payload and a host URL pick.

## Intent, bugs, and incidental behavior

- Intent: preserve inclusive maxima, the special click index `-1`, wait timeout omission with zero rejected, wait exclusivity, and sent/error precedence.
- Bugs: none identified in the judged domain.
- Incidental behavior retained: irrelevant click fields are ignored for the selected form, absent arrays and empty arrays pass, and empty fill values, fetch bodies, and header values pass.
- Known differences: none in the judged domain. The host owns JSON serialization failures, URL selection, and JS values outside the stated deadline and element-count domains.
- Out of scope: webContents evaluation, leases, tickets, perform, timers, abort signals and i18n. These seven host categories have zero generated cases. The fit cases cover successful serialization and the resulting limit decision.

## Cases and gaps

Default seed 20261207 and 1024 random cases per group give 4,575 oracle cases: 1,338 operation decisions, 1,031 fit results, 1,164 outcomes, and 1,042 guards. Hand Rust runs all 4,575 in both lanes. Pruv runs all on rs/rust and 3,533 on rs/llvm. Both lanes had zero mismatches.

The rs/rust mutant run killed 11 of 11 variants, 10 by proof and the fixed-deadline variant by Node comparison.

| Proposed row | Scope | Text |
|---|---|---|
| LMAPRF-G1 | Both backends, P11 / GAPFIX-7, related to LMAPQL-G1 | `Option<usize>` is rejected as `parse/small_int_unsupported`. LLVM probes rejected `usize` enum payloads as `type/small_int_unsupported` and `u64` entry payloads as `codegen/small_int_unsupported`. The harness adapts optional lengths/counts and the outcome payload to i64 equivalents. The affected click, wait, fetch and outcome groups total 1,620 cases, with zero decisions unported. |
| LMAPRF-G2 | rs/llvm, LG-26 | An f64 entry parameter with an owned String result is rejected as `codegen/unsupported_type` (P18a). `guard_script` is unported on LLVM (1,042 cases); the other entries compile from the same source. |
| LMAPRF-G3 | Guard formatting contract, R-6e-28 | The verifier models decimal append length and digit class, with digit values opaque. The guard contract proves the literal prefix and suffix and the inclusive size range. The Node judge checks the complete text in 1,042 cases, including range endpoints, negative fractions and signed zero. |

The tiny formatting smoke follows LMAPJE-P1 and LMAPJP-P1. The harness counts allocations and peak live bytes. The Linux driver alternates lane order and records elapsed time and maximum RSS. Perf was not run on the Mac.
