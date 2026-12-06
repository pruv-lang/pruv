# LMAP-RF · task operation gate

This benchmark ports the pure decisions in Lair commit `5f14b25b`. The hand Rust and Pruv implementations cover operation validation, the serialized result size cap, deadline script formatting, and outcome classification. The Node oracle assembles the verbatim source excerpts pinned in `source-lines.json`. The Rust harness feeds scalar facts to both lanes and compares them with that oracle.

The host adapter in `judge.mjs` builds actual JavaScript objects for the oracle. It projects JS type and safe-integer checks, optional values, array counts and maximum item lengths, non-empty item flags, and method and site-data membership for the harness. When a required string is invalid the adapter supplies length zero, and optional fields that distinguish absence from an invalid type also carry a shape flag. String lengths and serialized result sizes are JavaScript UTF-16 code units. The hand Rust uses `usize` for lengths and positions. Byte walks use `u8` and `usize`, never `i64`; the pure entries themselves operate on scalar facts and do not need a byte walk.

```sh
export PRUVC_RS=/path/to/pruvc
python3 bench/l3/taskopsgate/run.py --stage-lair bench/l3/taskopsgate/.lair
python3 bench/l3/taskopsgate/run.py --lair-copy bench/l3/taskopsgate/.lair --only cases
python3 bench/l3/taskopsgate/run.py --lair-copy bench/l3/taskopsgate/.lair --only mutants
```

Use Node 22.13 or newer. Staging reads the two supplied source copies and takes `src/shared/browser-site-data.ts` from the pinned commit in `LAIR_REPO` (defaults to `~/Projects/lair`). A separate `--lair-copy` can supply all three files under their original paths. Keep staged source outside commits. The extraction keeps the pinned `OpFailure` constructor in the oracle file and expands TypeScript parameter properties in memory for Node's strip-only mode.

The guard range is finite `[-2^53, 2^53]`, including negative fractions, signed zero and endpoints. Matched counts are nonnegative JS safe integers. The rs/llvm lane omits the guard cell after the compiler's LG-26 rejection. Run Linux smoke with `--only perf` and GNU `/usr/bin/time -v`. Cells are `read_op_valid` M and `outcome_of` M (one million calls each), and `guard_script` tiny (one thousand calls, rs/rust).
