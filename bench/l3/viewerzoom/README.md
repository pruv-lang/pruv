# LMAP-AFG Image viewer zoom

This benchmark pins Lair `fc7754176`, `src/renderer/image-zoom.ts` lines 7, 16,
94–104, 118–125 and 128–139. It observes the transform and the number of
schedule requests after each fit or pointer-anchored zoom. The harness owns
measurements, action sequencing and schedule counting. Lair owns gestures,
frame coalescing and painting.

| Function | Hand Rust and Pruv |
| --- | --- |
| `fit` | Take measured dimensions and a transform by value. Guard unloaded images and hidden stages, recompute the minimum, reset the scale and touched flag, clamp both axes, and request scheduling. |
| `recompute_min` | Borrow the local transform mutably. Require both natural dimensions and a visible stage before choosing the smallest of the two ratios and native scale. |
| `zoom_at` | Take dimensions, transform, requested scale and pointer by value. Bound the requested scale, keep the strict epsilon return, anchor the pointer, update the touched flag, clamp both axes, and request scheduling. |
| `clamp` | Mutate the local transform. Center each fitting axis and independently bound each larger axis. |
| `outcome`, `js_min`, `js_max` | Pack the flat result and match JavaScript signed-zero selection. |

Run with a release Pruv compiler, Rust, Clang and Node 26:

```sh
python3 bench/l3/viewerzoom/run.py
```

Use `LAIR_REPO` to point at a Lair Git checkout, or pass `--lair-copy DIR`
with the original source at its repository-relative path. Both modes verify
the entire file before extracting the pinned lines. `PRUVC_RS` overrides the
compiler path. `--oracle-only` checks the pinned JS and its mutants without
building the compiled lanes.

The judge compares 29 fixed actions and 20,000 seeded actions in sequences.
Each lane feeds its returned state into its next action. Float fields compare
by binary64 bits, and bool and cumulative schedule counts compare exactly.
Inputs are finite practical measurements, including zero natural and stage
dimensions. The model starts every sequence from the viewer's default state.

Use `--perf` on a quiet machine after checking source structure. It alternates
hand and compiled runs per backend and reports the median time per action,
allocation count, added peak live heap, and whole-process peak RSS.
