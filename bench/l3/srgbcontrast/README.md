# LMAP-AFC: conversation sRGB contrast

This benchmark ports `weakest` from Lair `fc7754176`,
`src/renderer/conversation-color-fix.ts` lines 95–103. Each kernel call receives
a validated lowercase `#rrggbb` string and a theme flag. The kernel decodes the
channels, mixes the tint in encoded sRGB, and evaluates the background, raised
background, tint and dark-only ink comparisons. It returns the weakest score.
The judge records whether the score meets the 4.6 cutoff used by `fixFor`.

| Oracle lines | Hand Rust and Pruv |
|---|---|
| 18–23 | Palette choices and `to_rgb`, which decodes borrowed bytes with `hex_digit` |
| 29–32 | `to_linear` and the 2.4 power from R-6z1-15 |
| 39–51 | `luminance`, `ratio` and `mix` |
| 95–103 | `weakest` |
| 10, 106 and 114–116 | The 4.6 threshold, tested through the score; candidate search stays with the caller |

The hand and Pruv kernels both use three-element value arrays and allocate no
heap storage. The judge adapters expose individual array elements across the
host ABI. The caller supplies validated input. The proof checks byte indexing
and arithmetic safety. The runtime judge checks power precision, helper results,
contrast scores and threshold decisions.

## Running the benchmark

Build `pruvc-rs` with `cargo build --release` for recorded runs. Put Rust, Node
26 and Clang on PATH. The runner defaults to the repository's release compiler
and supports `PRUVC_RS` and `PRUV_IR_TOOL` overrides.

```sh
python3 bench/l3/srgbcontrast/run.py --only cases
python3 bench/l3/srgbcontrast/run.py --only mutants
python3 bench/l3/srgbcontrast/run.py --only perf --rounds 5
```

The case runner verifies the entire oracle blob's SHA-256 before extracting
the source lines. It obtains the blob from `~/Projects/lair` or `LAIR_REPO`.
Use `--lair-copy DIR` to supply a directory with the pinned blob under its
original `src/renderer/` path. Both paths enforce the same hash.

The default case set has 20,000 deterministic seeded colors (seed 18469),
fixed colors in both themes, helper inputs, and neighbors around the 4.6
threshold found by scanning the oracle. All floating-point results must be
finite and within absolute error 1e-12 of the oracle. The threshold decision
must match exactly. The runner also reports a witness for each named oracle
mutation, including omitted raised-background and dark-ink comparisons.
The mutant lane compiles the corresponding Pruv changes with proofs and runs
the witnessed inputs against their release Rust output.

The measurement runs alternate hand/Pruv order for each backend and cell. A
sample times 500,000 calls and measures allocation count and peak live bytes
for a separate call to the same kernel. Max RSS is the runner's process
high-water mark. Run the measurement on a quiet machine after the structure
check passes.
