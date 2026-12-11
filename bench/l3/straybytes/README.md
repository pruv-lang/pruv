# LMAP-AIQ: bytes occupied by non-theme entries

The oracle is Lair `a72d4253d93aaa32c1b320870041bf4ed9f6e91c`,
`src/desktop/theme/store.ts:224`. The judge verifies the complete source blob
against SHA-256 `f594759e0d341f66b06bd4fd101872acb840b01b3e3572f3fb2b2ee55ad1af65`
in Git and `--lair-copy` modes before extracting its final reduction.

## Boundary and shape

- Borrow the existing sequence as `&[i64]`. The signed width represents the
  exact JS integer domain and leaves the nonnegative requirement explicit.
- Sum once with the native slice iterator. Return one `i64`. The empty sum is
  zero. Every prefix is between zero and the whole sum, so all intermediate
  additions are exact in JS and fit in Rust. The reduction has linear cost
  and constant auxiliary space, with no allocation or input copy.
- The host enumerates names, excludes theme IDs, calls the size provider,
  materializes the sizes and caches the result. The later other-theme loop
  and store reads are outside the cut. No filesystem reads enter the piece.
- The Pruv contract names the exact mathematical sum, its range and its
  empty case. The input generator spends a remaining budget, so the core
  needs no input-validation pass.

## Judge

Run `python3 bench/l3/straybytes/run.py [--lair-copy PATH] [--show-entries]`
with the release compiler. Seed 27601 generates 20,000 valid slices. Fifteen
fixed rows cover empty, zeros, repeated sizes, singletons, the last element,
values above 2^32, the exact maximum safe sum, long sparse and dense slices,
and cached nonzero, zero and empty results. The pinned cache expression is
driven with a counting synthetic size provider, comparing each result and
the order and number of reads across a miss and a hit.

The harness compares complete scalar outputs and compiles the ignored-last,
counting and 32-bit accumulation mutants. The two generated lanes use the
same inputs whenever the exact entry compiles. The standalone borrowed
length probe isolates the native entry guard from the iterator body.

## PC Linux release result

Hand Rust matched all 20,015 cases. Ignoring the last element differed on
10,996 cases (first nonzero singleton), counting on 19,399 (first zero
singleton), and 32-bit accumulation on 14,427 (first above-u32 case).

The optimized hand body has an empty exit, a four-element SSE2 loop and a
scalar tail. It has no independent bounds or checked-addition branch.
Rust and LLVM both reject the bare iterator expression at `root.pruv:8:16`
with `type/unknown_method` on `array.iter` (LMAPAIQ-G1, SPEC R-6q-4).
The contract aggregate in SPEC §6 is proof-only. The independent length
probe verifies on both backends and emits a public 2^40-element length
branch under `--trust-callers` (LMAPAIQ-G2, same mechanism as LMAPAHA-G1).
The exact reduction and its proof remain blocked on both backends, so
the shape gate withholds timing and measured memory.
