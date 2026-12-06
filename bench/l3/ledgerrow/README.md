# Migration ledger row port

The oracle comes from Lair commit `8bd72631` in `src/backend/store-migrate.ts`.

| Lair lines | Port entry | Host boundary |
| --- | --- | --- |
| 81–87 | `detail_kind` | Keep the parsed plain object on 1. Supply an empty object on 0. |
| 89–92 | `undo_present` | Include the parsed value when present, including JSON null. |
| 94–101 | `run_fields` | Convert numeric columns with `Number()` before the call. Keep the run identity, kind, state and timestamp strings in the host. The returned record includes nested counts and ended-at presence. |
| 103–113 | `item_fields` | Pass SQL non-null flags and the undo parse kind. Bits 1, 2, 4 and 8 signal target, outcome, code and undo. Empty strings are present. |
| 126–127 | `chunk_plan` | Use the returned flat half-open offset pairs to bind the IDs to SQLite in order. |
| 134–139 | `origin_fields` | Pass plain-object, string and nonempty flags. Bits 1, 2 and 4 select tool, app and display. |
| 140 | `latest_per_ref` | Map target references to arbitrary signed 64-bit IDs and pass the returned query rows in read order. Use the selected row's source fields and timestamp. |

SQLite, SQL text, `COUNT_COLUMNS`, JSON parsing and numeric conversion stay in
the host. Parse-kind helpers assign 0 to SQL NULL, 1 to a parse failure, 2 to a
plain object, 3 to an array, 4 to JSON null and 5 to any other scalar.

The judge checks the pinned lines (81-113, 116 and 123-143) individually and
executes them with Node's type stripper and VM, adding only the closing brace of
`readMemoryOrigins`. A fake database records the actual bound arguments and
returns rows in query order. The judge uses the returned map's iteration order
and unique row timestamps to recover the selected row indices.

## Contracts

The chunk contract specifies the exact pair count and both endpoints for all
pairs. Both implementations reserve the result buffer once. The latest-row
contract specifies the output length bounds, empty-input behavior, valid row
indices and inclusion of the final input row. Both Pruv backends verify these
contracts.

**Contract gap.** The latest-row contract leaves distinct-ID coverage, first
insertion order and the last-row property for each individual ID to the oracle
tests.

## Shape

Both implementations use signed 64-bit IDs, map slots and row positions:
`len` is `i64` and `Vec<usize>` is not supported (parity row P3-1), so the
returned row indices stay `i64`. Rust converts to `usize` at the indexing
boundary. The element overwrite is `replace` in Pruv, which has no `v[i] = e`
on a `Vec`, and `std::mem::replace` in the hand code.

## Running

Use Python 3, Rust and a Node version providing `stripTypeScriptTypes`. The full
run also needs an existing `pruvc` binary and the LLVM tooling used by
`supervisor/common.py`. Set `PRUVC_RS` to select a compiler.

```sh
python3 bench/l3/ledgerrow/run.py --hand-only
python3 bench/l3/ledgerrow/run.py --lair-copy /path/to/lair
python3 bench/l3/ledgerrow/run.py --only cases
python3 bench/l3/ledgerrow/run.py --only mutants
python3 bench/l3/ledgerrow/run.py --only perf --rounds 5
```

Without `--lair-copy`, the runner reads the pinned revision with `git show`.
The full run compares the oracle with both Pruv backends, runs six mutations,
and reports Pruv/hand timing ratios for medium and large latest-row inputs,
a medium chunk input and a tiny item input. Performance smoke is skipped on
macOS. Generated files are written to the port's ignored `work/` directory.

## Perf (PC Linux, REMEAS-10, K=5)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 3.0-4.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | chunk M | 0.974 (0.962-0.981) | at or under hand |
| rs/rust | item tiny | 1.008 (0.996-1.015) | noise band (over median) |
| rs/llvm | chunk M | 0.936 (0.911-0.978) | at or under hand |
| rs/llvm | item tiny | 1.000 (0.996-1.019) | noise band (under median) |
