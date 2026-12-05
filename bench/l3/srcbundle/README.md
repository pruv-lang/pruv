# LMAP-FO source bundle

Pure decisions from Lair commit 0441a2dc, src/backend/source-bundle.ts. The base
is Pruv 4486d7a6 (batch e60). The entry names and result codes follow the Step 0
design.

- hand/srcbundle.rs is the borrowed Rust reference.
- root.pruv and pruv.json provide the verified Pruv entries and manifest.
- judge.mjs executes unchanged TypeScript excerpts after checking the pinned
  source digest and the exact activity-limits line. It supplies fake documents,
  status, project, and wire helpers where required.
- harness.rs invokes the same fixtures against hand Rust and generated code.
- run.py runs the Node oracle, both verified back ends, mutation checks, and
  alternating hand/Pruv timing rounds.

Run from the repository root with Python 3, Node with stripTypeScriptTypes,
rustc, and clang. By default the runner uses pruvc-rs/target/release/pruvc from
this checkout (build it with cargo build --release in pruvc-rs). Set PRUVC_RS to
use another e60 or later compiler. PRUV_CLANG selects clang.

    python3 bench/l3/srcbundle/run.py
    python3 bench/l3/srcbundle/run.py --only mutants
    python3 bench/l3/srcbundle/run.py --only perf
    python3 bench/l3/srcbundle/run.py --lair-copy /path/to/pinned/lair/files

The optional Lair copy must contain src/backend/source-bundle.ts and
src/shared/session-run.ts from the pinned commit. By default the runner reads
both through git show and removes its temporary copy at exit. The budget oracle
checks both fractional formulas through 5,000,000 and at large integer samples.
Every public entry has boundary coverage. Variable-length decisions also have
seeded random inputs, and the state codes and flags have exhaustive fixtures.

## Host boundary

The host handles document I/O, status collection, preparation deadlines,
cancellation, exceptions, project read kicks, localized strings, and rendering.
It builds the evidence keys and parses cited and unknown evidence numbers.
Versions and the ref become a single truthiness flag for request status.
Project health codes follow the union order: ok, unread, needs-reread, changed,
original-missing. The host kicks a project re-read for result codes 1, 7, and 8.

The host provides flat head/chunk lengths, ordered source groups, and exclusive
end indices. Pass a timed-out front-fill source as an empty range so it still
counts toward the equal-share divisor, and remove it from the bundle afterward.
The host owns text compose and recalculates its length after each trim action.
Omission, mode and location text change as chunks are removed. Pass truthiness
flags for reasons and keys, and apply the host's Unicode trim to the query.

Count raw text in UTF-16 units for detail budgeting. Use the UTF-8 byte index
from raw_cut to slice display text and the byte index from first_line_end to
pick the summary title. Use the fallback title when that index is zero. An
unset detail bit leaves existing activity detail items alone.

| Known difference | Oracle and host rule |
| --- | --- |
| KD-1 | A cut at UTF-16 unit 500 can split a surrogate pair in Lair. The spec judge counts whole Unicode scalars and cuts before the pair. The detail budget still uses min(raw UTF-16 units, 500). |

## Proof and shape

LMAPDO-V1 limits the numbering proof. The map lookup model supplies no value
relationship to the corresponding insertion. The contract proves a nonzero
number per requested key. The Node oracle checks reuse, last duplicate wins,
zero prior numbers, evidence maxima, and repeated new keys.

Hand Rust borrows map keys. Pruv must copy a key into each insertion
(LMAPDO-G1), with a small string-copy helper for the borrowed element
(LMAPFA-G1). This cell would use LG-BORROW-F. The loops, map, and result vector
follow the same decision structure.

## Verification and loaded smoke

The default run passed 4,343 fixtures on each back end with zero unexplained
differences and 12 KD-1 cases judged by the spec. Each back end killed five
mutants. The verifier rejected four, and the Node oracle caught the
known-number reuse mutant in 236 cases.

| Cell (smoke, loaded) | rs/rust / hand | rs/llvm / hand |
| --- | ---: | ---: |
| front_fill L, 1,000 × 100 chunks, ten calls per round | 0.971× | 0.928× |
| fit_detail M, 1,000,000 calls per round | 1.353× | 1.225× |
| number_sources L, 100,000 requested String keys | 1.384× | 2.318× |

The LLVM numbering cell repeated at 2.560×. An earlier loaded run moved from
1.851× to 1.257× on repeat (LMAPEE-P1). On a separate seven-round diagnostic
repeat, the standard LLVM entry took 8.790 ms and the entry built with
requires checks omitted took 8.691 ms. Entry checks account for little of the
difference on these inputs.

An allocation probe of one numbering call after warm-up recorded 32 allocation
or reallocation requests and 8.65 MB of requested capacity for hand Rust,
100,032 and 13.44 MB for rs/rust, and 100,031 and 25.76 MB for rs/llvm.
The roughly 100,000 extra requests correspond to owned keys (LMAPDO-G1).
On a diagnostic Rust comparison using owned keys in both implementations,
Pruv was 1.047× hand. The LLVM IR has a 40-byte slot containing the hash,
owned key and value, and doubles the bucket capacity for linear probing.
It grows by allocating a zeroed table and moving entries. This accounts for
the larger allocation volume in the LLVM map path (LMAPDJ-M1 family after
LG-MAP-L2). LGMAPL2-M1 accounts for the separate 24-byte map header.

A later full run on Linux x86_64 (20 threads) also passed, with the same case,
KD-1 and mutant counts. Its smoke ratios were higher:

| Cell (smoke, loaded, Linux) | rs/rust / hand | rs/llvm / hand |
| --- | ---: | ---: |
| front_fill L | 1.348× | 1.300× |
| fit_detail M | 1.357× | 1.179× |
| number_sources L | 1.885× (repeat 1.861×) | 1.621× (repeat 2.058×) |

Both numbering cells are off the performance gate (LMAPDO-G1; the LLVM cell also
carries the map costs above). Every cell that exceeded 1.0× on either machine is
smoke only, owed to REMEAS-n: front_fill, fit_detail and number_sources on both
back ends. The cause of the Linux front_fill ratio was not investigated. No
counted timing was taken. The case and mutation comparisons use standard verified entries with
runtime requirements enabled.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | front_fill | 1.377 (1.329-1.477) | over hand in every run |
| rs/rust | fit_detail | 1.394 (1.382-1.403) | over hand in every run |
| rs/rust | number_sources | 1.912 (1.520-1.948) | over hand in every run |
| rs/llvm | front_fill | 1.456 (1.404-1.529) | over hand in every run |
| rs/llvm | fit_detail | 0.992 (0.958-1.020) | noise band (under median) |
| rs/llvm | number_sources | 2.152 (1.956-2.185) | over hand in every run |
