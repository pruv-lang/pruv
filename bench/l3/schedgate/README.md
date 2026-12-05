# schedgate

`hand/schedgate.rs` and `root.pruv` implement the schedule decisions from
Lair commit `7ef7449c` with matching functions, branches, and allocation sites.
`pruv.json` is the Pruv manifest. `judge.mjs` runs the pinned TypeScript in
Node with a fake settle timer. `harness.rs` compares the hand and generated
Rust lanes with that oracle on the rs/rust and rs/llvm backends.

Host code stays in Lair, including `createTaskActions`, `localDay`, result
record strings, timers, and the `recoveryPolls` map. The settle oracle replays
the loop from poll zero. Polls beyond the cap use the terminal check at the
cap, the last iteration the host can reach.

Run `python3 bench/l3/schedgate/run.py` from the repository root with Node
(native TypeScript stripping), rustc, pruvc-rs, and clang available. The runner
reads the pinned source via `git show` by default. Pass `--lair-copy DIR` to
read the two original files under their Lair-relative paths instead. Set
`PRUVC_RS` or `PRUV_CLANG` to select a local tool binary.

Use `--only cases`, `--only mutants`, or `--only perf` to run a single phase.
`--random` and `--seed` control the generated cases. `--cells M --rounds 11`
times one million calls per function and lane each round. It reports median
nanoseconds, the Pruv/hand ratio, and the range of allocation and reallocation
calls per round.
