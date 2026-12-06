# Server build.json and install-path verdicts - LMAP-PH

Ported from `src/server/buildinfo.ts` at Lair commit `509849fc`.

| Entry | Source lines | Verdict |
|---|---|---|
| `root_verdict(dist_name, app_name)` | 28-33 | 1 when the names are `dist` and `app` respectively, otherwise 0. |
| `build_verdict(flags, release, store)` | 52-60 | 0 not a server build, 1 valid, 2 wrong shape. Integer bounds: release >= 1, store >= 0. |
| `install_split(root)` | 63-69 | When the parent name is `versions`, the UTF-8 byte offset of the end of the install directory, otherwise -1. |
| `current_target(target)` | 72-80, pure verdict 77-78 | Of the two non-empty pieces, when the first is `versions`, the UTF-8 start offset of the second piece, otherwise -1. The host cuts at the next slash. |

| Decision | Boundary and representation |
|---|---|
| KD1 | The host reads the object check, kind, string fields and the two `Number.isInteger` flags. The fused flags argument is 0 when kind is not server, 1 when it is a server but a string or integer flag is wrong, 2 when everything is right. Empty version/platform are allowed; an empty build fails. |
| KD2 | Only JavaScript Numbers that are integers convertible to i64 cross the boundary. Numbers outside that range keep the Lair verdict on the host. i64 MAX rounds to 2^63 as a Number, so the exact MAX is checked in a separate ABI case. |
| KD3 | Paths follow POSIX slashes and Node POSIX basename/dirname semantics. Windows path semantics belong to the host. An install result of 0 means `.` for a relative path. An absolute path keeps its leading slash. |
| KD4 | The host builds the result object and error messages and keeps only a string updateFeed. Strings stay UTF-8 and path results travel as indices. |

File reads, JSON.parse, ENOENT handling, link resolution and reads, the cache, environment variables and the web-asset check stay on the host. No call target was moved. The judge compares the pinned Lair source lines against the given tree and injects POSIX path functions and file I/O stand-ins into the verified functions (LMAP-O).

Hand Rust walks bytes as `u8` and offsets as `usize`, and never widens bytes to `i64` (LMAPHE-S1). Pruv uses the `usize` byte indexing of SPEC R-6p-5e, which removes the contract-indexing limit recorded in LMAPKO-G1. Only the result offsets are converted to i64. The small cross-object calls of LMAPJE-P1 / LMAPKR-P1 were reduced to the three-state argument of KD1; the tiny cell is recorded as smoke only. LMAPGI-G1 does not apply because the result is a byte index. LMAPIW-P1 and LMAPBE-G1 do not apply either.

## Running

```sh
python3 bench/l3/buildinfo/run.py
python3 bench/l3/buildinfo/run.py --only cases --lair-copy .lmap/lair-509849fc
python3 bench/l3/buildinfo/run.py --only cases --hand-only
python3 bench/l3/buildinfo/run.py --only mutants
python3 bench/l3/buildinfo/run.py --only perf --rounds 3
```

Set `PRUVC_RS`, `PRUV_CLANG`, `RUSTC` and `NODE` when needed. The default run does the structure check, the rs/rust and rs/llvm comparison, the performance smoke and the mutant check. Mutants are checked only after the baseline rs/rust verdicts agree.

## Performance smoke

The M cell checks 100,000 generated field tuples. Each L cell checks 2,000 long install paths or link targets. The tiny cell calls the package-name verdict 2,000,000 times. Each round alternates the measurement order of Rust and Pruv and reports the Pruv/Rust ratio.
