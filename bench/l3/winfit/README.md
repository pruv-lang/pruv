# winfit

This benchmark ports the pure work-window geometry from Lair commit `8bd72631`,
`src/desktop/work-window-state.ts`. The Node judge checks the copied source lines
verbatim before stripping their TypeScript annotations and executing them.

| Source lines | Port |
| --- | --- |
| 23, 26 | Window cap of 12 and visible dimensions of 200 × 120 |
| 42, 44–52 | Integer coordinate range and window/slot validation |
| 54–57 | Rectangle overlap and area |
| 63–84 | First maximum-overlap area, then clamping or primary-area centring |
| 107 | Load-time map/filter/slice as an ordered plan of original indices |

The host owns Electron and screen access, JSON and file I/O, target IDs, maximized
state, the host-known filter, and restore ordering. The judge prepares flags and
rounded pixels, and the plan uses one output vector. Invalid work areas outside
the integer domain return an empty vector. This guard is part of the port's
interface. Parallel columns have equal lengths.

The source can centre a window that extends beyond the primary work area. In
that branch it uses the best-overlap area's dimensions to size the window and
the primary work area to position it. Both lanes preserve that source bug.

## Running

From the repository root, with Node supporting `node:module.stripTypeScriptTypes`,
Rust, and Clang available:

```sh
python3 bench/l3/winfit/run.py --only cases
python3 bench/l3/winfit/run.py --only mutants
python3 bench/l3/winfit/run.py --only perf
```

Without `--lair-copy DIR`, the runner reads the pinned source with `git show` under
`LAIR_REPO` (default `~/Projects/lair`). The runner builds the Rust compiler
offline. Set `PRUVC_RS` to the path of an existing compiler or `CLANG` to select
Clang. Use `--seed` and `--random` to vary the generated fixtures.
A fresh compiler build by `run.py` can hit its 600-second limit; set `PRUVC_RS`
to an already built compiler to avoid this.

## Known differences

| ID | Raw values rejected by TypeScript and accepted after host rounding |
| --- | --- |
| KD-1 | Width or height in `[99.5, 100)` |
| KD-2 | A coordinate or dimension with `100000 < abs(value) <= 100000.5` when it rounds inside the range |

The judge evaluates each KD using the reference on rounded inputs and applies
the same rule to the load-time list. Fit cases use integer work areas.

## Proof and back ends

All cells are active on rs/rust and rs/llvm. The fit contract checks the empty
and invalid cases and checks dimensions and placement against a work-area
witness for valid inputs. Proving that this witness is the first maximum-overlap
area produced `verify_unknown` for invariant preservation and the
postcondition. The Node judge checks that selection, including ties. The plan
contract proves the cap, accepted indices, strict ordering, and the empty-result
condition. The suffix-coverage invariant also produced `verify_unknown`
under the runner. The judge checks the complete selection and order.

| Back end | Fixtures per lane | Unexplained differences | Mutants killed |
| --- | ---: | ---: | ---: |
| rs/rust | 600 | 0 | 5/5 |
| rs/llvm | 600 | 0 | 5/5 |

The smoke cells alternate hand/Pruv lane order each round and report medians.
They have no acceptance threshold. Values are Pruv/hand time ratios (smoke, PC
Linux, loaded; owed to REMEAS-n).

| Cell | rs/rust | rs/llvm |
| --- | --- | --- |
| fit_bounds M (4 areas) | 0.729 | 0.958 |
| parse_window_plan M (20 windows) | 0.913 | 0.979 |

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with the harness's default round count; WSL 1-min load 1.4-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fit_bounds M | 0.916 (0.876-0.947) | at or under hand |
| rs/rust | parse_window_plan M | 0.938 (0.907-0.958) | at or under hand |
| rs/llvm | fit_bounds M | 1.178 (1.108-1.236) | over hand in every run |
| rs/llvm | parse_window_plan M | 0.985 (0.882-1.075) | noise band (under median) |
