# bench/l3/viewer — LMAP-O: terminal viewer and record bar

Lair source: `/Users/spica4345/Projects/lair` at commit `657ef63e` (657ef63e1320da98ee1498670afb17dae220bfff). run.py
extracts the judged lines from that commit (`git show`, or `--lair-copy DIR` holding `src/...` on lanes without the repo)
and asserts each occurs exactly once.

| Lair piece | Pruv (root.pruv / clock/root.pruv) | hand Rust |
|---|---|---|
| `terminal/runtime.ts` `capOf` (l301) | `cap_of(viewer: Viewer) -> i64` | `hand/viewer.rs` |
| `owed` (l304) | `owed` | same |
| `holds` (l307) | `holds` | same |
| `behind` (l310) | `behind` | same |
| `better` (l464) | `better(a, b) -> bool` | same |
| `capture/record-bar.ts` `format` (l54) | `clock` package `format(ms) -> String ! alloc` | `hand/clock.rs` |

## Run

    python3 bench/l3/viewer/run.py [--only cases|mutants|perf] [--seed N] [--random N] [--lair-copy DIR]

Output goes to `bench/l3/viewer/work/` (ignored). Needs Node 26 (imports .ts directly) and pruvc.

## Structure (hand vs Pruv)

- `Viewer` is a scalar record (kind, visible, `conn.shown` as `shown`, syncing, heldSize, unacked, snapshot, lastInput,
  attachedAt). Pruv emits an all-scalar struct as `Copy`, so hand passes it by value too. Same `if` chains, no loops,
  no allocation in the viewer helpers.
- `format`: one moved `String`, integer text pushed into it (`string_push_int`, `:`, `string_push_int_pad(_, 2)`); hand
  uses `write!` into one `String`. One allocation per call on both sides.
- Only generated extras: the contract wrapper / `__pruv_body` split of pub fns with `requires` (internal calls use the
  body). Structure diff vs hand = 0.
- `clock` is its own package so the viewer package builds on rs/llvm while `format` waits on LG-25.

## Contracts

- `cap_of`: Window iff 1 MiB, else 256 KiB. `owed`: exactly `unacked - snapshot` under `0 <= snapshot <= unacked`.
- `behind`: per branch, exactly `heldSize > 262144` (syncing) or `unacked - snapshot > 262144`: pins the strict `>`.
- `better`: each branch pinned (lastInput, then visible, then `attachedAt >`): a full tie is false.
- `format`: `len >= 4` and `':'` at `len - 3` (digit values are not modelled, SPEC R-6e-28); `format_test` is empty
  exactly outside `0..=2^53`.

## Boundary decoding (harness)

Viewer fields as 9 ints (kind 0 window / 1 desktop / 2 phone; flags 0/1). Domain: byte counts and times in `0..=2^53`,
`snapshot <= unacked` (what `ack` keeps: both clamped at 0, reduced together). `format` gets `floor(ms)`: the TS ms is
`Math.min(clip max, performance.now() - started)`, a float >= 0, and only its floor matters.

## Intent / bug / accident

- Intent: caps, strict `> 256 KiB` resume line, `better` order with the first-found viewer kept on a tie, `m:ss`.
- Accident: `format` divides a float (`Math.floor(ms / 1000)`), which could misround near 2^53 ms. Known difference
  KD-1: the judge's spec column is exact BigInt math. No case differed (0 KD-1 cells) at 657ef63e on the tested values.
- No bugs found.

## Results (2026-12-04)

- Cases: 9574 judged (boundaries + 3000 random per piece), rs/rust and rs/llvm: 0 unexplained differences. rs/llvm
  `format`: 3034 cells `wait` (LG-25, `codegen/unsupported_type` "integer text (P17)"); not worked around.
- Mutants: 12/12 killed (10 rejected by the verifier on `ensures`, `format_round` and `format_hours` caught by the judge).
- Perf (Mac, load ~13 on 10 cores: not quiet, indicative only; Pruv / hand, M=1e4, L=1e6): rs/rust better 0.45/0.45,
  viewer 0.71/1.30, format 0.98/0.97 (allocs equal); rs/llvm better 0.48/0.47, viewer 1.14/1.20 (LG-4, no
  cross-object inlining), format wait (LG-25).
