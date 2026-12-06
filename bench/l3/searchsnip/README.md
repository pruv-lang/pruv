# Search snippet

Ports the snippet closure from Lair commit **8bd72631** in
`src/backend/requests/search.ts`. The oracle pins `SearchSpot` (line 46),
the reach and both regexes (49–53), and `snippet` (168–232). The host provides
the match as UTF-8 byte offsets on character boundaries.

- `hand/searchsnip.rs` is the handwritten Rust port. `root.pruv` mirrors its
  `u8` byte walks, `usize` offsets, borrowed inputs, one byte mask, and three
  owned string builders. Pruv uses `i64` at built-in length and slice interfaces.
- `judge.mjs` checks the pinned lines and evaluates the stripped closure in Node.
  It compares both byte scanners with the pinned regexes on every generated
  window and checks that a split surrogate at the far end of the lead or trail
  contributes no angle delimiter.
- `harness.rs` provides the case protocol and alternating hand/Pruv smoke cells.
  `run.py` verifies, builds and links both Rust compiler backends, checks
  control flow and allocation sites, and tests four source mutants.

## Run

From this directory, set `PRUVC_RS` to a built Rust compiler and point
`--lair-copy` at a directory containing the pinned source. Node reads the file
directly. The runner keeps generated files under `work/`.

```sh
python3 run.py --only structure
python3 run.py --lair-copy /path/to/copy --only cases
python3 run.py --lair-copy /path/to/copy --only mutants
python3 run.py --only perf --rounds 7
```

The default run checks structure, cases and mutants. The smoke cells use plain
Korean text (M) and a tag-heavy full-reach window (L). Timing is owed to a
quiet remeasurement.

## Semantics and gap rows

The window widens on a split surrogate. Lead/trail and display cuts shorten.
Both implementations collapse ECMAScript whitespace across the joins and
inside the match. The mask leaves match bytes intact. The exact UTF-16 walk
contracts count non-continuation bytes and astral leads and distinguish the
adjacent astral scalar in either overshoot case. Valid UTF-8 and character-aligned
offsets define the input domain. Pruv's size precondition reserves six bytes for
the two ellipses within its string size limit.

No known output differences in that domain. Shared byte scans follow the
LMAPHS-G1 pattern. The small `finish` helper follows LMAPIQ-G2. Byte walks use
`u8` and `usize` in both implementations, so LMAPHE-S1 widening is absent.
Both backends are included in case and mutant checks.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.0-3.0 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | snippet M | 0.790 (0.783-0.819) | at or under hand |
| rs/rust | snippet L | 0.828 (0.822-0.837) | at or under hand |
| rs/llvm | snippet M | 0.780 (0.771-0.784) | at or under hand |
| rs/llvm | snippet L | 0.818 (0.800-0.829) | at or under hand |
