# LMAP-F geometry: f64 layout, selection and CPU ratio from Lair

Three Lair f64 pieces, ported from the Lair source at commit **657ef63e** (`/Users/spica4345/Projects/lair`, read only).
Hand Rust (`hand/geometry.rs`) came first. The Pruv port (`root.pruv`) has the same structure. Node only judges the
output, and it compares every f64 by its bit pattern.

| Lair source (657ef63e) | Port | What it computes |
|---|---|---|
| `src/desktop/browser/zoom.ts` | `zoom_layout`, `step_zoom`, `same_zoom` | the page view width, centring offset, zoom factor and CSS size; the next zoom step; zoom equality within 0.001 |
| `src/capture/overlay.ts:139-142,146,152-155,167,197-206,233-236` | `pixel_scale`, `selection_size`, `selection_crop`, `record_region`, `grab_crop` | the frame-pixel crop of a dragged selection (none under 4 px), its 0..1 record region, and the crop of a preset region |
| `src/backend/system-resources/sample.ts:13-28` | `cpu_totals`, `cpu_known`, `cpu_percent` | the CPU busy percentage between two samples, clamped to 0..100 and rounded to 0.1 |

Boundary decoding (not ported, done by the caller or the harness):
- `target: number | null` becomes `Option<f64>`;
- the pointer events become the anchor and current client points;
- `os.cpus()` becomes five per-field `[f64]` columns (user, nice, sys, idle, irq); the remembered previous sample is the
  caller's (`seen` flag) because Pruv has no impl entries for a sampler struct.

`Math.round` is `round_half_up`: trunc plus `fract >= 0.5`. No floor is needed because every rounded input is >= 0 (LG-20).
`Math.floor((width - target) / 2)` is a trunc for the same reason.

## Run

```
python3 bench/l3/geometry/run.py --only verify    # the verified build: lists the obligations the prover leaves
python3 bench/l3/geometry/run.py --only cases     # generated cases, Node judge, hand + Pruv on rs/rust and rs/llvm
python3 bench/l3/geometry/run.py --only mutants   # 13 string mutants of root.pruv (rs/rust)
python3 bench/l3/geometry/run.py --only perf --rounds 9 --sizes 10000,1000000   # M/L cell vs hand
```

`cases` needs Node 26 (it imports zoom.ts directly), and the Lair checkout to read 657ef63e with `git show`
(`--lair-copy DIR` for a lane without it). The judge transcribes the overlay and CPU code, which sit inside DOM and
`node:os` code, with line citations. Outputs go to `work/` (ignored).

The verified build does not compile: 21 f64 obligations stay `verify_unknown` on rs/rust (11 on rs/llvm, where three cells
are cut). This is gap LMAPF-G3 in the NOTES. So cases, mutants and perf build the same source with `--no-verify`.
The entry `requires` stay as run-time checks there, and the generated cases keep inside them.

On rs/llvm, the three `@LLVM_LEFT` blocks are cut out, and their cases run on the hand lane only (LG-26):
- `zoom_layout` has an `Option<f64>` parameter;
- `step_zoom` has an enum parameter next to f64;
- `selection_crop` has an `Option<Crop>` result next to f64 parameters.

## Results (2026-12-04)

- cases: 10,329 cases with 0 differences on rs/rust. rs/llvm also has 0 differences, with 7,111 Pruv cases left for the
  three LG-26 cells. There are no known differences.
- mutants: 12 of 13 are detected. Two of the 12 are caught by run-time contract checks. The survivor `zoom_target_eq`
  is equivalent: when `target == width`, TS skips both branches, and the narrowing branch would give the same output.
- perf: see the NOTES.

## Structure table (hand Rust vs Pruv Rust output): 0 unexplained differences

| Function | Types / ownership | Loops | Allocation / copies |
|---|---|---|---|
| `round_half_up` | `f64 -> i64`, trunc + fract | none | none |
| `zoom_layout` | `f64, f64, Option<f64>, f64 -> ZoomLayout` (Copy) | none | none |
| `step_zoom` | `f64, ZoomStep -> f64`, local `[f64; 17]` | forward for-in (In), reverse while (Out) | none |
| `same_zoom` | `f64, f64 -> bool` | none | none |
| `pixel_scale` | `i64, i64 -> f64` | none | none |
| `clamp_point`, `drag_rect` | private, f64 / `Region` (Copy) | none | none |
| `selection_size`, `selection_crop` | `i64 x4, f64 x4 -> Crop` / `Option<Crop>` | none | none |
| `record_region`, `grab_crop` | `Crop` / `Region` by value | none | none |
| `cpu_totals` | five `&[f64]` columns -> `CpuTotals` | one index loop | none |
| `cpu_known`, `cpu_percent` | `CpuTotals` by value | none | none |

These differences are explained:
- the hand consts `ZOOM_MIN`, `ZOOM_MAX`, `SAME` and `MIN_SELECTION` are literals in Pruv, because f64 consts are `const_type` (LG-5);
- Pruv has private `min_i`/`max_i` helpers for `i64::min`/`max`, because there is no integer min/max outside contracts (LMAPF-G2).
