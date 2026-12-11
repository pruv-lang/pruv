# LMAP-AGZ upload ratio

The oracle is `uploadRatio` at line 58 of `src/renderer/attach-upload.ts` in Lair commit
`7fa158399edf42f48dcb5cccaa22a0f38df8323d`. Both source modes hash the complete file
before extracting the declaration. The expected SHA-256 is
`0f2c0247795d54db5681292494d1a700f7d1385eca619890dc68e38f7303838e`.

## Source comparison

| Operation | Lair | Hand Rust | Pruv |
|---|---|---|---|
| Entry facts | `file.size`, `sent`, `done` | `i64, i64, bool` | `i64, i64, bool` |
| First branch | Test `size > 0` | Same | Same |
| Positive size | Divide binary64 `sent / size`, then `Math.min(1, quotient)` | Cast both operands to `f64`, divide, then `1.0_f64.min(quotient)` | Cast both operands with `f64`, divide, then `f64_min(1.0, quotient)` |
| Empty size | Use `done` to choose 1 or 0 | Same | Same |
| Result | Binary64 number | `f64` | `f64` |
| Work | Constant time and space | No scans, copies, or allocations | No scans, copies, or allocations |

All judged counts are integers in `0..=2^53-1`, so the Rust and Pruv casts are
exact. A positive size makes the quotient finite, and a zero numerator produces
positive zero. Those inputs give the same binary64 minimum in all three sources.
Completion only affects the empty case. The postconditions specify the empty
outcomes, the positive-size range and saturation, and equality to the rounded
floating quotient below saturation. The judge also checks the sign bit of zero.

The host extracts the scalar facts from the file and upload item. It owns queue
state, file access, DOM updates including the progress style, and text formatting
in `uploadMeta` and `paint`.

There are zero source-level structural differences between the two ports. Pruv
SPEC R-6z1-2 through R-6z1-5 cover the minimum, division, casts and lowering.
R-6z1-7 covers the scalar host signature. The runtime entry checks are generated
by Pruv and remain enabled in the judge and smoke.

On PC Linux, the pinned JavaScript and independent optimized hand Rust agree
on all 20,016 binary64 results in both source modes. The release verifier
reports `verify/verify_unknown` at the positive-size return on both backends
while proving the exact saturation clause at line 7. R-6z1-3 and R-6z1-9
describe the floating proof budget and range facts. The unchanged function and
full contract reproduce the diagnostic with either command below. Verified
generated output comparisons and smoke timing require that proof to pass.
The three deliberate mutants each produced different bits at their named
witness on both backends when tested independently of the positive proof.

## Focused judge

Run from the Pruv checkout root on the PC Linux runner after copying this
directory to `bench/l3/attachratio`. Prerequisites are Python 3.8+, Node,
rustc, clang, a release `pruvc` from main d30af1ee or later, and the checkout's
`tests/llvm_lto.py` and `pruvc/runtime.c`. The release compiler defaults to
`pruvc-rs/target/release/pruvc`. Set `PRUVC_RS` for another release build.
`RUSTC` and `CLANG` can select the host tools. The shared LLVM helper selects
ThinLTO when the host tools match. Its native-object path needs a release
`pruvc-ir-tool` beside the compiler or at `PRUV_IR_TOOL`.

If the release tools need building in the PC checkout:

```sh
cargo build --release --offline --manifest-path pruvc-rs/Cargo.toml --bin pruvc --bin pruvc-ir-tool
```

`LAIR_REPO` must point to the local Lair Git checkout, or `LAIR_UPLOAD_COPY`
must point to the full exported TS file or the export directory containing
`src/renderer/attach-upload.ts`.

```sh
python3 bench/l3/attachratio/run.py --lair-git "$LAIR_REPO" --seed 0xa77ac4 --random 20000
python3 bench/l3/attachratio/run.py --lair-copy "$LAIR_UPLOAD_COPY" --seed 0xa77ac4 --random 20000
```

Either command judges JS, hand Rust, verified Rust and verified LLVM at exact
binary64 bits on 16 named witnesses and 20,000 seeded cases. Each generated lane
also runs three single-site mutants under `--no-verify`: `empty` at
`empty_complete`, `saturation` at `overrun`, and `integer_quotient` at `half`.
A mutant kill requires a different 64-bit result on its named witness. The
positive lanes always compile with proofs enabled and a host built with `rustc -O`.
The runner prints and removes its `/tmp/agz_*` workspace on exit.

## Smoke

Run after confirming source structure and use GNU `/usr/bin/time` on PC Linux.
The command repeats the judge and begins timing only when both verified lanes
and all mutants pass. A PC runner exit 90 is the only condition for using the
macOS fallback. The same script then uses macOS `/usr/bin/time -l`.

```sh
python3 bench/l3/attachratio/run.py --lair-git "$LAIR_REPO" --seed 0xa77ac4 --random 20000 --smoke 6
```

The hand, verified Rust and verified LLVM lanes each run a mixed fixture and
one of empty uploads with varied sent counts and completion flags. Each lane
decodes the same 4096 rows before timing, consumes all outputs and checks the
checksum after each of six runs. Lane order rotates and reverses across runs.
The empty cell reports fixed entry overhead relative to hand Rust on the path
without division. The difference includes entry checks, ABI and code generation.
The runner reports wall-clock ns/call, timed-loop allocation calls, peak live
host heap in bytes with the fixture resident, peak heap growth during timing,
and whole-process maximum RSS in KiB. It prints a row for each slower generated
cell and flags ratios of 1.5x or higher for generated-code and entry-check
investigation.
