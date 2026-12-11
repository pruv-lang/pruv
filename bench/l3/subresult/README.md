# Sub-session result decisions

LMAP-TK / LMAP-AEL. Hand Rust and proof-checked Pruv are compared with the
whole-blob SHA-256 pinned at Lair `fc7754176` for
`src/backend/sub-sessions.ts`. The judge executes the original result,
delivery, delegation owner, parent link, path, place and chain-hold cuts.

The host resolves child turns and parent turns by key. Delivery origin
reads the child sender, parent and chain IDs, and the optional owner
sender and scheduled flag. Qualifying human-linked results leave the
approval fold unchanged. The highest chain count chooses the delivery
origin independently, with the earliest eligible row winning a tie.

Delivery start takes separately scripted approvals for the ordinary sender
lookup, session lookup, given AI recovery and matching legacy restart
owner. Given AI recovery takes priority. The session caps the recorded
approval before the owner, resumer and result folds. The judge checks
the source's `approvalFor` arguments in order, including the undefined
argument for recovery, and compares the compiled branch's selected
argument. It also compares the whole held queue, including preserved
metadata, after applying the lane's chain-hold membership result.

Result prose and pruning, approval lookup effects, path resolution, and
project lookup belong to the host. Paths use normalized POSIX inputs.
The clipping case uses UTF-16 units and emits U+FFFD for a lone surrogate
at the cut (KD-TK1).

## Run

Run from the repository root with a proof-capable release Rust Pruv compiler,
Node supporting `stripTypeScriptTypes` and `String.prototype.toWellFormed`,
rustc and Clang. The external copy must keep the pinned Git path under its
root. `PRUVC_RS`, `RUSTC`, `CLANG` and `LAIR_REPO` select local tools and
the optional source repository.

```sh
python3 bench/l3/subresult/run.py --lair-copy /path/to/lair-copy
python3 bench/l3/subresult/run.py --only cases --lair-copy /path/to/lair-copy
python3 bench/l3/subresult/run.py --only mutants --random 0 --lair-copy /path/to/lair-copy
python3 bench/l3/subresult/run.py --only structure
```

The default verifies both compiled lanes with 20,000 seeded fixtures and
runs the mutant checks. `--seed` and `--random` change the seeded coverage.
Build files are removed when the runner exits. The structure check reports
the legacy TK body differences separately from the matched delivery
decision bodies. The performance gate requires zero body differences
across the benchmark.
