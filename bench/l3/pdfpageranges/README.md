# LMAP-AHC PDF page ranges

This ports `rangeText` from `src/documents/pdf.ts:72–81` at Lair
`bdec96293d22c7dbe69f647d5186e995d2643cc8`. The full blob SHA-256 is
`3b2b67d2cfceff9d174044b0e1ad46ff4a7cb2bb48d73bf98c29ea7dd7744984`.
The judge checks that hash before extracting or executing the TypeScript
declaration in either source mode.

The caller supplies the page sequence. PDF.js enumeration, page selection,
OCR and image processing, note construction, progress, and localization all
stay with the PDF reader. `numberRanges` supplies the separate localized
payload in the original call sites.

## Contract and structure

Pages are positive JavaScript safe integers in `1..=2^53−1`. The port
borrows a slice of `i64` and returns a single owned UTF-8 `String`. Both
implementations use `usize` indices and extend a run only across an exact
successor in encounter order. The separator precedes every run after the
first. The start, optional tilde and end, and the `쪽` suffix append directly
to the result. Duplicates and decreases start new runs.

Hand Rust uses `std::fmt::Write` and `i64`'s standard `Display`. R-6e-28
lowers the verified Rust append to a decimal conversion in a 20-byte
stack buffer followed by `push_str`. LLVM calls `pruv_i64_text` into its
20-byte stack buffer and copies those bytes into the builder. These
formatting paths differ even though each writes one decimal endpoint
directly to the existing result and uses no intermediate heap string.

A page value occupies at most 16 decimal bytes. Assign the separator's two
bytes to the following run. A singleton contributes at most 21 bytes
including its three-byte suffix. A run of at least two pages contributes at
most 38 bytes including the separator, tilde and suffix, which fits the
42-byte allowance of two pages. The loop invariants bound the accumulated
output by 21 times the number of pages already consumed. A maximum input
length of 52,357,696,560 keeps `21 * len(pages)` 16 bytes below Pruv's
`2^40` String length cap. The decimal append's conservative `len(out) + 20`
proof also fits at each site. The result is empty exactly when the input
is empty.

The builder starts empty and grows as needed. There is no per-run String
or list allocation. The scan needs O(n + output bytes) time, amortized
O(output bytes) output storage and constant additional state. A long
contiguous range uses the same small output buffer as a short one with
endpoints of the same widths.

The portable cores have the same run walk. Public entry checks add a
domain scan before the generated bodies. SPEC §7, “Run-time `requires`
and modes” and R-6rq-1 evaluate the quantified page contract over the
slice. The mandatory collection length check is separately described in
§6b, “Run time” and §7, “Length bound at host boundaries”. The hand
function receives already-domain-checked input and has neither prepass.
To reproduce, compile `root.pruv` with the default verified settings and
inspect the public `range_text` entry and LLVM `pruv_abi_range_text__typed`.
The fixture with a single long run isolates the prepass from the run scan.
This structural difference blocks performance smoke.

The LLVM Rust binding returns `PruvText`, the owned String descriptor
from R-6p-13. The harness reads its UTF-8 through `&str`, as it does with
the Rust results. This boundary handling copies no page input or output
bytes.

The LLVM body retains catalog length checks at the append sites (R-6e-28,
R-6g8-2 and R-6d-2). At each decimal append it compares the current length
to `2^40 − 20`. Its emitted growth blocks call `pruv_node_realloc_v1` only
when the result does not fit the current capacity. The eight-byte floor
and doubling match Rust at the judged sizes. LLVM also clamps doubling
to `2^40`.

## Judge and smoke

Run from the Pruv root with the release compiler in
`pruvc-rs/target/release/pruvc` or set `PRUVC_RS` to the release binary.

```sh
LAIR_REPO=/path/to/lair python3 bench/l3/pdfpageranges/run.py
python3 bench/l3/pdfpageranges/run.py --lair-copy /path/to/pinned/pdf.ts
```

`--lair-copy` also accepts a Lair source root. The default seed is
`0x0a4c4781`. The judge compares complete UTF-8 results from the extracted
JavaScript, independent Rust, verified Pruv/Rust and verified Pruv/LLVM.
It covers 20,000 generated cases and 17 fixed cases including smoke
fixtures. The named mutations omit the last endpoint, merge across a
missing successor, and omit a singleton's suffix.

On PC Linux (WSL2, x86_64), both backends matched all 20,017 cases and the
oracle killed all three mutations on each backend. The Rust run used the
Git oracle and the LLVM run used `--lair-copy`. LLVM linked with clang 23
ThinLTO. No smoke measurements were taken because of the structural
differences above.

`--artifacts /path/to/new-dir` keeps the emitted Rust and LLVM for structure
review. After structural parity, `--bench 5 --shape-reviewed` selects the
smoke workload with all three lanes in alternating order. The matrix varies
the number of runs and their lengths separately. It decodes the same
fixture before measurement and consumes every output byte. Each sample
reports latency, allocations per call, peak algorithm heap and process max
RSS. Timing is gated on a successful full-output judge.
