# DER TLV port

Ports `readTlv`, `children`, `expectTag`, `oidString` and `intValue` from
`src/desktop/browser/import/firefox-nss.ts` at Lair commit `8bd72631`.
`hand/dertlv.rs` is the hand-written Rust and `root.pruv` the Pruv port. `judge.mjs`
checks the SHA-256 of the whole source file and asserts the named source lines, copies
only those lines to `target/oracle.ts` and runs them. `harness.rs` and `run.py` run
the structure check, the comparison, the mutants and the timings.

```sh
PRUVC_RS=/path/to/pruvc python3 -B bench/l3/dertlv/run.py --lair-copy /path/to/lair-copy
```

Needs Node 26, Rust and, for the LLVM back end, Clang. `--lair-copy` is a folder that
holds the pinned source at the path above. The default run verifies the proofs on both
back ends. `--runtime-only` is a diagnostic that skips verification; passing it says
nothing about the proofs. `--perf --rounds 7` times `children_plan L`, `oid_string M`
and `read_tlv M`, alternating hand / Pruv order, and prints checksums and median ratios.

## Shape

Both versions borrow one byte slice and return absolute child offsets (the TS returns
subarrays), bounded by the parent's end. `read_tlv` returns a copy record, `children`
fills one flat vector (four cells per item: tag, start, end, next) and `oid_string`
fills one `String`. A thrown `ImportFailure` becomes result code 1. Rust uses `u8` and
`usize` for bytes and indexes; the matching Pruv scalars are `i64`.

## Domain

Offsets must lie inside the buffer. The Pruv entries also bound the range length so the
builder capacity obligations prove:

- `children`: `end - start <= 549755813888` (2^39). An item takes at least two bytes
  and adds four cells, so the vector stays within 2^40.
- `oid_string`: `end - start <= 1073741824` (2^30). The length invariant is
  `44 + 25 * (i - start - 1)` bytes.

Longer ranges are outside the ported domain. Hand Rust has no such checks.

## Known differences

- **KD-1** An OID accumulator above `2^53-1` gives `Err(1)`. The limit also applies to
  a last part with no terminating byte; an unterminated part within the limit is dropped.
- **KD-2** An integer accumulator above `2^53-1` gives `-1`, which the original caller's
  accepted range `1..10000000` rejects.

Both are judged by a BigInt model.

## Not proved

Contracts pin the TLV boundaries (`start <= end <= len`, `next == end`), the short and
`0x81` length forms, the first child and short `int_value` inputs. The text of the OID
string is checked only by the Node judge.
