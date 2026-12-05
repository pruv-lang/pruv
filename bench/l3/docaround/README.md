# Lair text-around core

This benchmark ports the byte and line arithmetic of Lair
`src/documents/preview.ts` at commit `8bd72631` to hand Rust and Pruv.
The cores use the same records, branches, loops, and borrowed byte slices.
Indexes within a slice are `usize`, bytes are `u8`, and file offsets and line
numbers are `i64`. The cores allocate no buffers.

## Step 0 mapping

| Lair source artefact | Port or host replacement |
| --- | --- |
| Line 101 and lines 120–122, 131–133, block size and range defaults | `read_block`, the three default functions, and `around_range` |
| Lines 136–144, scan initialization | `Scan` and `new_scan` |
| Lines 149–164, block LF search, state updates, and cursor advance | `scan_block` scans one nonempty borrowed byte slice |
| Lines 168–174, total lines and target correction | `around_totals` |
| Lines 176–187, 195, 205, byte budgets and truncation conditions | `split_budget` computes lengths and independent cut flags |
| Lines 194–209, before and after buffer cuts | Host supplies slices and the preceding byte. `cut_before` and `cut_after` yield slice boundaries |
| Lines 103–113, UTF-8 suffix handling | `whole_len` yields a length when the host has truncated the target |
| Line 212, LF count in the retained prefix | `count_lf` |
| Lines 213–218, concatenation, decode and result numbers | Host decodes the selected bytes. `window_lines` computes the reported line span |
| File open, stat, reads, SHA-256, source-version validation and close | Host I/O and source policy |
| `decodeBytes`, `docxPreview`, `sheetWindow` | Host encoding and document-format policy |

The host reads up to `read_block()` bytes at a time, stops scanning on a zero
read, and passes the scanned file size to `around_totals`. On success it
constructs views using the offsets and budgets. It trims the before and after
views only when their respective flags are set. A truncated before view
requires the byte at `target_start - before_len - 1`. The host applies
`whole_len` only to a truncated target, counts LFs in the retained before view,
and passes the decoded text and combined byte length to `window_lines`.
Folding CRLF preserves LF count and whether the decoded text ends in LF.
The host assembles the result and owns any buffers needed for decoding.

## Contracts

- `around_range` specifies the exact range, defaults and clamps for bounded
  integer requests. The bound is 2^40 for input magnitudes and file size.
- `new_scan` initializes the state. `scan_block` preserves the scalar state
  invariant and specifies the exact LF increment, offset advance and last byte.
  The invariant ties set offsets to their corresponding line counts, orders
  them, and bounds them by the last line start. A trailing LF ties that start
  to the scanned length. R-6f-20 excludes sealed inout entry parameters
  (`type/entry_signature`), so both scan consumers use constant-time scalar
  entry checks mirrored in Rust. A public entry with a `ref` struct parameter
  is rejected (`type/borrow_signature`), so both totals cores take the scalar
  record by value. The LLVM harness adapts the distinct
  generated host records at its boundary.
- `around_totals` specifies the success and failure results, including the
  last-line correction. On success it proves
  `0 <= start_offset <= target_start <= target_end <= end <= size`.
- `split_budget` specifies each length and flag, total budget usage, and the
  validity of the preceding-byte read on a before cut.
- The cut contracts identify the first or last LF through the skipped bytes
  and the cut boundary. The final byte of a before view can be LF or non-LF
  when the returned index equals its length, since both produce that index.
  `whole_len` bounds the trim to three bytes, identifies the lead byte at a
  shortened boundary, drops exactly one byte when the buffer ends in a lead
  byte, and keeps the whole buffer when it ends in ASCII.
- `count_lf` and `window_lines` specify the exact count and displayed span
  with the proof-only `count` aggregate.

## Run

Use Python 3, Node with `stripTypeScriptTypes`, Rust, and the existing
verifying Pruv compiler. LLVM also needs a Clang suitable for the generated IR.
Set `PRUVC_RS` to an installed compiler binary and optionally `PRUV_CLANG`
to the desired Clang. Put the solver on PATH if the installation needs it.

```sh
python3 bench/l3/docaround/run.py --only cases
python3 bench/l3/docaround/run.py --only mutants
python3 bench/l3/docaround/run.py --only perf --rounds 7
python3 bench/l3/docaround/run.py --only cases --hand-only
```

`--lair-copy TREE` uses the supplied `TREE/src/documents/preview.ts`.
By default the runner reads the pinned Git object from the local Lair repo.
The Node judge checks each embedded line against the pinned copy and executes
the original `textAround` with in-memory I/O and injected host functions.
Fixtures include tiny and production block sizes, invalid and multibyte UTF-8,
and seeded random cases. Direct byte-buffer fixtures check `whole` and both
edge cuts. Mutants must be rejected by the verifier or produce a judge
difference. Perf reports median nanoseconds per call for a 1 MiB scan, a
small budget split, and a short UTF-8 boundary check, alternating hand and
Pruv inside every round. It is a smoke run.

## Judge scope and known differences

The core accepts integer requests. In this benchmark the host supplies
integers, with fractional inputs outside the judged range. The pinned
TypeScript floors `line` itself and can accept fractional before and after
values. Invalid requests outside the declared bounds are outside the judge.
The judge and harness use lossy UTF-8 with BOM removal. Production Lair can
also use BOM-selected UTF-16 or a CP949 fallback, which can change text and LF
counts. Open errors, source changes, real hashing and short-read handling
are host integration concerns. The judge exercises stable in-memory files and
compares result numbers, flags, and the exact retained bytes.
