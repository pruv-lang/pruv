# resfit

Hand Rust and Pruv port of Lair commit `8bd72631`, `src/renderer/resources-format.ts`.
The bundle contains the hand implementation (`hand/resfit.rs`), the checked Pruv module and manifest,
and a Rust harness, Node oracle, and Python runner.

| Lair lines | Port |
| --- | --- |
| 12–13, 16–20 | `level_of`: 0 ok, 1 warn, 2 danger |
| 37–41 | `model_fit`: kind 0 none, 1 full, 2 partial, with zero percent for kinds 0 and 1 |
| 44–56 | `row_keys`: 0 session, 1 delegation, 2 local model, 3 app, otherwise external |

Hosts supply equal-length columns and empty strings for missing fields. Key suffixes count occurrences of
each unsuffixed base. A suffix can collide with text already present in another base. Each row builds one
key and copies its base once for the owned map insertion. Both implementations guard counter overflow
and emit an empty key if the base exceeds Pruv's 2^40-byte string bound minus suffix headroom. That
guard is outside the size of strings accepted by Node.

The Pruv contracts characterize the level and fit kind exactly, pin the nonpartial percent to zero,
bound the partial percent to 0–100, and require one key per input row. The oracle checks key contents
and the exact rounding formula.

## Run

Requires Python 3, Node, rustc, Clang, and a built Rust Pruv compiler (select it with `PRUVC_RS`).

```sh
python3 bench/l3/resfit/run.py
python3 bench/l3/resfit/run.py --lair-copy /path/to/pinned/lair
python3 bench/l3/resfit/run.py --only hand --seed 7 --random 1000
python3 bench/l3/resfit/run.py --only perf --rounds 4
```

The runner defaults to both rs/rust and rs/llvm, checks three mutants per backend, and puts generated
files under `work/`. The source comes from `git show` in `LAIR_REPO` (default `~/Projects/lair`)
or from `src/renderer/resources-format.ts` under `--lair-copy`. The judge asserts each copied Lair line
at its pinned line number before stripping types and evaluating the functions without imports.

## Known differences

- `percent` is a JS number in TypeScript; the port takes and judges integers only (f64 on rs/llvm is gap
  LG-26). GPU and model sizes must be in 0–2^53−1. The negative-size boundary is checked in Lair only.
- A key whose unsuffixed base would exceed 2^40−21 bytes comes back as an empty string and is not
  counted (Pruv string bound minus suffix headroom; hand Rust does the same). TypeScript has no such
  branch, and no judged case reaches it.
- Exact integer half-up rounding can differ from TypeScript's binary64 calculation at or near a half
  boundary (for example 29/200). The judge records those differences and compares against a BigInt spec.

## Perf smoke

M has 20 rows with few duplicates. L has 200 rows with many duplicates. The tiny cell measures
`model_fit`. Expected cost rows are LMAPIZ-P1 and LMAPGF-P1 (entry scans of string columns),
LMAPFU-P1 (LLVM string-keyed map), LMAPIS-P1 (LLVM string pushes), and LMAPHB-P1
(cross-object tiny call). The timings are smoke measurements.
