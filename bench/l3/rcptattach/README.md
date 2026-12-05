# Receipt attachment decisions

Three pieces from Lair commit `85998d42`, `src/backend/receipt-dispatch.ts` lines 5–26.

| Lair | Pruv | Decision |
|---|---|---|
| `receiptHasLegacyNullAttachmentSha` | `legacy_null_sha` | The first decisive entry determines the result. A null SHA succeeds and a nullish entry fails. |
| `findDispatchAttachment` | `find_attachment` | First matching batch, spec, or pending attachment, in that order. |
| `dispatchAttachmentSource` | `source` | A present batch wins even when empty. Duplicate IDs keep their first position and last value. With no batch, use a nonempty spec or fall back to pending. |

The host parses JSON, flattens the batch, and retains the attachment objects. For legacy input, `parse_ok` records JSON parsing success and `is_array` records whether the payload has an attachments array. A JSON `null` payload has `parse_ok = true` and `is_array = false`, yielding the caught-error result. Entry kinds are 1 for an exactly null `sha256`, 2 for a nullish entry, and 0 for other entries, including missing SHA. JSON cannot produce an undefined array entry. The same kind 2 represents its property-access failure at the kernel boundary.

IDs use UTF-8 and exact equality, with no normalization. Results are packed pairs of source code and zero-based index. Code 0 indexes the flattened batch, 1 indexes spec, and 2 indexes pending. An empty find result represents absence. Each ID vector and each scalar attachment count must be below one billion. The host uses an empty ID vector for an absent collection.

## Run

```sh
python3 bench/l3/rcptattach/run.py
python3 bench/l3/rcptattach/run.py --only cases --lair-copy DIR
python3 bench/l3/rcptattach/run.py --only mutants
python3 bench/l3/rcptattach/run.py --only perf --rounds 5
```

Use a Node version with TypeScript type stripping, Rust, and the repo's `pruvc-rs` and LLVM link tools. Set `PRUVC_RS` or `PRUV_CLANG` to select an installed tool. The runner reads the pinned Lair source with `git show` by default. With `--lair-copy DIR`, it reads `DIR/src/backend/receipt-dispatch.ts`. It checks each copied line at its original line number and writes the exact function bodies with their signatures to `work/lair.mts`. The judge imports that cut, so the Lair module's imports never load. All generated artifacts go in the ignored `work/` directory. Use `--only judge` for Node alone or `--only hand` for Node and hand Rust.

Fixtures exercise malformed and non-object payloads, both orders of null SHA and null entries, missing and null queued attachment lists, empty batch precedence, repeated IDs within and across groups, UTF-8 equality, and seeded random cases. There are no known differences within the port's input domain. The pinned Lair functions serve as the only oracle.

## Shape and proof

Hand Rust was written first in `hand/receipt_dispatch.rs`. `root.pruv` contains all three kernels.

| Path | Types and ownership | Loops, allocations and copies |
|---|---|---|
| Legacy | Flags and borrowed integer slice | One forward scan with early exits, zero allocations. |
| Find | Borrowed string vectors and `str`, owned integer vector result | One scan per source visited, borrowed element reads, one two-word allocation on a hit. |
| Source fallback | Scalar lengths, owned integer vector result | One forward loop, result reserved once. |
| Source batch | Borrowed string vector, local `HashMap<String, i64>`, owned integer order vector | One forward loop, borrowed element and map lookups, owned key copied only on first appearance. The order vector reserves space for two words per batch entry. Duplicates replace one word in place. |

Find and legacy contracts specify their complete results. Source contracts specify the complete fallback, empty-batch, and singleton results. For larger batches they prove the packed shape, source codes, valid indices, and inclusion of the final batch entry. The Node judge checks the entire first-position/last-value ordering. The proof uses a quantified lookup bound to justify replacing the existing slot without an extra runtime branch.

| Row | Area | Current scope and follow-up |
|---|---|---|
| LMAPDO-G1 / LMAPFU-P1 | Owned map keys and LLVM map cost | Both versions own map keys and copy once per distinct ID. Borrowed-key insertion could avoid those copies. The smoke run does not isolate key-copy and native table costs. |
| LMAPDO-V1 | Map slot facts | The local lookup invariant proves replacement bounds. The contract for arbitrary batches does not prove complete first-position/last-value ordering. A wrong-slot mutant passes verification and is caught by Node. |
| LMAPEK-P1 | `Vec<String>` entry cost | Each vector has a length bound for LG-LLVM-DEBT-3. The generated Rust entry still scans element lengths. The smoke timing includes entry overhead. |
| LMAPEH-P1 | `i64` loop counter (legacy cell) | The generated Rust loop uses an `i64` counter where hand uses `usize`. Cited from reading the generated code; not isolated by measurement. |
| LMAPEN-P1 | rs/llvm entry with `Vec<String>` and `str` params (find cell) | Cited with the LGLLVM6-V1 family and the LMAPBZ-P1 pick loop; the LLVM code was not broken down. The rs/llvm source cell cites LMAPFT-P1 / LMAPFU-P1 / LGMAPL2-M1. |

## Local results

Smoke, PC Linux (WSL on a loaded machine). Both rs/rust and rs/llvm verified and built. Hand Rust and Pruv each matched all 5,415 Node results on both back ends. Of six mutants, five were rejected by verification and one was killed by the judge. The runner used `--lair-copy` there.

Smoke cells interleave hand and Pruv and time the complete call and result drop. Input preparation is outside the timed span. Values are Pruv / hand. Counted numbers are owed to a quiet remeasure.

| Cell | rs/rust, 15 rounds | rs/rust, 31 rounds | rs/llvm, 15 rounds | rs/llvm, 31 rounds |
|---|---:|---:|---:|---:|
| Source L, 100,000 IDs and 25,000 distinct IDs | 0.899 | 1.008 | 1.707 | 1.753 |
| Find M, 10,000 IDs, miss | 1.584 | 1.422 | 2.522 | 2.503 |
| Legacy M, 10,000 nondecisive entries | 1.292 | 1.490 | 1.494 | 1.493 |

The rs/llvm cells stay off the gate. Allocation counts and peak RSS were not measured.

## Perf (PC Linux, REMEAS-2, K=5)

Measured 2026-12-05 on tree 9b1fc918, `run.py --only perf` 5 times with 15 rounds per run. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | source L (100000) | 1.030 (1.012-1.039) | over hand in every run |
| rs/rust | find_attachment M (10000, miss) | 0.997 (0.972-1.002) | noise band (under median) |
| rs/rust | legacy_null_sha M (10000) | 1.495 (1.007-1.499) | over hand in every run |
| rs/llvm | source L (100000) | 1.647 (1.567-1.683) | over hand in every run |
| rs/llvm | find_attachment M (10000, miss) | 2.060 (2.027-2.067) | over hand in every run |
| rs/llvm | legacy_null_sha M (10000) | 1.488 (1.482-1.493) | over hand in every run |
