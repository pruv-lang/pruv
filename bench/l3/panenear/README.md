# panenear (LMAP-AEN)

L3 benchmark for pane movement, leader keys, divider segments and pane shares.
The Node judge checks complete source hashes at Lair `fc7754176` and executes
cuts from `pane-keys.ts`, `pane-drag.ts` and `pane-layout-tree.ts`.

The checked tree helpers supply ancestor geometry and subtree minima on
both axes. The compiled ports select the nearest matching ancestor, side,
grid branch and relevant minima. They compute the ratio and decide whether
to write before rounding the displayed share. A scripted host supplies DOM
readings and records `commitSize`, or `applyTreeSizes` followed by
`sizeCommitted`. The judge compares the effects and every split ratio
after an update. The visible-divider tests with scripted size readings
remain as arithmetic and signed-zero controls.

| Piece | Representation |
| --- | --- |
| Direction and reading order | Direction 1=left, 2=right, 3=up, 4=down. Box coordinates are parallel arrays. Nearest pane and reading order return an index or -1. |
| Tree and leaf path | Flat node arrays linked by preorder index. Split 1=`h`, 2=`v`. The box stack pushes b first so a is visited first. The host preallocates five output buffers (node index and four coordinates), each as long as the node count, reads as many entries as the returned leaf count, and maps indexes to pane IDs. Path search takes a per-node ID vector and the target ID and compares leaf IDs during the walk. The path buffer holds a=0, b=1 up to the returned depth: 0 when the root is the target leaf, -1 when no leaf matches (both fixed by the Pruv contract). |
| Leader key | Action `kind,arg`. 0=cancel, 1=last pane, 2=focus, 3=swap, 4=nth, 5=zoom, 6=close, 7=split, 8=split down, 9=equalize, 10=host set command, 11=cheatsheet. |
| Segments and share | Segment kind 1=top/bottom, 2=left/right, 3=horizontal full, 4=vertical full. Two segments report the boundary position and the remaining length in percent. The legacy share control compares status, split depth, absolute position and displayed shares. The full decision additionally compares side, selected extent requirements, stored ratio and ordered effects. |

## Run

Needs Node 22.13 or newer (`stripTypeScriptTypes`), Python 3, Cargo/Rust, and Clang to compile LLVM IR. `PRUVC_RS` reuses a release compiler built from the same tree; without it the runner builds one offline in its work directory.

```sh
python3 bench/l3/panenear/run.py --only cases
python3 bench/l3/panenear/run.py --only mutants
python3 bench/l3/panenear/run.py --only cases --lair-copy /path/to/pinned-lair
```

`--lair-copy` points to the external pinned tree containing all three
source files. Without it, the runner reads the Git blobs from `LAIR_REPO`
or `~/Projects/lair`. The default uses seed 1 and 20,000 seeded fixtures.
Each fixture can produce several comparisons. The inherited LLVM entry
exclusions block performance measurement.

## Known differences and inactive cells

| Row | Scope | Verdict |
| --- | --- | --- |
| KD-1 | Reading order with 23 or more boxes | The comparator is not transitive, so the V8 sort result is recorded and the case is judged by the insertion-sort rule. Up to 22 boxes the Node result is used directly. |
| KD-2 | NaN split ratio | The source `Math.min/max` propagates NaN. Per the one-sided NaN rule of SPEC R-6z1-2, segment position 95 and remaining length 5 are checked. |
| KD-3 | Share position clamped to a ±0 bound | The JS zero sign is recorded; both signs allowed by SPEC R-6z1-2 are accepted. The sign of the -0 produced by `Math.round` is pinned in a separate case. |
| LG-26 family | `nearest_pane` on rs/llvm | An entry taking f64 arrays and a tolerance is rejected with `codegen/unsupported_type`, `f64 (P18a) needs the Rust backend`. The runner hides it for LLVM. |
| LG-26 / P18a | `tree_boxes` on rs/llvm | Same rejection for the `inout [f64]` host outputs. The host entry and the tree L cell are active on rs/rust. |
| LMAPHM-G1 (L-LG13 / LG-LLVM-4) | `path_to_leaf` on rs/llvm | An entry with a read-only `Vec<String>` next to `inout [i64]` is rejected: `host entry crate::path_to_leaf has owned collections in its signature, which have no C ABI`. Active on rs/rust. |

The LLVM f64 rejection reproduces with this function in the manifest root file and `--backend llvm`; the same function compiles with `--backend rust`.

```pruv
pub fn put(inout xs: [f64]) -> i64 requires len(xs) > 0 { xs[0] = 1.0; return 1; }
```

Hand Rust is compared with the source in the inactive cells too. In the ported functions, loops, borrows, and allocation sites match hand Rust. Rust `u8` key bytes and `usize` indexes are written as `i64` in Pruv. The hand implementation of JS rounding corresponds to Pruv `f64_round`. The performance debt rows LGLLVM7-O1, LMAPFM-P1, and LMAPHW-P2 are not measured by this benchmark.

## Historical smoke at 8bd72631

Smoke perf only (PC Linux, 2026-12-05, loaded machine), not a performance claim. Pruv/hand: rs/rust nearest M 0.98, nearest L 0.95, tree L 0.97, leader 1.13, share 1.13; rs/llvm leader 1.45, share 1.46.

## Historical performance (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with the harness's default round count; WSL 1-min load 0.8-0.8 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | nearest_pane M | 0.791 (0.764-0.848) | at or under hand |
| rs/rust | nearest_pane L | 0.884 (0.862-0.898) | at or under hand |
| rs/rust | tree_boxes L | 0.858 (0.829-0.883) | at or under hand |
| rs/rust | leader_action M | 1.223 (1.079-1.224) | over hand in every run |
| rs/rust | set_share M | 0.948 (0.766-0.982) | at or under hand |
| rs/llvm | leader_action M | 2.009 (2.007-2.013) | over hand in every run |
| rs/llvm | set_share M | 1.440 (1.416-1.481) | over hand in every run |
