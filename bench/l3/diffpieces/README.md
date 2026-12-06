# Diff pieces

This L3 benchmark ports `planPieces`, `hunkKind`, and `chipText` from
Lair commit `85998d42`, `src/renderer/md-changes/code-diff.ts`. The Node judge
checks the two constants and three function bodies line by line and executes
those lines with `stripTypeScriptTypes`. The tokenizer, diff, HTML, DOM, and
Lair label formatter are outside this port.

| File | Purpose |
| --- | --- |
| `hand/diffpieces.rs` | Hand Rust reference and timing lane |
| `root.pruv` | Pruv port and proof contracts |
| `pruv.json` | Package manifest |
| `judge.mjs` | Pinned TypeScript oracle and wire encoder |
| `harness.rs` | Case driver and alternating timing lanes |
| `run.py` | Case generation, build orchestration, comparison, and mutants |
| `README.md` | Scope, port details, and commands |

## Running

From the repository root, with Node supporting `stripTypeScriptTypes`, Rust,
Clang, and a prebuilt `pruvc` from `pruvc-rs/target/release` available:

```sh
python3 bench/l3/diffpieces/run.py --only cases
python3 bench/l3/diffpieces/run.py --only mutants
python3 bench/l3/diffpieces/run.py --only hand --seed 42 --random 5000
python3 bench/l3/diffpieces/run.py --smoke --rounds 5
```

Set `PRUVC_RS` to select a compiler binary. The default case set includes
490 boundary fixtures and 4,000 seeded random cases. Pass `--lair-copy DIR`
to supply the pinned source tree without a Lair Git checkout. The driver
copies the source into a disposable workspace under this benchmark and
removes the copy and build artifacts on exit. With no mode flag the driver
runs cases and mutants. A mutant is killed by a proof rejection or a mismatch
against Node.

Smoke times a 100,000-item piece plan, all-add and all-del 40,000-row scans,
and 1,000,000 label calls over short ranges. Each round alternates lane order
and checks the result checksums. Inputs and outputs are passed through
`black_box`. Smoke timings were not run on the development Mac.

## Port details

Each piece stores four values in one output vector: hunk code, global first-row
index, row count, and gap flag. Both ports borrow per-field slices and walk
them using `usize` indices. They keep the same branches, vector pushes, and
allocation site. The plan preserves arbitrary negative hunk codes when context
is off and normalizes negative hunks to `-1` on the unchanged-context path.
The thresholds are private constant-returning functions. Hunk classification
scans for all-add before all-del, so the empty range is add. Kind codes are
same 0, mod 1, add 2, and del 3.

Labels are nonnegative or `-1`, with real sparse holes used by the Node
oracle. The host sentinels for holes and missing results are both `-1`.
The scan only replaces the current maximum with a larger value, which
naturally skips holes.

The plan bounds each item at 1,000,000 rows to prove the prefix-sum
arithmetic, and bounds item count by the Pruv vector length limit divided by
12. The element-wise precondition adds a linear entry scan to generated
code (LMAPGH-P1 and LMAPGE-P1). The `usize` indices avoid the signed-counter
shape noted in LMAPEH-P1.

## Perf (PC Linux, REMEAS-5, K=5) — superseded by REMEAS-9 below

Measured 2026-12-05/06, tree a7aae6ab, `bench/l3` perf mode of run.py, 15 rounds where the harness takes a round count; WSL 1-min load 9.0-10.2 at run start (loaded: 5 of 5 runs started above 8). Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier ones above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan L | 0.459 (0.445-0.473) | at or under hand |
| rs/rust | del L | 0.929 (0.910-0.983) | at or under hand |
| rs/rust | add L | 0.950 (0.931-0.954) | at or under hand |
| rs/rust | chip M | 0.928 (0.926-0.957) | at or under hand |
| rs/llvm | plan L | 0.381 (0.378-0.392) | at or under hand |
| rs/llvm | del L | 0.944 (0.916-0.979) | at or under hand |
| rs/llvm | add L | 0.926 (0.893-0.977) | at or under hand |
| rs/llvm | chip M | 1.092 (1.011-1.132) | over hand in every run |

## Perf (PC Linux, REMEAS-9, K=5)

Measured 2026-12-06 on main e764f539, perf mode of run.py with 15 rounds; WSL 1-min load 4.3-4.6 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | plan L | 0.438 (0.403-0.457) | at or under hand |
| rs/rust | del L | 0.937 (0.920-1.012) | noise band (under median) |
| rs/rust | add L | 0.923 (0.889-0.961) | at or under hand |
| rs/rust | chip M | 0.930 (0.909-0.954) | at or under hand |
| rs/llvm | plan L | 0.323 (0.255-0.354) | at or under hand |
| rs/llvm | del L | 0.928 (0.896-0.975) | at or under hand |
| rs/llvm | add L | 0.907 (0.867-0.979) | at or under hand |
| rs/llvm | chip M | 1.076 (1.045-1.144) | over hand in every run |
