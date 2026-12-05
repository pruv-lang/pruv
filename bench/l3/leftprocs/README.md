# Leftover processes

This benchmark ports `selectLeftovers` and `summarizeLeftovers` from
`src/backend/system-resources/leftovers.ts` at Lair commit `85998d42`.

| Piece | Role |
| --- | --- |
| `hand/leftprocs.rs` | Hand-written Rust reference port |
| `root.pruv`, `pruv.json` | Pruv port, contracts, and manifest |
| `harness.rs` | Line-protocol runner and performance cells |
| `judge.mjs` | Pinned TypeScript oracle, boundary cases, and seeded random cases |
| `run.py` | Build, differential tests, mutation checks, and timing driver |

## Running

Use a built `pruvc-rs`, Rust, Clang, Python 3, and a Node version that
provides `stripTypeScriptTypes`. Run from the Pruv checkout:

```sh
python3 bench/l3/leftprocs/run.py
python3 bench/l3/leftprocs/run.py --only cases --random 2000 --seed 1
python3 bench/l3/leftprocs/run.py --only mutants
python3 bench/l3/leftprocs/run.py --only perf --rounds 5
```

Set `PRUVC_RS` to select a compiler binary and `PRUV_CLANG` to select
Clang. The cases and performance checks use both `rs/rust` and
`rs/llvm`. Mutation checks use `rs/rust` and count a verification
rejection or an oracle disagreement as a kill. Use
`--lair-copy /path/to/lair-copy` to read the pinned source from another
tree. The judge checks the Git blob SHA-1 and the 47-line source length.
It passes its own Node PID to the runner for self filtering.

Each input line starts with `select` or `summary`. Each column is
encoded as its length followed by its values, with booleans encoded
as 0 or 1. The scalar self PID follows the select columns. The runner
returns one JSON integer array per line.

| Step | Hand Rust | Pruv |
| --- | --- | --- |
| Input | Borrowed slices | Borrowed arrays with column and numeric preconditions |
| Membership | Three `HashSet<i64>` values | Three `HashSet<i64>` values |
| Group index | `HashMap<i64, i64>` and a next-index vector | `HashMap<i64, i64>` and an allocated next-index array |
| Group walk | Reverse index construction, then up to two forward passes per root | Same index construction and passes |
| Result | Flat row/root index pairs | Flat row/root index pairs |
| Summary | Indexed accumulation, then a two-element vector | Same accumulation and vector, with index and sum contracts |

The select contract proves even pair layout, valid and qualifying pairs,
PID uniqueness, and coverage of every eligible PID of every qualifying
root. The group index invariant identifies the first later same-group
row, or the end sentinel. The oracle checks exact pair order and which
row and root win when the same PID occurs more than once.

The select proof bounds table length times ended-root length by
2^39, so even the worst-case number of visited rows permits two vector
entries per pick within the Pruv collection limit. Root timestamps are
bounded to ±2^53 for slack arithmetic. The summary requires in-range
row indices, at most 2^20 picks, and memory values from 0 through 2^40.

The representation change is intentional. The caller encodes owner
liveness as a boolean and reconstructs the payload from the selected
indices. Reverse construction preserves the TypeScript per-group row
order. The first pass looks for a qualifying witness at or before
`endedAtMs + 2000`. Once it finds one, the second pass can also pick
later eligible rows. The first qualifying occurrence of a PID supplies
both indices, including when duplicate PID rows have different payloads.
The ports use bounded integers and sum exactly. TypeScript uses
`Number`, which may round timestamps, slack arithmetic, or sums outside the safe
integer range.

`select_L` measures one call with 100,000 rows and 1,000 ended roots.
`select_M` measures 10,000 calls with 500 rows and 20 ended roots.
Inputs are prepared before timing, and each cell alternates lane order
by round. The driver reports median time for the full batch per lane.

## Perf (PC Linux, REMEAS-3, K=5) — superseded by REMEAS-4 below

Measured 2026-12-05 on tree b8655471, `run.py --only perf` with 15 rounds per run; WSL 1-min load 10.6-31.5 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These counted numbers replace the earlier Mac and smoke numbers above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | select_L median ms | 0.992 (0.944-1.024) | noise band (under median) |
| rs/rust | select_M median ms | 0.992 (0.975-1.221) | noise band (under median) |
| rs/llvm | select_L median ms | 1.150 (1.110-1.191) | over hand in every run |
| rs/llvm | select_M median ms | 1.162 (0.992-1.197) | noise band (over median) |

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 0.9-1.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | select_L median ms | 1.017 (1.005-1.019) | over hand in every run |
| rs/rust | select_M median ms | 0.989 (0.986-0.998) | at or under hand |
| rs/llvm | select_L median ms | 1.128 (1.101-1.178) | over hand in every run |
| rs/llvm | select_M median ms | 1.111 (1.082-1.149) | over hand in every run |
