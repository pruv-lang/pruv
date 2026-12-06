# LMAP-MR: common memory pinning and restoration

The hand Rust and Pruv implementations port five decisions from Lair commit `b7af0679` in
`src/backend/memory-context.ts`: project retention, pin stop reason, restore route, revision
bucket, and block presence. Both implementations keep counts as `usize`. The Pruv contracts
cover every return branch, with entry ranges only for state and scope. There are no gap rows.

The host supplies facts from turn history and stores. It owns text formatting, expiry notes,
project names, version and character metadata, and error reporting. The host also owns the
version hash and its JSON-escaped plate input. The decisions do not depend on the escaped
input or hash contents.

The oracle verifies a SHA-256 per source line and runs the original TypeScript functions in
Node with stubbed host dependencies. It uses the pin and recorded state for pin outputs and
the restore text and item-list access for restore outputs. A read of the item list can
identify a rebuild even when every revision is missing. Fixed grids exercise all five
decisions. Seeded pin and restore worlds exercise their composition.

## Run

Use Python 3, Node with `stripTypeScriptTypes`, a prebuilt Rust Pruv compiler, Rust, and Clang.
Supply a copy of the pinned source at `DIR/src/backend/memory-context.ts`.

```sh
python3 run.py --lair-copy DIR --perf --rounds 3
```

Set `PRUVC_RS` and `PRUV_CLANG` to select tools explicitly. The runner verifies and builds
both backends, then compares both implementations against the same cases. It builds the
four Rust-backend Pruv mutants with verification disabled so only runtime mismatches count
as kills. `--seed` sets the random seed. `--random` sets the number of worlds for each path.
Optional smoke timing alternates lane order and reports the Pruv/hand ratio for each tiny cell.
