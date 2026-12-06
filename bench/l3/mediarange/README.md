# Media range and container type

This benchmark ports the two functions in Lair commit `8bd72631`,
`src/desktop/media.ts` lines 44–55 and 58–79. Lair passes at most 64 head bytes
to container detection. The benchmark also exercises a 4096-byte EBML
buffer with `webm` in its final four bytes.

| Piece | Purpose |
| --- | --- |
| `hand/mediarange.rs` | Allocation-free Rust implementation |
| `root.pruv`, `pruv.json` | Pruv port and proof contracts |
| `judge.mjs` | Pinned TypeScript oracle and independent BigInt range specification |
| `harness.rs`, `run.py` | Host adapter, differential cases, mutations, and paired timings |

| Entry | Inputs | Result |
| --- | --- | --- |
| `byte_range` | `header: str`, `has_header: bool`, `size: i64` in 0..=9007199254740991 | `Range { ok: bool, start: i64, end: i64, partial: bool }` |
| `container_type` | `bytes: [u8]`, `media: i64` with 0 video, 1 audio, 2 PDF | MIME code as `i64` |

Range endpoints are inclusive. A missing, empty, or malformed header produces
a full response with endpoints `0` and `size - 1`. An unsatisfiable valid
range produces `ok=false` with zero endpoints and `partial=false`.

| Code | MIME | Code | MIME |
| --- | --- | --- | --- |
| 0 | application/octet-stream | 7 | audio/mp4 |
| 1 | application/pdf | 8 | audio/webm |
| 2 | audio/mpeg | 9 | video/quicktime |
| 3 | audio/aac | 10 | video/mp4 |
| 4 | audio/wav | 11 | video/webm |
| 5 | audio/flac | 12 | video/x-matroska |
| 6 | audio/ogg | 13 | video/x-msvideo |

The Rust host passes borrowed `&str` and `&[u8]` to the generated bindings.
The harness reads one case per stdin line and emits one result per stdout line.

| Input line | Output line |
| --- | --- |
| `range PRESENT SIZE HEADER_HEX` | `OK START END PARTIAL` |
| `container MEDIA BYTES_HEX` | `TYPE` |

Booleans use 0 or 1. Headers are UTF-8 bytes in hex. A lone `-` encodes an
empty byte sequence. A timing invocation takes one case and a repeat count,
emits a checksum on stdout, and reports nanoseconds per call on stderr.

| Rule | Expected behavior |
| --- | --- |
| KD-1 | Trim only ASCII bytes 9–13 and 32. The independent specification judges headers whose Unicode whitespace would change the TypeScript result. |
| KD-2 | Cap each digit walk at 2^53. The independent specification evaluates the original digits exactly with BigInt. The judge also requires TypeScript to agree in the supported size domain. |

Run from this directory with Node 22.13+ and Rust. The LLVM lane also needs
Clang. Set `LAIR_REPO` if the Lair checkout is outside `~/Projects/lair`, or
pass `--lair-copy` with a folder containing `src/desktop/media.ts`. The runner
stages the file in its temporary Lair copy. The oracle asserts both source
spans line by line and imports a temporary TypeScript module containing those
functions and a local export.

```sh
export PRUVC_RS=/path/to/prebuilt/pruvc
python3 run.py --only hand
python3 run.py --only cases --lair-copy /path/to/lair-copy --seed 3 --random 1000
python3 run.py --only mutants
python3 run.py --only perf --rounds 4
```

A default run includes cases and mutants for `rs/rust` and `rs/llvm`.
Add `--smoke` to run performance cells after correctness checks. Paired rounds
alternate lane order and compare checksums. Mutation runs count a proof
rejection or an oracle mismatch as a kill.

Hand Rust tests the MPEG and AAC sync bits on a `u8`. Pruv has no bit
operators below `i64` (`type/small_int_op`, SPEC R-6p-1 / R-6p-5), so the port
keeps the `i64` value of that byte element read. This is a shape difference
(row LMAPJS-S1); the timings compare it with the `u8` hand walk.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.2-2.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | byte_range M | 0.775 (0.763-0.787) | at or under hand |
| rs/rust | byte_range suffix | 0.704 (0.700-0.723) | at or under hand |
| rs/rust | container_type M audio | 0.970 (0.952-0.995) | at or under hand |
| rs/rust | container_type M video | 0.961 (0.954-0.982) | at or under hand |
| rs/rust | container_type L | 0.666 (0.665-0.669) | at or under hand |
| rs/llvm | byte_range M | 1.128 (1.115-1.136) | over hand in every run |
| rs/llvm | byte_range suffix | 1.389 (1.373-1.422) | over hand in every run |
| rs/llvm | container_type M audio | 1.003 (0.991-1.019) | noise band (over median) |
| rs/llvm | container_type M video | 0.973 (0.966-0.984) | at or under hand |
| rs/llvm | container_type L | 0.667 (0.661-0.670) | at or under hand |
