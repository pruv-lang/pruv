# Lair text-around core

This benchmark ports the byte and line arithmetic of Lair
`src/documents/preview.ts` at commit `dc75b4738` (lines 101-220) to hand Rust
and Pruv. The cores use the same records, branches, loops, and borrowed byte
slices. Offsets, lengths, counts and line numbers are `usize`, bytes are `u8`,
and an offset that may not exist is `Option<usize>`. Only the request's `line`,
`before` and `after` stay `i64`, because Lair accepts negative values there and
clamps them. The cores allocate no buffers.

## Step 0 mapping

| Lair source artefact | Port or host replacement |
| --- | --- |
| Line 101 and lines 120–122, 131–133, block size and range defaults | `read_block`, the three default functions, and `around_range`. The `TextAroundRequest` fields line / before / after / maxBytes become `i64`, two `Option<i64>` and an `Option<usize>` |
| Lines 136–144, scan initialization | `Scan` (the four offsets not found yet are `None`) and `new_scan` |
| Lines 149–164, block LF search, state updates, and cursor advance | `scan_block(Scan, block) -> Scan` scans one nonempty borrowed byte slice |
| Lines 168–174, total lines and target correction | `around_totals -> Totals { total_lines, window: Option<Window> }`; `None` is the past-end failure, which still reports `total_lines` |
| Lines 176–187, 195, 205, byte budgets and truncation conditions | `split_budget` computes lengths and independent cut flags |
| Lines 194–209, before and after buffer cuts | Host supplies slices and the preceding byte. `cut_before` and `cut_after` yield slice boundaries |
| Lines 103–113, UTF-8 suffix handling | `whole_len` yields a length when the host has truncated the target |
| Line 212, LF count in the retained prefix | `count_lf` |
| Lines 213–218, concatenation, decode and result numbers | Host decodes the selected bytes. `window_lines` computes the reported line span |
| File open, stat, reads, SHA-256, source-version validation and close | Host I/O and source policy |
| `decodeBytes`, `docxPreview`, `sheetWindow` | Host encoding and document-format policy |

The host reads up to `read_block()` bytes at a time, stops scanning on a zero
read, and passes the scanned file size to `around_totals`. When a window exists
it constructs views using the offsets and budgets. It trims the before and after
views only when their respective flags are set. A truncated before view
requires the byte at `target_start - before_len - 1`. The host applies
`whole_len` only to a truncated target, counts LFs in the retained before view,
and passes the decoded text and combined byte length to `window_lines`.
Folding CRLF preserves LF count and whether the decoded text ends in LF.
The host assembles the result and owns any buffers needed for decoding.

## Contracts

- `around_range` specifies the exact range, defaults and clamps for bounded
  integer requests. The bound is 2^40 for input magnitudes and file size.
- `new_scan` initializes the state. `scan_block` preserves the state invariant
  and specifies the exact LF increment, offset advance and last byte. The
  invariant ties each present offset to its line count, orders them, and bounds
  them by the last line start. A trailing LF ties that start to the scanned
  length. `scan_block` takes the state by value and returns it: on the LLVM
  back end an `inout` entry record with an `Option` field is refused
  (`codegen/unsupported_type`, gap LMAPPLAN196-G1). The hand Rust has the same
  signature although `&mut Scan` would be the usual form. A public entry with a
  `ref` struct parameter is rejected (`type/borrow_signature`), so
  `around_totals` takes the record by value too.
- `around_totals` specifies when a window exists and every field of it,
  including the last-line correction, and proves
  `start_offset <= target_start <= target_end <= end <= size`.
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
python3 bench/l3/docaround/run.py --only perf --rounds 9
python3 bench/l3/docaround/run.py --only cases --hand-only
```

`LAIR_REPO` names the Lair checkout the runner reads the pinned Git object from.
`--lair-copy TREE` uses the supplied `TREE/src/documents/preview.ts` instead.
No Lair source is stored here: the runner and the Node judge cut lines 101-220
by number, check their sha256, and the judge executes that `textAround` with
in-memory I/O and injected host functions. Every run also checks that the hand
Rust and `root.pruv` have the same functions, types and loop counts. Cases
include tiny and production block sizes, invalid and multibyte UTF-8, fixed
boundary inputs and seeded random cases. Direct byte-buffer cases check `whole`
and both edge cuts. Mutants must be rejected by the verifier or produce a judge
difference. Perf is a smoke run: a 1 MiB scan, a small budget split and a short
UTF-8 boundary check, hand and Pruv alternating, with allocation count, peak
heap growth and max RSS per cell.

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
