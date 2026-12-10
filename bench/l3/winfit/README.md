# winfit

This benchmark ports the pure work-window parsing and geometry from Lair commit
`dc75b4738`, `src/desktop/work-window-state.ts` (LMAP-ZN). The Node judge checks
each source range by line number and sha256, then strips the TypeScript
annotations from those lines and executes them.

| Source lines | Port |
| --- | --- |
| 25, 27, 30 | Window cap of 12, saved-id cap of 32, visible dimensions of 200 × 120 |
| 48, 50–56, 60 | `window_ok`, `parse_window`: coordinate range, window and slot validation |
| 57–59 | `utf16_units`, `id_ok`, `saved_ids`: the recent-target list |
| 63–66 | `overlap`, `overlap_area` |
| 72–93 | `fit_bounds`: first maximum-overlap area, then clamping or primary-area centring |
| 116 | `window_plan`: load-time map/filter/slice as ordered original indices |

`saved_ids` keeps string ids of 1 to 128 UTF-16 units and takes the last 32. A
`saved` list is returned as is. A legacy `opened` list then drops the window's own
target and appends it, so it can hold 33 ids. With neither list the result is the
target alone.

The host owns Electron and screen access, JSON and file I/O, the host-known filter
and restore ordering. It decodes the JSON type facts into `RawWindow` (two bools,
rounded pixels, `maximized`, an optional integer slot) and an `IdSource`, and drops
non-string ids. A work area outside the integer domain returns `None`.

The source can centre a window that extends beyond the primary work area. In
that branch it uses the best-overlap area's dimensions to size the window and
the primary work area to position it. Both lanes preserve that source bug.

## Structure (hand Rust vs Pruv)

| Item | hand/winfit.rs | root.pruv |
| --- | --- | --- |
| Types | `IdSource`, `Slot`, `Rect`, `RawWindow`, `Placement`, `Common` | the same six |
| Constants | `max_windows` / `max_saved` / `max_id_units` (`usize`), pixel limits (`i64`) | same |
| `window_ok`, `parse_window` | `RawWindow` -> `bool` / `Option<Placement>` | same |
| `window_plan` | `&[RawWindow]` -> `Vec<usize>`, backward count then forward push | `Vec<RawWindow>` (read only), same two loops |
| `utf16_units`, `id_ok` | byte walk over UTF-8 lead bytes | same |
| `saved_ids` | `&[String]` -> `Vec<String>`, backward count then forward clone | `Vec<String>` (read only), same loops; `own` is the clone |
| `min`, `max`, `round_half`, `clamp` | `i64` | same |
| `overlap`, `overlap_area`, `valid_rect` | `Rect` by value | same |
| `fit_bounds` | `(Rect, &[Rect])` -> `Option<Rect>` | `(Rect, Vec<Rect>)` (read only) |

Structure differences: 0.

## Running

From the repository root, with Node supporting `node:module.stripTypeScriptTypes`,
Rust, and Clang available:

```sh
python3 bench/l3/winfit/run.py --only cases
python3 bench/l3/winfit/run.py --only mutants
python3 bench/l3/winfit/run.py --only perf
```

The runner reads the pinned source with `git show` under `LAIR_REPO` (default
`~/Projects/lair`), or from `--lair-copy DIR` (layout `DIR/src/...`). The runner builds the Rust compiler
offline. Set `PRUVC_RS` to the path of an existing compiler or `CLANG` to select
Clang. Use `--seed` and `--random` to vary the generated fixtures.
A fresh compiler build by `run.py` can hit its 600-second limit; set `PRUVC_RS`
to an already built compiler to avoid this.

## Known differences

| ID | Difference |
| --- | --- |
| KD-1 | Width or height in `[99.5, 100)` is rejected by TypeScript and accepted after host rounding |
| KD-2 | A coordinate or dimension with `100000 < abs(value) <= 100000.5` is rejected by TypeScript and accepted when it rounds inside the range |
| KD-3 | An id with a lone surrogate cannot be a Rust `String`; the host keeps it out of the list the ports see |

The judge evaluates each KD with the reference on the input the ports receive.
Fit cases use integer work areas.

## Proof and back ends

All cells are active on rs/rust and rs/llvm. `window_ok` and `parse_window` state
acceptance and the copied fields. The plan contract proves the cap, that every
index is an accepted window, strict ordering, and that an empty result means no
window is accepted. It does not prove the other direction (every accepted window
among the last 12 accepted ones is listed): that invariant gave `verify_unknown`
before the re-port too, and the judge checks the complete list. `saved_ids` proves
its length bounds per source; content and order are checked by the judge. The fit
contract states when the result is `None` and checks dimensions and placement
against a work-area witness; that the witness is the first maximum-overlap area is
checked by the judge. The old `len(result) == 0 || len(result) == 4` ensures has no
counterpart with `Option<Rect>`.

| Back end | Fixtures per lane | Unexplained differences | Mutants killed |
| --- | ---: | ---: | ---: |
| rs/rust | 1305 | 0 | 11/11 |
| rs/llvm | 1305 | 0 | 11/11 |

Perf smoke (PC Linux, tree d6026917 + LMAP-ZN, 9 alternating rounds, 2026-12-10).
Time is Pruv/hand; memory is allocations per call and peak heap bytes, hand / Pruv.
Cells over 1.0x have rows LMAPZN-P1..P4 in the gap list.

| Cell | rs/rust time | rs/rust memory | rs/llvm time | rs/llvm memory |
| --- | ---: | --- | ---: | --- |
| fit_bounds M (4 areas) | 0.997 | 0 / 0 allocs | 2.935 | 0 / 1 allocs, 0 / 128 B |
| window_plan M (20 windows) | 1.010 | 3 / 3 allocs, 192 / 192 B | 2.421 | 3 / 4 allocs, 192 / 1472 B |
| saved_ids M (40 ids) | 0.949 | 36 / 36 allocs, 2013 / 2013 B | 1.061 | 36 / 36 allocs, 2013 / 2013 B |

The rs/llvm cost of the first two cells is the generated binding copying the record
Vec into a new view Vec on every call.

## Perf history: old pin 8bd72631 and old i64 shapes (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with the harness's default round count; WSL 1-min load 1.4-1.5 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | fit_bounds M | 0.916 (0.876-0.947) | at or under hand |
| rs/rust | parse_window_plan M | 0.938 (0.907-0.958) | at or under hand |
| rs/llvm | fit_bounds M | 1.178 (1.108-1.236) | over hand in every run |
| rs/llvm | parse_window_plan M | 0.985 (0.882-1.075) | noise band (under median) |
