# Lair expiry text and scheduling

This benchmark ports the pure decisions from Lair
`5f14b25b:src/renderer/expiry-ui.ts`. It covers the expired and timed
predicates, expiry choice resolution, custom date/time field parsing, remaining
time buckets, scheduler constants, refresh due times, and the next text change.

- `hand/expirytext.rs` is the Rust reference. Hand Rust walks bytes as `u8`
  with `usize` positions and never widens those bytes or positions to `i64`
  (LMAPHE-S1).
- `root.pruv` holds the decisions. Like hand Rust, the minute and hour buckets
  carry their `usize` count as an enum payload (LMAPRC-G1 re-port).
- `judge.mjs` checks each pinned line in `lair-lines.json` against the source
  copy before executing those lines in a Node VM module under `TZ=UTC`.
  Synthetic CommonMemory items and localization stubs expose the bucket results.
- `harness.rs` converts the fixture inputs to Rust arguments and checks the
  results. It also runs the smoke timing and allocation counts. `run.py` builds
  the harness, links the LLVM lane with `tests/llvm_lto.py`, and drives all modes.

The host supplies valid timestamp inputs for the bucket and text-boundary
entries, the rounded local-midnight day difference, and the next local
midnight. For resolution, the host derives both end-of-day inputs from
`picked_at.unwrap_or(now)` at 23:59 local time. The entry selects the same
base for the fixed-hour and fixed-week choices. The host uses the parsed
custom fields to construct its local Date and supplies the epoch milliseconds
and round-trip validity. Text formatting, DOM, timer setup, and skew state
are host responsibilities. The proof contracts use signed epoch milliseconds in
the range ±4,000,000,000,000,000 where the entries do timestamp arithmetic.

## Run

From the worktree root with a current Node supporting `stripTypeScriptTypes` and
`SourceTextModule`, use the staged `_lair` or point `--lair-copy` at a checkout
or copy containing the pinned source. The run script defaults to the staged
copy. The path is the Lair root, which contains `src/renderer/expiry-ui.ts`.

```sh
python3 bench/l3/expirytext/run.py cases --lair-copy bench/l3/expirytext/_lair
python3 bench/l3/expirytext/run.py mutants --lair-copy bench/l3/expirytext/_lair
python3 bench/l3/expirytext/run.py perf --rounds 7
```

The runner uses `PRUVC_RS` if set, then looks for the benchmark-local compiler
and the worktree's release compiler. To build a compiler entirely inside the
benchmark directory, run the following from the worktree root.

```sh
bench="$PWD/bench/l3/expirytext"
mkdir -p "$bench/.build"
TMPDIR="$bench/.build" CARGO_TARGET_DIR="$bench/.build/target" \
  cargo build --release --manifest-path pruvc-rs/Cargo.toml --bin pruvc
```

See NOTES-GAPS.md (`pruv-internal/notes/bench/l3/expirytext/NOTES-GAPS.md`) for backend coverage and smoke results.
