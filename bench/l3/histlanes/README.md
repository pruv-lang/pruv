# LMAP-GD history graph lane layout

The benchmark ports the numeric part of `src/renderer/history-graph.ts` at Lair commit **85998d42**. The Rust reference in `hand/histlanes.rs` was written first. `root.pruv` is the corresponding Pruv source. The Node judge imports the original TypeScript directly and packs its outputs. SVG geometry, DOM creation, and CSS formatting stay in Lair.

| Lair piece | Entry | Representation |
|---|---|---|
| `layoutGraph` | `layout` | Parallel commit OIDs and prefix ends into a flat parent vector. An independent flag distinguishes absent HEAD from the empty OID. |
| `graphWidth` | `graph_width` | Slice of row lane counts and an integer cap in `[-2^48, 2^48]`. |
| `laneColor` | `lane_color` | Nonnegative i64 in, numeric palette index out. |
| Lane spacing, palette size, padding | `lane_gap`, `lane_colors`, `pad_left`, `pad_right` | Exact constant functions returning 12, 8, 14, and 10. |

Each packed row begins with `lane color lanes merge ends`. Each of the next three sections begins with a pair count followed by that many `lane color` pairs, in join, through, then outgoing order. Flags are 0 or 1. `layout` requires at most 500,000 OIDs and 500,000 flat parents (this keeps the packed stream under 2^40). Parent ends must have the same length as the OID vector and ascend monotonically within the flat parent vector's bounds. The `layout` contract proves an empty result for no commits and at least 8 words per commit; exact stream length, the per-row lane / color ranges and `out count = parent count` are not stated in the contract and are covered by the judge and mutants. `lane_color`, `graph_width`, the constants and the helpers `fresh`, `free`, `put`, `find` have value or range contracts.

## Run

From the repository root, with Node 26 and the release Rust compiler for Pruv available:

```sh
python3 bench/l3/histlanes/run.py --only cases --seed 1 --random 3000
python3 bench/l3/histlanes/run.py --only mutants
python3 bench/l3/histlanes/run.py --only perf --rounds 9
```

Artifacts are written to the piece's ignored `work/`. Set `PRUVC_RS` to point to an alternate compiler binary. Node reads the source from the local Lair checkout by default. To run cases or mutants on a machine without Lair, copy the directory produced by the first command to that machine.

```sh
python3 bench/l3/histlanes/run.py --make-lair-copy bench/l3/histlanes/work/lair
python3 bench/l3/histlanes/run.py --only cases --lair-copy bench/l3/histlanes/work/lair
```

Use `--hand-only` with `--only cases` or `--only perf` to exercise the hand implementation independently. The full mutation mode requires a clean baseline before classifying any mutants. Perf alternates the implementation order per round and reports median nanoseconds and allocation calls (including reallocations). The ratio is Pruv divided by hand. The cells are 100,000 linear commits, 10,000 commits in blocks with 8 to 32 live lanes and merges, and 100,000 width rows.

## Structure

| Operation | Hand Rust | Pruv source |
|---|---|---|
| Find awaited OID | Scan `&[i64]` parent indices, compare borrowed `&str` elements of `&Vec<String>` | Same scan with `ref str` element views and `string_eq` |
| `fresh` | Advance a `&mut i64` modulo 8 | Scalar `inout` |
| `free` | Scan from 0 or 1 for the first free lane | Same index loop |
| `put` | Grow two parallel `Vec<i64>` only as needed, then store index and color | `inout [i64]`, `arr_push`, indexed stores |
| `layout` | Scan joins and free them, scan through lanes, process parents, trim trailing free lanes | Same order, loops, vector state and running maximum (`out_base` is an extra local used only by invariants) |
| Packed output | One `Vec::with_capacity(10*n+2*p)`, push fields, patch placeholders | `vec_new` + `vec_reserve` (same capacity), `vec_push`, patch with `replace` |
| Width and color | One max scan then a cap; one remainder | Same, no allocation |

## Intent, bug, and accident

- HEAD uses lane and color zero. Lane zero is reserved while a provided HEAD is pending, even if that OID never occurs. With no HEAD, lane zero is available immediately.
- Join lanes are cleared before outgoing parents are resolved. The first parent always inherits the commit lane and color. Later parents search state as modified by earlier parents of the same commit. Repeated parent OIDs can therefore emit repeated outgoing pairs. A repeated HEAD can overwrite an active lane that was emitted as through on that row. These are preserved source behaviors.
- The last row sets `ends` when `more` is false even when no lanes continue. Width caps of zero and below use the source formula.
- The array snapshot and temporary used-lane array in TypeScript are allocation details. Both ports clear the joins during the first pass and track the maximum as they emit pairs.

| Known difference | Spec judge |
|---|---|
| JavaScript rounds some i64 color inputs before taking the remainder. | For colors that cannot be represented exactly as a JS Number, `spec_judge` uses the exact integer modulo 8. Other fixtures use the Node output. |

## Results (2026-12-05, PC Linux lane)

- Cases: 3,099 fixtures (3,019 layouts including 3,000 random DAGs, 35 widths, 45 colors): 0 differences for hand Rust and Pruv, on rs/rust and rs/llvm.
- Mutants: 10 of 10 killed (3 rejected by verification: color modulus, width gap, head reservation; 7 by the judge).
- Perf smoke only ("smoke, PC Linux"; not a gate, owed to REMEAS-2), Pruv / hand:

| Cell | rs/rust | rs/llvm | Allocs hand / Pruv (rs/rust, rs/llvm) |
|---|---|---|---|
| layout L | 1.021 | 1.034 | 3/3, 3/1 |
| layout M | 1.015 | 1.076 | 11/11, 11/11 |
| graph_width L | 0.999 | 1.001 | 0/0, 0/0 |

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-10 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 6.6-20.8 at run start (loaded: 4 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | layout L | 1.025 (1.018-1.034) | over hand in every run |
| rs/rust | layout M | 1.021 (1.005-1.031) | over hand in every run |
| rs/rust | graph_width L | 1.000 (0.999-1.003) | noise band (under median) |
| rs/llvm | layout L | 1.017 (1.009-1.030) | over hand in every run |
| rs/llvm | layout M | 1.046 (1.044-1.066) | over hand in every run |
| rs/llvm | graph_width L | 0.998 (0.993-1.004) | noise band (under median) |

## Perf (PC Linux, REMEAS-9, K=5) — superseded by REMEAS-10 below

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 1.5-9.0 at run start (loaded: 1 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | layout L | 1.010 (0.987-1.054) | noise band (over median) |
| rs/rust | layout M | 1.004 (0.994-1.051) | noise band (over median) |
| rs/rust | graph_width L | 1.001 (0.996-1.028) | noise band (over median) |
| rs/llvm | layout L | 1.029 (1.024-1.049) | over hand in every run |
| rs/llvm | layout M | 1.052 (1.032-1.063) | over hand in every run |
| rs/llvm | graph_width L | 1.000 (0.992-1.002) | noise band (under median) |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 1.1-1.7 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | layout L | 1.009 (0.980-1.060) | noise band (over median) |
| rs/rust | layout M | 1.023 (0.958-1.059) | noise band (over median) |
| rs/rust | graph_width L | 1.000 (1.000-1.000) | at or under hand |
| rs/llvm | layout L | 1.027 (0.993-1.050) | noise band (over median) |
| rs/llvm | layout M | 1.030 (1.020-1.059) | over hand in every run |
| rs/llvm | graph_width L | 1.000 (1.000-1.001) | noise band (under median) |
