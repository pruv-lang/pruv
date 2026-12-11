# LMAP-AGO: workspace news

`hand/workspacenews.rs` aggregates `&[WorkspaceNews]` into one value record.
It reads each record once and accumulates the two fields independently. It takes
O(n) time and O(1) auxiliary space, with no allocation or mutation of the input.
The host selects all records for Chats and records with nonempty workspace IDs
for Projects. Map construction, cache identity, localization and DOM work stay
with the renderer. The judge transports counts as text and decodes each input
into a vector of records before borrowing its slice.

The oracle is the unmodified `sumNews` at lines 340–343 and the three caller
statements at lines 364–366 of `src/renderer/projects.ts` at Lair commit
`351386e5da2f1772219758259002f02ea099e1b4`. Both judge modes check SHA-256
`a772474fcb74dd100d49d6f438e6326c2d33c64b2c8d0b8526f8e7c4d03570a1`
against the full file before extracting the source. The Git mode reads the
pinned blob directly. Copy mode reads the same relative path under the supplied
source tree.

The judged domain has at most 65,536 rows and each field is an integer in
`0..=137438953471`. Each prefix sum is at most
`65536 * (2^37 - 1) = 2^53 - 65536`, within JavaScript's exact integer range
and comfortably inside i64. These are judge limits. The hand core requires
nonnegative counts and each component's mathematical total to fit in i64.
Random fixtures use at most 64 rows. A fixed fixture reaches the judged bound.

## Run on the PC

From `bench/l3/workspacenews`, with Node 22.13+ and Rust available:

```sh
node judge.mjs --lair /path/to/lair
node judge.mjs --lair-copy /path/to/pinned-lair-source-tree
```

Each invocation checks 20,000 xorshift32 cases (seed `0x5a17c0de`) and nine fixed
maps, for 40,018 complete caller comparisons plus prefix and suffix comparisons.
The fixed maps cover empty, singleton, duplicate values under distinct keys,
permutation, orthogonal counts, asymmetric counts, records with both fields
nonzero, and totals above 32 bits. For each selection the judge checks
nonnegativity, the empty identity when applicable, and componentwise
concatenation. Both oracle modes passed on the staging Mac; copy mode also
passed on PC Linux with all three mutants killed on both callers.

The asymmetric fixture has full results Chats `(21,15)` and Projects `(8,13)`
in (working, attention) order. The judge compiles each mutation of the hand core
and requires a full-record mismatch on each caller.

| Mutant | Chats | Projects |
|---|---|---|
| Drop last row | (18,11) | (5,9) |
| Overwrite instead of add | (3,4) | (3,4) |
| Swap fields | (15,21) | (13,8) |

## LMAP-AGO-G1: native borrowed record slice

Release compiler probes at `6d573fe7877db97a2e315c211fea17a0dbb021ea`
rejected the record-slice signature before proof or code generation. Reproduce
from this folder with `PRUVC` set to the release compiler:

```sh
"$PRUVC" repro_record_slice.pruv --emit rs
"$PRUVC" repro_record_slice.pruv --emit ll
```

Both exit 1 with `type/type_argument` at the entry:
`crate::WorkspaceNews cannot be an array element`. The diagnostic fix text is
`arrays hold i64, u8, u16, bool, f64 or an Element type parameter`.
The probe isolates the signature. The aggregation and its contracts are in
`root.pruv`.

SPEC §2 describes the array parameter mapping and R-6q-2 enumerates the
supported slice loop element types. R-6q-7 adds iteration for plain record
`Vec<S>`. R-6p-8 exposes the Rust read entry for a vector as `&Vec<T>`,
and R-6p-14 and R-6p-21 cover native vector entry layouts for eligible records.
Those vector rules require a vector-backed input, whereas the required
`&[WorkspaceNews]` can borrow any contiguous record range. The core retains the
slice signature and both fieldwise, i64-valued quantified sums in its contract
(SPEC §6, `sum(k in lo..hi: e)`).

Both generated release lanes are blocked at type checking. The Pruv contract
and loop invariants remain unverified. No generated-lane comparisons, allocation
measurements or timing results are claimed.
