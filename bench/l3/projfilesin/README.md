# Project files input readers

This benchmark ports the shape checks in Lair commit
`8bd726318597f67d989e4899e36a423cdec03a51`. The pinned sources are
`src/backend/inputs/project-files.ts`, `inputs/common.ts` and
`requests/common.ts` under `src/backend`, and `src/backend/replace-limits.ts`.
The checked surface is acceptance and the presence of four optional fields.
The host reads unknown values, maps request kinds and replace modes to integers,
reads boolean values, constructs return objects, and handles the common rejection.

- `hand/projfilesin.rs` is the hand Rust implementation. `root.pruv` and
  `pruv.json` are the matching Pruv implementation and package manifest.
  `lower_hex`, `digit`, `id_byte`, `id_ok`, `sha256_ok`, `width`, and
  `utf16_fits` reuse the logic from `../viewinput`. The Rust copy uses native
  byte and index types, and the Pruv byte predicates have explicit contracts.
- Reader verdicts use `-1` for rejection and bits 1, 2, 4, and 8 for
  `include`, `exclude`, `budgetMs`, and `restoreOp`. List-dir and locate
  share a shape. Apply combines the replace head and the flat target checks.
  Target count includes array holes, which reach the target loop as invalid
  items. Match count includes array holes, which are represented in the flat
  match vectors by a valid empty placeholder to preserve the array length.
  The host can stop emitting match entries at the first over-budget target.
  Flat length guards protect each read in both implementations.
- `judge.mjs` asserts the copied TypeScript source lines against the supplied
  Lair snapshot, strips the types with Node, and evaluates the pinned readers.
  Its Valibot predicate adapter supports the pinned schemas. Setting
  `PROJFILESIN_VALIBOT` additionally cross-checks every fixture with Valibot.
  `harness.rs` sends the same lowered inputs to hand Rust and generated code.
  `run.py` creates fixtures and runs comparison, mutation, and timing lanes.

## Run

Use Node 26, Python 3, rustc, pruvc-rs, and a clang suitable for the LLVM backend.
With a Lair checkout on this Mac, `run.py` extracts the pinned files
automatically. With a snapshot, pass the directory containing the four source
paths at the pinned commit. Set `PRUVC_RS` or `PRUV_CLANG` for nondefault tools.

```sh
python3 bench/l3/projfilesin/run.py --lair-copy /path/to/pinned-lair
python3 bench/l3/projfilesin/run.py --only cases --hand-only --lair-copy /path/to/pinned-lair
```

The Mac run used Valibot 1.5.0 from Lair's installed dependencies and clang
from `/opt/homebrew/opt/llvm@22/bin/clang`. All 1,667 fixtures agreed on both
`rs/rust` and `rs/llvm`, including comparison with hand Rust. Fixtures cover
each reader shape, text and array boundaries, NUL, every ECMA-262 trim character,
non-members, malformed values, flat ABI length guards, and seeded random inputs.
All six mutants were killed. The verifier killed the ASCII-space glob, empty
read path, lower budget bound, and uppercase SHA mutants. The Node judge killed
the lower total-match cap and skipped last exists item mutants.

A PC Linux run of the same files also had zero unexplained differences over
1,667 cases on both `rs/rust` and `rs/llvm`, for hand Rust and Pruv, and killed
all six mutants (four by the verifier, two by the Node judge). The Valibot
cross-check was not run on the PC.

The default run created a Lair snapshot under the benchmark's temporary
`.run-*` directory at `lair/` and removed it with the rest of the run directory.
No Lair files were copied into `/tmp`.

## KD rows

The spec judge asserts these expected behaviors independently of the pinned
readers. They also agree with the Valibot cross-check.

| Fixture | Behavior | Classification |
| --- | --- | --- |
| Exists holes | A length-20 sparse array with one valid present item is accepted. A present `undefined` fails. | Intent, documented use of `every` |
| Match holes | A sparse matches array consumes budget and its holes pass through `map`. | JS array semantics |
| Target holes | A sparse targets array yields an invalid item during iteration and is rejected. | JS array semantics |
| Array objects | An array with named properties can satisfy the target or match object schema. | Intent, Valibot object semantics |
| Write NUL | Write-text accepts NUL in its payload. | Intent, write-text length-only schema |
| Bad budget | A value below 1000 drops the budget field and the search is accepted. | Intent, optional budget |

## Gaps

| Reference | Effect on this port |
| --- | --- |
| LMAPKO-G1 | Hand Rust uses `u8` bytes and `usize` positions. Pruv uses `i64` for byte reads and string contract positions and for `vec_get` positions. Integer slice reads in the replace loop use `usize`, with an explicit conversion from the bounded running total for match positions. |
| LMAPEZ-C1 | Flat vector lengths and bounds are checked at runtime in both implementations. Entry contracts avoid element string-length checks. |
| LMAPGS-E1 / LMAPKF-C1 | Contracts pin ASCII text cutoffs, NUL rejection, and scalar and structural cases. Exact non-ASCII UTF-16 length, the full trim-character walk, field-mask composition for arbitrary globs, and validation of all present entries and the running match count across targets remain unproved as functional postconditions. The Node judge exercises these cases. |
| LMAPIZ-P1 / LMAPGC-P1 / LMAPEK-P1 | Pruv's generated `Vec<String>` entry checks can add a scan over the string vectors, where hand Rust accepts slices. The medium replace cell includes this cost. |
| LMAPJE-P1 / LMAPKR-P1 | The tiny scripts verdict exposes cross-object call and inlining costs. |

## Smoke, PC Linux

The ratios below divide Pruv time by hand Rust time over three rounds on PC
Linux. This is a smoke check only, with a quiet remeasurement still owed
(REMEAS-n). There is no performance gate. All rounds were under 1.5x.

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| `text_ok` L, 1 MiB write-text payload | 1.016 / 1.051 / 1.001 | 0.993 / 0.980 / 1.011 |
| Replace targets M, 128 targets and 2,048 matches | 0.759 / 1.221 / 1.221 | 1.247 / 0.930 / 0.850 |
| Scripts verdict tiny | 0.966 / 0.945 / 1.071 | 1.071 / 1.247 / 1.129 |
