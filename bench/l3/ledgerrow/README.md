# Migration ledger row port

The oracle comes from Lair commit `dc75b4738`, `src/backend/store-migrate.ts`:
lines 81-113 (`parseDetail` .. `toItem`, reading `MigrateRunRow` and
`MigrateItemRow`), 116 (`MemoryOriginRow`) and 123-144 (`readMemoryOrigins`).

| Lair lines | Port entry | Host boundary |
| --- | --- | --- |
| 81–87 | `detail_kept(ParseKind) -> bool` | Keep the parsed object when true, otherwise supply an empty one. |
| 89–92 | `undo_present(ParseKind) -> bool` | Include the parsed value when true, JSON null included. |
| 94–101 | `run_fields(folders, Counts, has_ended) -> RunFields` | Convert the numeric columns with `Number()` before the call. They stay `i64` (SQL numbers can be negative or large). Identity, kind, state and timestamp strings stay in the host. |
| 103–113 | `item_fields(has_target, has_outcome, has_code, ParseKind) -> ItemFields` | Pass SQL non-null flags and the undo parse kind. Empty strings are present. |
| 126–127 | `chunk_plan(n) -> Vec<Chunk { from, end }>` | Bind `ids[from..end]` to one query per chunk, in order. |
| 134–139 | `origin_fields(Option<Source>) -> Origin` | `None` when the origin is not a plain object; each `Source` field is a `Text` kind. |
| 140 | `latest_per_ref(Vec<String>) -> Vec<usize>` | Pass the target refs of the query rows in read order; the result is the selected row index per ref, in first-seen order. |

| Type | Variants / fields |
| --- | --- |
| `ParseKind` | `SqlNull`, `ParseFailure`, `Object`, `Array`, `JsonNull`, `Scalar` |
| `Text` | `NonEmpty`, `Empty`, `NotText` |
| `Source` | `tool`, `app`, `display` (`Text`) |
| `Origin`, `ItemFields` | one `bool` per field |

SQLite, SQL text, `COUNT_COLUMNS`, JSON parsing and numeric conversion stay in
the host.

## Judge

`run.py` cuts the three ranges by line number from the pinned file and checks the
sha256 of each, then `judge.mjs` runs the cut block with Node's type stripper in
a VM. A fake database records the bound arguments and returns rows in query
order; the judge uses the returned map's iteration order and unique row
timestamps to recover the selected row indices.

## Contracts

`chunk_plan` specifies the exact chunk count and both ends of every chunk.
`latest_per_ref` specifies the output length bound, empty-input behavior, valid
row indices and inclusion of the final input row. The other entries pin their
whole result.

**Contract gap.** The latest-row contract leaves distinct-ref coverage, first
insertion order and the last-row property of each individual ref to the oracle
tests.

## Shape

`hand/ledgerrow.rs` and `root.pruv` have the same types and functions in the
same order (`run.py --only structure`). The one Pruv-only helper is `own`, the
borrow signature that lets a `Vec<String>` element key a `HashMap<ref str,
usize>`. Bindings differ by back end: `ids` is `&Vec<String>` on rs/rust and
`&[String]` on rs/llvm; the harness passes `&ids` to both.

## Running

Use Python 3, Rust, clang and a Node version providing `stripTypeScriptTypes`.
The Lair repository is `LAIR_REPO` (default `~/Projects/lair`); a machine
without it takes `--lair-copy DIR` (a folder holding `src/backend/store-migrate.ts`
at the pin, e.g. made by `work/gapfix14c7/prep_lair_copy.py bench/l3/ledgerrow`).

```sh
python3 bench/l3/ledgerrow/run.py --only structure
python3 bench/l3/ledgerrow/run.py --only cases
python3 bench/l3/ledgerrow/run.py --only mutants            # add --no-verify to test the cases alone
python3 bench/l3/ledgerrow/run.py --only perf --rounds 5    # skipped on macOS
```

## Results (2026-12-11, main 2b607d59 + this port)

- cases (Mac): 6847 (59 fixed), 0 unexplained differences on hand, rs/rust and rs/llvm.
- mutants (Mac): 10 of 10 killed on both back ends (9 by the verifier, 1 by the cases); with `--no-verify` the cases
  alone kill 10 of 10.
- structure: 0 differences (8 fns, 8 types).
- perf smoke (PC Linux, 15 alternating rounds, ratio = Pruv / hand; peak heap ratio in brackets when not 1):

| cell | rs/rust | rs/llvm |
|---|---|---|
| latest M | 1.022 | 2.121 (heap 2.99) |
| latest L | 1.039 | 1.964 (heap 2.99) |
| chunk M | 0.992 | 1.119 |
| item tiny | 1.002 | 1.000 |
| origin tiny | 0.995 | 1.320 |

The rs/llvm latest-row cost is the runtime string map (40-byte entries, at most 7/16 of the slots filled); GAPS
LMAPABU-P4 / P5. The other cells over 1.0 have their own GAPS rows (LMAPABU-P1..P7).

## Perf history (PC Linux, REMEAS-10, K=5; the i64-code port of the earlier pin)

Measured 2026-12-06 on main 2e90513a, perf mode of run.py with 15 rounds; WSL 1-min load 3.0-4.1 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | chunk M | 0.974 (0.962-0.981) | at or under hand |
| rs/rust | item tiny | 1.008 (0.996-1.015) | noise band (over median) |
| rs/llvm | chunk M | 0.936 (0.911-0.978) | at or under hand |
| rs/llvm | item tiny | 1.000 (0.996-1.019) | noise band (under median) |
