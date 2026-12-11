# LMAP-AFB Board gesture geometry

The Lair oracle is commit `fc7754176`, `src/renderer/board-panel.ts` lines 40–41, 904–923 and 1101–1111. The benchmark observes the raw drag delta and resize rectangle. Surface sizing, grid snapping, release origin adjustment, DOM writes and persistence belong to the host. The integration judge also extracts the stored-ratio assignment at line 797 and the preview and release helper calls at lines 1076 and 1183. The runner hashes the complete original file before extracting the TypeScript.

| Lair function | Hand Rust and Pruv shape |
| --- | --- |
| `dragDelta` | Take current scroll offsets and a flat record of original gesture readings. Compute scroll displacements, independent strict-fit clamps, and both board-origin clamps before returning a delta record. |
| `resizedRect` | Take a value rectangle, borrowed corner text, pointer deltas and the host-selected ratio. Clamp width and height, use the larger proportional change with a width-first tie, and anchor the opposite edges. Return a rectangle record. |

The slice-free scalar and record operations allocate nothing. The judge uses finite production geometry and positive base dimensions. Its binary64 comparisons preserve signed zero. The matched `js_min` and `js_max` helpers preserve the TypeScript zero-sign choice, which Rust's float min and max leave unspecified.

Run from the repository with a release Pruv compiler, Z3, Rust, Clang and Node 26 available.

```sh
python3 bench/l3/boardgesturegeom/run.py
```

Pass `--lair-copy DIR` to read the same pinned source at its repository-relative path under `DIR`. Use `PRUVC_RS` to select a compiler or `LAIR_REPO` to select a Lair repository. The judge checks seven fixed drag witnesses, 23 fixed resize witnesses and 10,000 seeded cases per function. Each resize stage uses its original shift input and only enables the ratio for image cards. Named mutations run against both the pinned excerpts and the proof-checked Pruv implementation.

On a quiet machine, `--perf` measures alternating hand and Pruv runs after both correctness lanes pass. It varies scroll position for drag and uses the four corner names and free and locked resize calls. The runner reports median time per call, allocation calls and added live heap in the timed region, and whole-process peak RSS.
