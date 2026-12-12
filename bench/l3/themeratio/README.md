# LMAP-RA · Theme color parsing and contrast

The benchmark uses Lair commit `5f14b25b`. It ports the sRGB text and canvas-normalized RGB(A) parsers, image compositing, single-image and target surfaces, and two-place rounding from `src/renderer/theme-contrast.ts`. The pinned oracle also includes `compositeOver` and `luminance` from `src/logic/theme-values.ts` (106–109 and 111–114). Hand Rust additionally implements both worst-contrast decisions. Hex and named-color resolution, real canvas normalization, DOM state and contrast policy stay on the host.

Hand Rust walks bytes as `u8` with `usize` positions. It uses borrowed text, value records and an optional image range. Pruv uses the same core shapes. The LLVM image adapter carries range presence separately across the entry boundary. The judge compares exact binary64 bits, treats NaNs as equivalent, and permits a bounded libm difference only in hand contrast cases. See NOTES-GAPS.md (`pruv-internal/notes/bench/l3/themeratio/NOTES-GAPS.md`) for the judged domain and coverage.

From the repository root, set `PRUVC_RS` to the prebuilt compiler. The runner needs Node with `stripTypeScriptTypes`, rustc, and clang. Use the pinned checkout or stage the source for an independent machine.

```sh
python3 bench/l3/themeratio/run.py --only cases
python3 bench/l3/themeratio/run.py --only mutants
python3 bench/l3/themeratio/run.py --stage-lair bench/l3/themeratio/.lair
python3 bench/l3/themeratio/run.py --only cases --lair-copy bench/l3/themeratio/.lair
```

`--seed` and `--random` control generated cases. On Linux, `--only perf --rounds 7` reports paired time, allocation count, peak heap and maximum RSS. The permitted LLVM cells use the shared `llvm_lto.bench_link_args` helper.
