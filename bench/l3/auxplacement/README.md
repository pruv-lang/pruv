# Auxiliary browser window placement

This benchmark ports `bandFits` and `primaryFit` from Lair `fc7754176`,
`src/desktop/browser/aux-place.ts:12–27`. The judge verifies the whole-file
SHA-256 before executing the TypeScript cut with an Electron screen stub.
The compiled functions receive signed 32-bit DIP rectangles and ordered
display work areas. Geometry uses signed 64-bit arithmetic so the additions
and final placement remain exact across the signed 32-bit input range.

| Shape | Hand and Pruv |
| --- | --- |
| `band_fits` | Short-circuit traversal of borrowed ordered work areas |
| `band_on_area` | Vertical containment guard and min/max horizontal overlap |
| `primary_fit` | Independent size clamps and upward rounding of half the remaining space |

The oracle executes the original `keepOnScreen` wrapper. It observes both
the returned coordinates and JavaScript object identity, along with the
primary display lookup count. The Rust-side harness branches on the port's
band result and invokes its primary fit only on a miss. One fixed case
returns the original coordinates as a fresh rectangle after a miss.
Forced cases exercise `primaryFit` directly as the forced preview path does.

At the default seed each lane compares 16,013 band/wrapper observations and
4,003 direct forced placements. The judge also tests five mutations of the
pinned source using named witnesses.

Run from the repository root with Node supporting
`node:module.stripTypeScriptTypes`, an optimized Pruv compiler, Rust and Clang.

```sh
python3 bench/l3/auxplacement/run.py --lair-copy /path/to/oracle
python3 bench/l3/auxplacement/run.py --only perf --rounds 9
```

The copy must contain `src/desktop/browser/aux-place.ts`. Without a copy
the runner reads the pinned blob from `LAIR_REPO` (default `~/Projects/lair`).
`PRUVC_RS` can select a compiler other than `pruvc-rs/target/release/pruvc`.
