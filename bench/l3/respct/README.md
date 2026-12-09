# respct (LMAP-VS)

Lair `src/logic/resource-percents.ts` at `edf5b7659` (whole file, lines 5-32): `clampPercent`, `usedPercent`,
`memoryPercent`, `primaryGpu`, `diskUsedPercent`, `resourcePercents` — the integer percents of the resource status cell.

## Step 0 design

- `resource_percents(s: &Summary) -> Percents { cpu: Option<i64>, memory: i64, gpu: Option<i64>, disk: Option<i64> }` with
  `Summary { cpu: Option<f64>, memory_used: f64, memory_total: f64, gpu_known: bool, gpus: Vec<Gpu { busy: Option<f64> }>,
  disk_free: Option<f64>, disk_total: Option<f64> }`: only the numbers the TS reads; the host keeps the rest of
  `SystemResourcesSummary` and its GPU order (first = primary).
- `used_percent(used, total) -> f64`, `disk_used_percent(free: Option<f64>, total: Option<f64>) -> Option<f64>`,
  `clamp_percent(v) -> f64` (`Math.max(0, Math.min(100, v))`, written as compares so `-0` gives `+0` as in JS).
- `Math.round` is JS rounding (ties toward +infinity, `0.49999999999999994` gives 0): hand `js_round`, Pruv `f64_round`
  (R-6z1-14). The cell is `i64`, so `-0` is 0.
- Differences from hand, all language gaps (rows in `work/lgapplan/GAPS.md`, LMAPVS-*):
  - Pruv `Summary` has no `gpus` field; `resource_percents(s: Summary, gpus: Vec<Gpu>)` (Rust `&Vec<Gpu>`): an f64
    field and a Vec in one entry param record is `type/entry_signature` (LMAPPLAN111-G2). The harness converts.
  - rs/llvm: `Option<f64>` is `codegen/unsupported_type` (LMAPPLAN103-G1, GAPFIX-15 follow-up), so `run.py` builds
    rs/llvm without the `@LLVM_LEFT` block (`disk_used_percent`, `resource_percents`) and judges only the `U`
    (`used_percent`) cases there; the `P` / `D` cases and the `resource_percents S` smoke cell are off-gate on rs/llvm.
  - Code reads `gpus[0]` as `vec_get::<Gpu>(gpus, 0)` (indexing a `Vec` is contract-only).

## Known differences (KD)

- NaN / infinite inputs are outside the judged domain. What the host can send: `cpuPercent` is `round1` of a value
  clamped to 0-100 or null (sample.ts:28); GPU `busyPercent` is 0-100 or null, except the Mac reader's
  `clampPercent(Number(busy))`, which is NaN for a non-numeric ioreg value (gpu-mac.ts:15). There TS gives a NaN cell
  (JSON `null`); the port's clamp gives 0 for NaN and the `i64` cell cannot hold NaN. Byte counts are finite.
- `cpu` / GPU `busy` must be within ±2^52 for the `i64` cell (Pruv `requires`; hand casts with `as`).

## Oracle

Lair's own code: `run.py` checks the SHA-256 of `resource-percents.ts:5-32` at `edf5b7659`, and `judge.mjs`
type-strips and imports it as a module. Floats go over the wire as bit patterns. The judge also checks `memoryPercent`
and `primaryGpu` against the summary. Ops: `U` used_percent, `D` disk_used_percent, `P` resource_percents (round edges,
range ends, zero / negative / tiny totals, null fields, unknown or empty GPU lists). Fixed grids plus seeded random rounds.

## Run

Needs Node 22.13+, Rust, a built `pruvc` and clang. Lair defaults to `~/Projects/lair` (`LAIR_REPO`, read with
`git show edf5b7659:<path>`) or `--lair-copy DIR` holding `src/logic/resource-percents.ts` at the pinned commit.

```sh
python3 bench/l3/respct/run.py --only cases --seed 1 --random 10000
python3 bench/l3/respct/run.py --only mutants
python3 bench/l3/respct/run.py --smoke --k 5 --rounds 3
```

## Results (PC Linux, linuxrun slot 1, 2026-12-09)

- Cases: 15981 (`P` 10168, `D` 2824, `U` 2989; 10000 seeded random rounds, seed 1), 0 differences on hand and rs/rust;
  rs/llvm judged the 2989 `U` cases, 0 differences (`P` / `D` off-gate, see above).
- Mutants: 10 of 10 killed (2 by the verifier, 8 by cases).
- Smoke (`--release`, K=5 x 3 rounds; ratio to hand time, allocs and peak heap 0 on every cell):

| cell | hand ns | rs/rust | rs/llvm |
|---|---|---|---|
| resource_percents S (8 GPUs, 1e7) | 111259242 | 1.197x | off-gate |
| used_percent S (1e7) | 9672884 | 1.018x | 1.016x |
| max RSS | 1966080 B | 1.000x | 1.000x |

Smoke only; the cells over 1.0x are GAPS rows LMAPVS-P1 / P2, owed to REMEAS-n.
