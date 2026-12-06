# LMAP-QV: delegation row plan and keep records

Ported from Lair `5f14b25b`, `src/backend/store-delegations.ts`: row preparation, settled state and transitions, title/result truncation, removed-record projection, JSON object test and prune target selection. JSON parse/serialize, fingerprints and SQL stay in the host. The prune plan returns positions in stored row order; with no keep group it applies the session header test, with an empty group the id-absent test.

- `hand/delrowkeep.rs` provides borrowed rows and strings, `Settled`, an optional previous row, nested removed records and prune positions. Hand Rust walks bytes as u8 / usize, never i64 (LMAPHE-S1).
- `root.pruv` provides state checks, transitions, prefix length, object and row tests and removed-record field selection. At the test boundary Rust assembles composite rows and records. Row preparation is supplied by the host in both comparisons; the prune search and the nested removed-record walk are shared Rust (see GAPS).
- `judge.mjs` uses functions of the hash-pinned source and a test DB. `harness.rs` passes host input and prints comparable JSON.

## Run

From the repo root; needs Node 22.18+, Rust and a built rs compiler.

```sh
python3 bench/l3/delrowkeep/run.py --only cases
python3 bench/l3/delrowkeep/run.py --only mutants
python3 bench/l3/delrowkeep/run.py --only perf
```

`PRUVC_RS`, `RUSTC`, `CLANG` select executables. `--lair-copy DIR` takes a directory holding `src/backend/store-delegations.ts` or `store-delegations.ts`. Without it the delegated copy is used, then the commit in `LAIR_REPO`. `--seed` and `--random` shape generated cases, `--rounds` the perf repeats. Perf prints time and max RSS and is a smoke only. Build the compiler with `cargo build --manifest-path pruvc-rs/Cargo.toml --release --bin pruvc` if missing.

## Known differences

- KD-1. Title and excerpt count UTF-16 units as TS does. If the limit falls inside a surrogate pair, the prefix is kept up to the previous UTF-8 representable boundary. The judge checks both the original output and the spec output with the cut high surrogate removed.
