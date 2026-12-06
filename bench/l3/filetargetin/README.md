# LMAP-MP: file target decisions

Ports the pure decisions of `fileTarget` from Lair commit `b7af0679` (`src/backend/file-targets.ts`, UUID regex from
`src/backend/requests/common.ts`) to hand Rust and Pruv: UUID check, workspace path check, attachment pool lookup,
and the branch decision (one result code per wire key). File system access, real path resolution, stores and error
construction stay on the host; their outcomes arrive as flags.

The oracle runs the original TypeScript in Node after every source line is checked against a pinned SHA-256, with
dependencies stubbed. `harness.rs` drives hand and Pruv with the same host logic and compares the branch code and the
session lookup stage per world. Absolute-path judgement uses the POSIX rule on both sides. Strings are UTF-8; the
attachment pool is the non-empty ids joined by `\n` (empty pool = empty string; a pool holding one empty id cannot be
told apart from an empty pool). Contract range for pool and path scans: 1,000,000 bytes per input.

## Run

Needs Node (`stripTypeScriptTypes`), Python 3, Rust and LLVM tools. `--lair-copy` names a directory holding the two
source files at the same `src/backend/...` paths (omit it to read the commit from the local Lair repo).

```sh
bash /Users/spica4345/Projects/pruv/work/gate/linuxrun.sh -C "$PWD" -- \
  'python3 bench/l3/filetargetin/run.py --lair-copy bench/l3/filetargetin/.lair-copy'
```

If the wrapper exits 90, run the inner command directly on the Mac. Delete `.lair-copy` afterwards.
`--seed` and `--random` set the seed and random world count. `--perf --rounds N` adds smoke timing (Pruv/hand ratio per
cell, alternating run order). Mutant runs include mutants the contract itself rejects; those are caught as oracle
mismatches.
