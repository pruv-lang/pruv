# WorkScan engine rules

This is a port of the selected rules in Lair commit `8bd72631`, in
`src/backend/migrate/work-scan-engines.ts`. The hand implementation lives in
`hand/workscan.rs`. The Pruv package is `root.pruv` and `pruv.json`.
`judge.mjs` asserts the copied source lines against the pinned file before
stripping TypeScript types and executing the fragments in a VM. It supplies
small fakes for the surrounding host code and creates seeded boundary and
random cases. `harness.rs` runs both implementations through the same
line protocol. `run.py` builds the backends, compares each lane with the
Lair oracle, and runs the mutation and performance checks.

## Running

From the repository root, with Node 22.15 or newer, Python, Rust, and Clang
available:

```sh
python3 bench/l3/workscan/run.py
# on a machine without a Lair checkout: --lair-copy DIR (DIR holds the pinned source file)
```

Without `--lair-copy`, the runner reads the pinned file via `git show` from
`LAIR_REPO` or `~/Projects/lair`. Set `PRUVC_RS` to an existing compiler
or let the runner build it offline in a temporary directory under this port.
Set `CLANG` if the supplied LLVM IR needs a newer Clang.
Use `--hand-only` to run just the hand/oracle comparisons, `--backend` to
select a backend, or `--seed` and `--random` to vary the cases.
`--only mutants` skips the performance pass. `--only perf --bench ROUNDS`
compares the baseline before timing the four performance cells. The runner
alternates the lanes each round and prints median times and paired ratios.
No Mac timing results are recorded here.

## Host contract

- File I/O, budgets, cancellation, scheduling, RPC, header reads, thread-ID
  validation, ISO conversion and parsing, and URL decoding belong to the host.
  The server filter receives an exact boolean for `ephemeral === true`.
  Missing or non-string thread IDs and working directories become empty strings.
  Missing originators and Claude entrypoints have explicit presence flags.
  Codex source kind is 0 for undefined, 1 for strings, and 2 for other values.
- Aggregation columns have equal lengths. Presence and boolean columns use
  `0` and `1`. Row results are flat six-word records
  `(first_input_index, count, lair, human, has_last, last_ms)` in first-seen
  order. The sample fallback uses index `-1`. A missing time is encoded as
  `(0, 0)` in the final two words. A grouped sample can emit `(1, 0)`,
  while the Codex and Opencode flushes omit the zero timestamp.
- Times are host-supplied order-preserving i64 keys. Integral columns pass
  through. Nonnegative fractional columns use IEEE 754 bit patterns for all
  values in the column, with either signed zero mapped to zero.
- `keep_newest(times, ids, count, mtime, id)` mutates two equal-length
  slices and returns the new count. Their length is the capacity and
  `0 <= count <= capacity`. The live prefix `[0, count)` holds newest-first
  times and their opaque i64 IDs. Existing ties precede new items. A
  zero-capacity call returns zero. A full slice drops an item whose time is
  at or below the final live time. The return count is
  `min(count + 1, capacity)`. Insertion into an empty live prefix with
  spare capacity writes the new pair at index zero.
- The rollout reader supplies the first line from its 16 KiB read.
  The head-field caller supplies valid UTF-8 and one of the literal keys
  `id`, `cwd`, `originator`, or `source`.
- Apportionment accepts totals through 2^30 and at most 2^20 weights, each at
  most 2^20, with a positive sum and all values nonnegative. Empty weights
  and out-of-domain input produce an empty vector. For grouped sampling the
  covered host domain also keeps both apportionments within these guards.

## Source behavior and differences

Lair rounds each non-final share and caps it at the unallocated remainder.
The port uses exact integer arithmetic in the guarded domain. Lair's
zero-sum cases can produce NaN or give the entire total to the final
element. The judge accounts for the empty guarded result explicitly.
The two sample apportionments are independent. The Lair count is capped by
the group count and any excess stays unallocated.

The header patterns are unanchored. A regex candidate can begin inside
otherwise malformed text, and the first matching quoted token's JSON
failure ends the search. Whitespace is significant around the colons in
`head_field` and `is_session_meta`. The source-object pattern recognizes
the ASCII subset of JavaScript whitespace. Lone UTF-16 surrogates from
JavaScript's JSON parser become U+FFFD when returned through the UTF-8 host.
The judge recognizes only the explicitly computed normalized result for
each known difference.

## Structure and verification

The comparison counts algorithmic differences in loop order, ownership,
and heap allocation sites. Backend representation checks and ABI bindings
are compiler-generated.

| Area | Hand Rust and generated Rust bodies | Differences |
| --- | --- | ---: |
| Newest list | Capacity and tail guards, stable backwards shift in paired slices, no allocation | 0 |
| Apportionment | Guard and sum walk, one result reserve, rounded shares and final remainder | 0 |
| Aggregation | Borrowed string keys, parallel vectors, first-seen row assembly, two sampling apportionments | 0 |
| Header parsing | Byte walks, first-match decode, borrowed UTF-8 runs, one owned output builder | 0 |
| Constants and filters | Scalar comparisons and borrowed prefix checks | 0 |

The default oracle run has 904 cases per lane, including a zero-capacity
list and full-list insertions with tied, older and newer times. The judge
passes the capacity to Lair and compares its list against the returned live
prefix. Both backends passed with 0 unexplained differences for seeds 1 and
42 with the default random count. Each run detected all seven mutations,
two by proof and five by oracle, including the unstable-tie mutation.

The contracts prove the newest-list count and first insertion, as well as
the constants, predicates, apportionment guards and singleton result, and
row layout and empty-input records. The header contracts cover short
inputs and a concrete positive case for each of `is_session_meta`,
`source_is_object`, and `head_field`.

Not proved: the exact rows of a non-empty aggregation. `map_get` gives no fact
about stored values (LMAPDO-V1), so the loop keeps a run-time index guard,
mirrored in hand, that returns an empty vector. The `tally_rows` and
`opencode_rows` contracts therefore pin only the empty input and the row
width; their values are covered by the oracle run alone.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 0.7-0.9 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | add_sampled-M | 0.968 (0.955-0.991) | at or under hand |
| rs/rust | tally_rows-L | 0.979 (0.971-0.984) | at or under hand |
| rs/rust | head_field-M | 0.927 (0.920-0.935) | at or under hand |
| rs/rust | share_out-M | 1.002 (0.994-1.016) | noise band (over median) |
| rs/llvm | add_sampled-M | 0.540 (0.535-0.548) | at or under hand |
| rs/llvm | tally_rows-L | 0.646 (0.631-0.649) | at or under hand |
| rs/llvm | head_field-M | 0.881 (0.874-0.886) | at or under hand |
| rs/llvm | share_out-M | 1.151 (1.147-1.157) | over hand in every run |
