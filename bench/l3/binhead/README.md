# Binary headers

This benchmark ports the ZIP64 extra-field and image dimension readers from
Lair commit `8bd72631`. The oracle extracts `safeNumber` and `zip64Extra` from
`src/backend/migrate/zip-stream.ts` (lines 58–61 and 81–102) and `readSize` from
`src/desktop/browser/qr-read.ts` (lines 36–59). It checks every source line
before importing the extracted functions in a temporary TypeScript module.
File handles, zlib, streams, ZipError objects, nativeImage, and workers belong
to the host. The temporary module supplies a local Error with the source message.

| Piece | Purpose |
| --- | --- |
| `hand/binhead.rs` | Allocation-free Rust reference port |
| `root.pruv`, `pruv.json` | Pruv implementation, proof contracts, and manifest |
| `judge.mjs` | Pinned TypeScript oracle, boundary cases, and seeded random cases |
| `harness.rs`, `run.py` | Host adapter, differential checks, mutations, and paired timings |

| Entry | Inputs | Result |
| --- | --- | --- |
| `zip64_extra` | Borrowed bytes and four booleans for size, compressed size, offset, and disk | `Zip64` with an i64 status and a bool/i64 pair for each field |
| `read_size` | Borrowed header bytes | `ImageSize` with a bool found flag and i64 width and height |

| ZIP status | Meaning |
| --- | --- |
| 0 | Success |
| 1 | extra field overflows |
| 2 | ZIP64 extra too short |
| 3 | ZIP64 extra missing |
| 4 | zip value too large |

ZIP64 returns the first matching record. Errors clear all flags and values.
Absent fields and missing image dimensions carry zero values. The ports
use borrowed byte slices and stack records. The harness owns the decoded
input buffers and prepares them before starting the timer.

| Input line | Output line |
| --- | --- |
| `zip MASK HEX` | `STATUS HAS_SIZE SIZE HAS_CSIZE CSIZE HAS_OFFSET OFFSET HAS_DISK DISK` |
| `image HEX` | `FOUND WIDTH HEIGHT` |

An empty byte sequence uses a lone `-`. Boolean outputs use 0 or 1.
Mask bits 0 through 3 select size, compressed size, offset, and disk.

Run from this directory with Node 22.13+ and Rust. The LLVM backend also
requires Clang. Set `LAIR_REPO` to use a checkout outside `~/Projects/lair`.
With `--lair-copy`, keep both source files at their original relative paths
under the supplied folder.

```sh
export PRUVC_RS=/path/to/prebuilt/pruvc
python3 run.py
python3 run.py --only hand
python3 run.py --only cases --lair-copy /path/to/lair-copy --seed 3 --random 1000
python3 run.py --only mutants
python3 run.py --only perf --rounds 4
```

The default run checks cases and six mutants on both `rs/rust` and
`rs/llvm`. A proof rejection or a mismatch against Node kills a mutant.
`--smoke` adds timings after correctness checks. Paired rounds reverse the
order of the Rust and Pruv lanes on alternating rounds and check a checksum
over every result field. Performance cells cover a single ZIP64 record, a
ZIP64 record following several other records, a JPEG with many APP segments,
a JPEG with a long APP segment and a fill-byte run, and a 24-byte PNG header.

| Shape row | Coverage |
| --- | --- |
| LMAPJS-S1 | Pruv lacks bit operations below i64. Both ports assemble values with i64 multiplication and addition. |
| LMAPJE-P1 | The tiny ZIP64 rs/llvm cell exercises four bool arguments and a struct result. |
