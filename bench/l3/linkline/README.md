# Link prefill line benchmark (LMAP-RG)

This bench checks the pure link-prefill line plan, pane key construction and
prefix check, and hold decision from Lair commit `5f14b25b`. The hand Rust
implementation walks bytes as `u8` and uses `usize` for positions, never `i64`.

- `hand/linkline.rs` and `root.pruv` implement the decisions independently.
- `harness.rs` decodes the hex-token protocol, converts the Pruv ABI result into
  a Rust plan, and measures time, allocation calls, and peak live heap.
- `run.py` checks the pinned source lines in `source-lines.json`, extracts them
  into an import-free module for `judge.mjs`, builds both backends, and compares
  each implementation against Node.

Run from this directory with Node 22.13+ (with `stripTypeScriptTypes`), Python 3,
Rust, clang, and the compiler set in `PRUVC_RS` or built under the repo's
`pruvc-rs/target/release`.

```sh
python3 run.py --stage-lair .stage
python3 run.py --lair-copy .stage --only cases
python3 run.py --lair-copy .stage --only mutants
```

Without `--lair-copy`, the runner uses the adjacent read-only source snapshot.
The default seed and 1,024 random strings can be changed with `--seed` and
`--random`. Use `--only perf` on Linux with GNU `/usr/bin/time -v` for peak RSS
and alternating hand/Pruv rounds. See NOTES-GAPS.md (`pruv-internal/notes/bench/l3/linkline/NOTES-GAPS.md`) for the ABI
adaptation and smoke cells.
