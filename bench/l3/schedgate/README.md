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

## Perf (PC Linux, REMEAS-4, K=5)

Measured 2026-12-05, tree 24f89df0, `run.py --only perf --rounds 15`; WSL 1-min load 9.1-10.1 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | action_code M | 1.092 (1.021-1.149) | over hand in every run |
| rs/rust | recovery_step M | 0.989 (0.971-1.001) | noise band (under median) |
| rs/llvm | action_code M | 1.189 (1.163-1.250) | over hand in every run |
| rs/llvm | recovery_step M | 0.548 (0.532-0.631) | at or under hand |
