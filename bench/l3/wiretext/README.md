# LMAP-IB wiretext

Port of `src/shared/i18n/wire.ts` at Lair `8bd72631`. Pruv base commit: `26167d4d`.

| Original | Entry |
| --- | --- |
| `isWireText` | `valid_wire` |
| `LEGACY_ARGS`, `argsOf` | `legacy_pick`, and the name lookup in `render` |
| `render`, `wireKo`, `wireLocal` | `render`, `wire_ko`, `wire_local` |

`hand/wiretext.rs` and `root.pruv` have the same structure: byte walks (`u8`, `usize` positions), lookups return indexes,
one output builder takes borrowed literal runs and argument values. The legacy table constant fns (90 keys, 101 name
pairs) were extracted mechanically from lines 52-144, in TS order; each key maps to its first position in the flat pair list.

The judge checks the copied source lines one by one, runs only those functions with a fake dictionary, `t.has` and
`uiLanguage`, and checks every key and pair with old / new names present or absent.

## Run

Needs Node 22.13+, Python 3, Rust, and Clang for the LLVM back end. `PRUVC_RS` names a built compiler (without it
`run.py` builds one, with a 600 s limit), `CLANG` names Clang.

```sh
python3 bench/l3/wiretext/run.py --lair-copy /path/to/pinned/lair --seed 1 --random 600
python3 bench/l3/wiretext/run.py --backend rust --bench 7
```

`--lair-copy` is a folder holding the pinned `src/shared/i18n/wire.ts`; without it the file is read from `LAIR_REPO`
or `~/Projects/lair`.

## Host duties and known differences

- The host classifies the outside value: `args_kind` 0 absent, 1 plain object, 2 other; `arg_kinds` (the
  `Object.values`) 0 string, 1 finite number, 2 other.
- The host does the dictionary key check and the language / Korean-fallback table lookup, and passes `known` true only
  when the chosen value is a string. `names` are unique own string property names; `values` are their JS `String`
  results in the same order. Records with accessors or non-enumerable properties stay with the host.
- `legacy_pick` returns `[0]` for a key not in the table, else `[1, pair, src, ...]`. The host takes the new name from
  `Object.entries(LEGACY_ARGS[key])[pair][0]` and the value from the original argument at `src`.
- Unpaired UTF-16 surrogates cannot be expressed in this interface. If `names` and `values` differ in length, or the
  output would pass the Pruv string limit of 2^40 bytes, `render` returns `None` (hand Rust does the same).
- On LLVM the bindings give the `arg_kinds` input as `PruvOwned<i64>` and the two fallback entries' output as
  `PruvOwned<u8>`; the harness handles both.

## Results

Smoke, PC Linux, 2026-12-05 (loaded; counted numbers are owed to REMEAS-n): 4,948 cases per lane, 0 unexplained
differences and 5/5 mutants killed on both back ends.

| cell | rs/rust | rs/llvm (two runs) |
| --- | --- | --- |
| render L | 0.90 | 1.05 / 1.04 |
| render M | 0.82 | 1.22 / 0.61 |
| legacy_pick first M | 1.04 | 0.90 / 1.34 |
| legacy_pick last M | 1.05 | 1.68 / 1.75 |
| legacy_pick missing M | 0.93 | 1.39 / 1.97 |
| valid_wire M | 1.08 | 1.37 / 1.20 |

rs/llvm `legacy_pick` last / missing are over 1.5x and stay off the gate (LMAPCD-P1 / LMAPCI-P1 literal compare,
LMAPHB-P1 entry call across objects).

## Perf (PC Linux, REMEAS-6, K=4) — superseded by REMEAS-11 below

Measured 2026-12-06, tree df12298f (main 901fe8c7 plus the lairimport harness line), `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 2.2-10.9 at run start (loaded: 3 of 4 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | render-L | 0.951 (0.932-0.961) | at or under hand |
| rs/rust | render-M | 0.996 (0.963-1.005) | noise band (under median) |
| rs/rust | legacy-first-M | 0.992 (0.977-1.023) | noise band (under median) |
| rs/rust | legacy-last-M | 1.026 (1.003-1.039) | over hand in every run |
| rs/rust | legacy-missing-M | 0.996 (0.989-1.011) | noise band (under median) |
| rs/rust | valid-M | 1.039 (1.039-1.041) | over hand in every run |
| rs/llvm | render-L | 1.137 (1.130-1.140) | over hand in every run |
| rs/llvm | render-M | 1.172 (1.159-1.179) | over hand in every run |
| rs/llvm | legacy-first-M | 1.027 (1.018-1.040) | over hand in every run |
| rs/llvm | legacy-last-M | 1.614 (1.540-1.631) | over hand in every run |
| rs/llvm | legacy-missing-M | 1.536 (1.500-1.606) | over hand in every run |
| rs/llvm | valid-M | 1.236 (1.216-1.254) | over hand in every run |

## Perf (PC Linux, REMEAS-10, K=5) — superseded by REMEAS-11 below

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 26.2-43.0 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | render-L | 0.891 (0.721-0.994) | at or under hand |
| rs/rust | render-M | 0.959 (0.842-1.103) | noise band (under median) |
| rs/rust | legacy-first-M | 0.996 (0.975-1.055) | noise band (under median) |
| rs/rust | legacy-last-M | 0.994 (0.964-1.073) | noise band (under median) |
| rs/rust | legacy-missing-M | 0.989 (0.911-1.032) | noise band (under median) |
| rs/rust | valid-M | 1.109 (1.039-1.384) | over hand in every run |
| rs/llvm | render-L | 1.053 (1.006-1.504) | over hand in every run |
| rs/llvm | render-M | 1.138 (1.127-1.483) | over hand in every run |
| rs/llvm | legacy-first-M | 1.122 (1.048-1.696) | over hand in every run |
| rs/llvm | legacy-last-M | 1.618 (1.550-1.715) | over hand in every run |
| rs/llvm | legacy-missing-M | 1.842 (1.544-1.918) | over hand in every run |
| rs/llvm | valid-M | 1.269 (1.130-1.315) | over hand in every run |

## Perf (PC Linux, REMEAS-11, K=5)

Measured 2026-12-06 on main 2437b2e7, perf mode of run.py (15 bench rounds); WSL 1-min load 1.8-2.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | render-L | 0.909 (0.904-0.915) | at or under hand |
| rs/rust | render-M | 0.946 (0.943-0.954) | at or under hand |
| rs/rust | legacy-first-M | 0.983 (0.978-0.986) | at or under hand |
| rs/rust | legacy-last-M | 1.004 (0.984-1.011) | noise band (over median) |
| rs/rust | legacy-missing-M | 0.988 (0.983-1.002) | noise band (under median) |
| rs/rust | valid-M | 1.039 (1.039-1.040) | over hand in every run |
| rs/llvm | render-L | 1.028 (1.024-1.032) | over hand in every run |
| rs/llvm | render-M | 1.144 (1.136-1.155) | over hand in every run |
| rs/llvm | legacy-first-M | 1.054 (1.045-1.081) | over hand in every run |
| rs/llvm | legacy-last-M | 1.605 (1.573-1.669) | over hand in every run |
| rs/llvm | legacy-missing-M | 1.566 (1.544-1.622) | over hand in every run |
| rs/llvm | valid-M | 1.296 (1.281-1.314) | over hand in every run |
