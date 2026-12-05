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
