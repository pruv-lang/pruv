# LMAP-RF / LMAP-ADY · task operation gate

This benchmark ports the pure decisions in Lair commit `fc7754176` (`src/shared/automation-ops.ts` with `TASK_READ_LIMITS`, `src/shared/browser-site-data.ts`, `src/desktop/browser/task-ops.ts` up to `outcomeOf`). The hand Rust and Pruv implementations cover operation validation, the serialized result size cap, deadline script formatting, and outcome classification, including the length of the element name a sent click or fill reports (`Outcome::Sent(label)`, capped by `label_max`). The Node oracle assembles the source ranges that `run.py` asserts by line number and sha256. The Rust harness feeds scalar facts to both lanes and compares them with that oracle.

The host adapter in `judge.mjs` builds actual JavaScript objects for the oracle. It projects JS type and safe-integer checks, optional values, array counts and maximum item lengths, non-empty item flags, and method and site-data membership for the harness. When a required string is invalid the adapter supplies length zero, and optional fields that distinguish absence from an invalid type also carry a shape flag. String lengths and serialized result sizes are JavaScript UTF-16 code units. The hand Rust uses `usize` for lengths and positions. Byte walks use `u8` and `usize`, never `i64`; the pure entries themselves operate on scalar facts and do not need a byte walk.

```sh
export PRUVC_RS=/path/to/pruvc
python3 bench/l3/taskopsgate/run.py --stage-lair bench/l3/taskopsgate/.lair
python3 bench/l3/taskopsgate/run.py --lair-copy bench/l3/taskopsgate/.lair --only cases
python3 bench/l3/taskopsgate/run.py --lair-copy bench/l3/taskopsgate/.lair --only mutants
```

Use Node 22.13 or newer. Without `--lair-copy` the three files are read from the pinned commit in `LAIR_REPO` (defaults to `~/Projects/lair`); `--lair-copy` supplies them under their original paths. Keep staged source outside commits. The extraction keeps the pinned `OpFailure` constructor in the oracle file and expands TypeScript parameter properties in memory for Node's strip-only mode.

The guard range is finite `[-2^53, 2^53]`, including negative fractions, signed zero and endpoints. Matched counts are nonnegative JS safe integers. Run Linux smoke with `--only perf` and GNU `/usr/bin/time -v`. Cells are `read_op_valid` M and `outcome_of` M (one million calls each), and `guard_script` tiny (one thousand calls), each on rs/rust and rs/llvm.
