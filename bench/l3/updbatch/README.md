# updbatch

LMAP-OS. `hand/updbatch.rs` and `root.pruv` implement the pure verdicts of `run`, `start`, `cancel` and `view` from
`src/backend/engine-update-batch.ts` at Lair commit `ebf521df` (126 lines): `run` ladder lines 46/48/65, `start` lines
80-85 (target filter line 84), `cancel` line 97, `view` classification lines 116-117, `appUpdatable` line 40 (the host
passes it as the `app` flag). `RESULT_STATES` (line 35) becomes the code range 2..6.

Host code stays in Lair: `randomUUID`, the `Batch` object, `deps.begin` / `cancel` / `note` / `info` / `changed`,
`await started.done`, `WireError` texts, `isEngineOn` (the host passes one on flag per engine) and the item copies in `view`.

Encoding: engines are indexes in `ENGINE_IDS` order; per-engine flags are `[i64]` slices; item state codes queued 0,
running 1, updated 2, latest 3, failed 4, cancelled 5, unverified 6; update-by codes other 0, guide 1, app 2; note code
none 0, 2..6 as states, any other positive code 7. `item_gate` returns 0 start / 1 cancelled by closing (no `changed()`)
/ 2 cancelled by engine off (`changed()` called). `batch_targets` also takes the `app` flags because line 84 ends in
`appUpdatable(id)`. `cancelling` is not an argument of `item_gate`: `cancel` already marks every queued item cancelled,
so a queued item never meets `batch.cancelling` in `run` (not reachable by the oracle).

Both lanes walk the flag slices with `usize` indexes; nothing is widened to `i64` (LMAPHE-S1).

`judge.mjs` runs the exact source lines (copied into one TypeScript file with stand-ins for the imports, asserted by
line number and hash) through fake deps. `harness.rs` compares the hand and generated Rust lanes with it on rs/rust and
rs/llvm. Run `python3 bench/l3/updbatch/run.py` from the repository root (Node with native TypeScript stripping, rustc,
pruvc-rs, clang). It reads the pinned source with `git show` by default; pass `--lair-copy DIR` (a folder holding
`src/backend/engine-update-batch.ts` at the pinned commit) on a machine without the Lair repo. `--only cases|mutants|perf`,
`--random`, `--seed`, `--rounds`.
