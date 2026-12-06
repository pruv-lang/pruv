# Lair key menu

This benchmark ports the renderer shortcuts code from Lair commit `8bd72631`.
`judge.mjs` checks SHA-256 pins and compares the embedded renderer excerpts with
the pinned TypeScript line by line. It executes those excerpts with synthetic
command metadata, maps, and platform bindings. The original excerpt comments
are preserved as fixture data. The judge never loads Electron.

## Entries

- `build_table` accepts command flags, offset boundaries and a flattened key
  column. Flags encode region, web, usable, in-menu and renderer-owner as bits
  1, 2, 4, 8 and 16. The returned `Tables` record contains the source key indices
  for the direct and menu tables in insertion order. Both ports validate offsets
  before walking the rows and move concrete strings into two independent sets.
- `accel_concrete` scans UTF-8 bytes for plus separators. The JS trim set is used
  for the blocked and replaced word checks. Unreplaced words retain their bytes.
  Both ports build one mapped string before normalization and concretization.
- `commands_on` validates both key and command column lengths and borrows keys
  during each scan. It emits at most two commands in direct–menu order, with
  duplicates and the supplied command omitted. The sentinel `-1` means no
  command to omit.

`hand/keymenu.rs` and `root.pruv` use matching loops, borrowed views, owned set
keys, and allocation sites. The reachable `normalize_key`, `concrete_key`,
`menu_takes_key`, and `web_key_class` code and the Pruv contracts come from
[`bench/l3/keybind`](../keybind/README.md). The trim helper structure comes
from `bench/l3/scheduledraft`. The harness decodes the same input wire for both
ports and links to each backend's generated entry points.

## Running

Run these from the repository root. Node must support `stripTypeScriptTypes`.
The local Lair checkout is used by default. `--lair-copy DIR` takes a directory
containing the four pinned `src/` paths listed in `judge.mjs`.

```sh
repo=$PWD
export CARGO_TARGET_DIR="$repo/bench/l3/keymenu/work/target"
(cd pruvc-rs && cargo build --release)
export PRUVC_RS="$CARGO_TARGET_DIR/release/pruvc"
python3 bench/l3/keymenu/run.py --only cases
python3 bench/l3/keymenu/run.py --only mutants
python3 bench/l3/keymenu/run.py --only perf --perf --rounds 3
```

The smoke harness alternates timing order each round. It includes build M
(128 commands) and L (512), lookup M hit and miss, and accelerator M.

## Known differences

Each row has a judge assertion for the Lair result and a separate expected
port result. The default run exercises five such assertions.

| ID | Witness | Lair | Port |
| --- | --- | --- | --- |
| KD-1 | NBSP, em space, or BOM before the final `A` in `Ctrl+A` | `Ctrl+A` | None, inherited ASCII trim in normalization |
| KD-2 | `Ctrl+K` | `Ctrl+K` | None, inherited ASCII key lookup |
| KD-3 | Raw `Cmd+Q` in the macOS web build | Filtered as uncatchable | Direct table retains index 0, inherited web classification |

## Verification

| Backend | Hand | Pruv | Unexplained differences | Mutants killed |
| --- | ---: | ---: | ---: | ---: |
| rs/rust | 760/760 | 760/760 | 0 | 4/4 |
| rs/llvm | 760/760 | 760/760 | 0 | 4/4 |

Seed 2026 used 200 random iterations and covered both OS choices and desktop/web.
The first-wins mutant reverses traversal within a command's keys. The other
mutants allow menu-owned keys into the direct table, retain uncatchable keys,
and omit the menu-side same-command check. They caused 93, 11, 23 and 5
mismatches respectively on each backend.

| Public contract | Proved | Unproved |
| --- | --- | --- |
| `build_table` | Wrong offset count yields empty tables. Both output lengths are bounded by the key column length. The web menu table is empty. | An eligible first command yields a nonempty direct or menu table. Even singleton witnesses failed the loop preservation proof for set insertion. |
| `accel_concrete` | Empty input and `Meta` yield None. `A` yields Some of `A`. | |
| `commands_on` | Mismatched lengths yield an empty vector. At most two results. A matching first direct row that is not excluded stays first. | |
| Copied entries | All inherited contracts on `normalize_key`, `concrete_key`, `menu_takes_key`, and `web_key_class`. | |

## Gaps

| ID | Observation |
| --- | --- |
| Build proof | The compiler reported `cannot prove loop invariant preserved in crate::build_table` for singleton direct and menu witnesses. At a loop head, a zero set length does not establish the absence of the concrete key in the solver's membership model. The singleton proof attempt also reported `cannot prove postcondition (line 496) in crate::build_table` on the invalid-offset return path, where the helper's specification only established validity on success. This is LMAPJR-V2; the cases and mutants cover the unproved nonempty contract. |
| Index types | New traversal positions use `usize`. Pruv's `vec_get`, `subview`, char-boundary checks and the inherited `fold_eq` take `i64` positions. The inherited Pruv parser also uses `i64` byte positions and widened ASCII folding. Rust walks bytes as `u8` with `usize` positions. |
| LMAPIZ-P1 / LMAPGC-P1 | The build smoke cells exercise the generated `Vec<String>` input entry path. |
| LMAPKJ-P1 / LMAPLD-P1 | The insert-heavy build cells exercise LLVM owned-string set inserts and vector pushes. |

Both backends accepted the two-vector `Tables` entry result.

Performance is a smoke run only (PC Linux, loaded, 31 rounds), owed to
REMEAS-n. No cell is a performance gate. Figures are Pruv/hand.

| Cell | rs/rust | rs/llvm | Note |
| --- | ---: | ---: | --- |
| `build_table` M | 1.01 | 0.60 | |
| `build_table` L | 0.97 | 1.22 | LMAPKJ-P1 / LMAPLD-P1 |
| `commands_on` M miss | 1.39 | 2.38 | LMAPEK-P1 / LMAPDD-P1, rest not isolated; off any gate |
| `commands_on` M hit | 1.07 | 1.05 | |
| `accel_concrete` M | 0.80 | 0.89 | |

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 18.1-21.6 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | build_table M | 1.000 (0.990-1.020) | noise band (under median) |
| rs/rust | build_table L | 0.980 (0.960-1.010) | noise band (under median) |
| rs/rust | accel_concrete M | 0.840 (0.800-0.860) | at or under hand |
| rs/llvm | build_table M | 0.610 (0.600-0.670) | at or under hand |
| rs/llvm | build_table L | 1.160 (1.110-1.190) | over hand in every run |
| rs/llvm | accel_concrete M | 0.880 (0.870-0.930) | at or under hand |
