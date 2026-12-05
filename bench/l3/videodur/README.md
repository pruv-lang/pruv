# LMAP-GU video duration

This benchmark ports the ISO-BMFF duration reader from Lair
`src/backend/video-duration.ts` at `7ef7449c`. The hand Rust reference was
written first. The Pruv implementation uses the same Copy records, borrowed
inputs, byte reads, branches, and trailing-separator loop. Neither implementation
allocates. The runner compares the full implementation token streams after
normalizing type and syntax differences and removing proof annotations.

## Run

Use Node 26, Python 3, Rust, Clang, and a built `pruvc-rs`. The runner uses the
repository's shared compiler setup. `PRUVC_RS` can point to a prebuilt compiler
and `PRUV_CLANG` can select Clang. From the repository root:

```sh
python3 -B bench/l3/videodur/run.py
python3 -B bench/l3/videodur/run.py --only cases
python3 -B bench/l3/videodur/run.py --only mutants
python3 -B bench/l3/videodur/run.py --only perf
python3 -B bench/l3/videodur/run.py --only cases --lair-copy /path/to/lair
```

By default the oracle is read with `git show 7ef7449c:src/backend/video-duration.ts`
from the local Lair repository (`/Users/spica4345/Projects/lair`) into the
benchmark's generated `work/` directory. `--lair-copy DIR` reads
`DIR/src/backend/video-duration.ts` instead, for hosts without that repository.
The judge checks the
97 lines, whole-file SHA-256 prefix, and four ranges before copying the source
to the benchmark's generated `work/` directory and appending exports for
`boxAt` and `durationOf`. `--seed`, `--random`, and `--rounds` default to
1, 3000, and 11 respectively.

## Interface and checks

`video_name` takes an explicit Windows flag. The judge compares both modes
against Node's platform-specific `extname`. The whole-file fixtures use POSIX
paths so they have the same extension semantics on each host.

The Rust harness drives both lanes through the read gate, header length, box
decoder, top and child steps, and duration decoder. Step actions 0–3 mean
stop, next sibling, enter the children, and read the body. The host supplies
complete requested slices or stops on a short read. The oracle's fake file
handle returns partial chunks and can declare a virtual file size up to the
safe-integer limit with a small backing buffer. The case suite exercises size
and count limits, malformed headers, short reads, both duration versions,
and seeded random box trees. Pruv contracts pin accepted box sizes, a valid
duration, and the step actions at their boundaries.

KD-1 arises when the TypeScript floating-point calculation and the exact
integer calculation round differently. The judge evaluates duration fixtures
with an independent BigInt formula, counts divergences from TypeScript, and
requires both ports to match the exact result. The fixed whole-file KD-1
fixture reaches the same body through both loops. The smallest differing
duration is 4503602114593 (for example with timescale 8388609 or 1073742289).
An exhaustive search of the only window where a difference can occur confirmed
that this is the true minimum, not only the smallest sampled value. The judge's
adversarial search reports the same value.

`extname` in Node depends on the platform, so `video_name` takes the platform as
an argument instead of reading it.

Mutation testing uses the verified rs/rust lane. A mutant must fail proof
verification or differ from a judged case. Cell M measures a million calls per
round for each of `box_head`, version-0 `duration_ms`, and version-1
`duration_ms`. Runs alternate hand-first and Pruv-first order, verify checksums,
and report the median time ratio (Pruv divided by hand) and allocations per round.
