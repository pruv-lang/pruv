# ZIP end-of-central-directory scan (LMAP-AGQ)

This ports `findEocd` from Lair `src/desktop/browser/import/zip.ts:13–17` at
`8dd71329923844de248a3b5fe9bb167ccb9ba07f`. The complete source blob has SHA-256
`337164cd1dfe6bcae787d374ad83b92809cbf4d7e5dc473e4ef839631b0c03ef`. The judge checks
the raw bytes before extracting and running the pinned JavaScript. Git mode reads
the blob at that commit. Copy mode reads the same relative path from a snapshot.

The entry takes a borrowed byte slice and returns `Option<usize>`. For 22 bytes
or more, it scans backward from `len - 22` through
`max(0, len - 65_557)`, including both ends. A four-byte little-endian signature
is enough to return the position. The scan does at most 65,536 comparisons with
constant auxiliary space. No signature yields `None` and the JavaScript oracle
adapter maps exactly the `bad-file` exception to that result. The host owns the
original exception, directory and file-entry validation, and decompression.
The port keeps the four-byte read and early return within the scan.

## Correctness

Run with Python 3, Node.js, a release `pruvc-rs` compiler, Rust and Clang.

```sh
python3 bench/l3/importzipend/run.py --emit-dir /tmp/agq-emit
python3 bench/l3/importzipend/run.py --lair-copy /path/to/lair-snapshot --emit-dir /tmp/agq-emit
```

Git mode uses `LAIR_REPO` or `~/Projects/lair`. The compiler defaults to
`pruvc-rs/target/release/pruvc` and can be set with `PRUVC_RS`. The LLVM lane links
the generated Rust binding through `tests/llvm_lto.py:host_objects`. For a quick
build use `--backend rust --random 0 --no-mutants`.

The default seed is 20261211. The judge compares the entire `Option<usize>` on
18 fixed and 20,000 stratified cases, including short and exact-length inputs,
both window ends and adjacent positions, duplicate and swapped signatures, a
hit in an inconsistent record, and full-window misses. The test fixture format
contains a fill byte, patch records, and a tagged expected result. The Rust
harness reconstructs the bytes before the call.

The public proof checks short-input absence, returned-position bounds and
the returned signature. The pinned oracle comparison checks rightmost selection
and absence across the judged cases. It also requires these deliberately incorrect
builds to change their named fixed witnesses on both backends.

| Mutation | Required witness |
|---|---|
| Forward first match | `duplicate-signatures` |
| Exclusive lower endpoint | `shifted-window-start` |
| 21-byte starting offset | `length-22-after-end` |

On PC Linux (WSL 6.6.87.2, Node 26.4.0, rustc 1.99.1, release compiler build
`0dce2291b731b188-6197cf06`), Git and copy modes each compared 20,018 results per
Rust lane with zero differences. All three named witnesses killed their mutants
on both generated backends in each mode.

## Structural comparison and gap reproducers

The implementations take one borrowed buffer, keep `usize` coordinates, traverse
the same reversed half-open range, and early-return the same optional position.
The algorithm allocates no heap memory and makes no copy of the input buffer.
Release generation introduces these differences.

| Scope | Hand | Generated | SPEC |
|---|---|---|---|
| Entry, Rust and LLVM | The first conditional checks the 22-byte minimum | The public entry first checks the borrowed buffer length against 2^40 | §7, Length bound at host boundaries |
| Word read, Rust | Converts a four-byte slice using `u32::from_le_bytes` | `load_le` takes an `i64` index, zero-fills an eight-byte array, copies four bytes into it, and decodes to `i64`. LLVM emits an unaligned `i32` load and extends it to `i64`. | §5, `load_le` / `load_be` |
| Result, LLVM | Returns native `Option<usize>` directly | The Rust binding exposes the same type. The raw and typed LLVM host entries write the tag and payload through an out pointer. | R-6p-23 |

The first and third differences are at the host boundary. The Rust word-lowering
difference is in the body and its four-byte temporary copy is a property of
generated source. No optimized stack traffic is inferred from that source.
Timing is withheld because structural parity failed.

To inspect the three isolated rules alongside the full output from
`--emit-dir`, compile the minimal public functions in
[`gaps/entry-shape.pruv`](gaps/entry-shape.pruv). On PC Linux both release
backends compiled the probes and emitted the listed entry and word shapes.

```sh
compiler=pruvc-rs/target/release/pruvc
probe=bench/l3/importzipend/gaps/entry-shape.pruv
"$compiler" "$probe" --backend rust -o /tmp/agq-entry.rs
"$compiler" "$probe" --backend llvm --rust-bindings /tmp/agq-entry-binding.rs -o /tmp/agq-entry.ll
```
