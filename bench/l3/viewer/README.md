# bench/l3/viewer — LMAP-O / LMAP-ADN: terminal viewer and record bar

Lair source: `/Users/spica4345/Projects/lair` at commit `dc75b4738`. run.py extracts 9 line ranges from that commit
(`git show`, or `--lair-copy DIR` holding `src/...` on lanes without the repo) and asserts each range's line numbers and
sha256.

| Lair piece | Pruv (root.pruv / clock/root.pruv) | hand Rust |
|---|---|---|
| `terminal/runtime.ts` `capOf` (l301) | `cap_of(viewer: Viewer) -> usize` | `hand/viewer.rs` |
| `owed` (l304) | `owed(viewer) -> usize`, `requires snapshot <= unacked` | same |
| `holds` (l307) | `holds(viewer) -> bool` | same |
| `behind` (l310) | `behind(viewer) -> bool`, same `requires` | same |
| `better` (l464) | `better(a, b) -> bool` | same |
| `capture/record-bar.ts` `format` (l54) | `clock` package `format(ms: u64) -> String ! alloc` | `hand/clock.rs` |

## Run

    python3 bench/l3/viewer/run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--lair-copy DIR]

Output goes to `bench/l3/viewer/work/` (ignored). Needs Node 26 (imports .ts directly) and pruvc. The two packages link
into one binary on rs/llvm with `--cfg pruv_shared_host="clock"` and one runtime object (SPEC, LLVM symbol prefix).

## Structure (hand vs Pruv)

- Types: `Kind { Window, Desktop, Phone }` and `Viewer { kind, visible, shown (conn.shown), syncing, held_size, unacked,
  snapshot, last_input, attached_at }`; byte counts `usize`, `Date.now()` stamps `u64`. `Viewer` is `Copy` on both
  sides. Same `if` chains, no loops, no allocation in the viewer helpers.
- `format`: one moved `String`; hand uses `write!`, Pruv the integer text builder. One allocation per call on both sides.
- `--only structure`: 0 differences (6 fns, 2 types).
- Language-forced spot (LMAPADN-G1): the builder takes `usize` (`string_push_uint`) and `i64` (`string_push_int_pad`),
  so the `u64` seconds are converted (`usize(seconds / 60)`, `i64(seconds % 60)`).

## Contracts

- `cap_of`: Window iff 1 MiB, else 256 KiB. `owed`: exactly `unacked - snapshot` under `snapshot <= unacked`.
- `behind`: per branch, exactly `held_size > 262144` (syncing) or `unacked - snapshot > 262144`: pins the strict `>`.
- `better`: each branch pinned (last_input, then visible, then `attached_at >`): a full tie is false.
- `format`: `len >= 4` and `':'` at `len - 3` (digit values are not modelled, SPEC R-6e-28).

## Boundary decoding (harness)

Case lines carry a viewer as 9 numbers (kind 0 window / 1 desktop / 2 phone; flags 0/1); harness.rs builds both `Viewer`
types from them. A row outside the domain (a field that is not a whole number in `0..=2^53`, kind above 2,
`snapshot > unacked`, or such an ms) prints `bad` there without calling either port. `format` gets `floor(ms)`: the TS
ms is `Math.min(clip max, performance.now() - started)`, a float >= 0, and only its floor matters.

## Intent / bug / accident

- Intent: caps, strict `> 256 KiB` resume line, `better` order with the first-found viewer kept on a tie, `m:ss`.
- Accident: `format` divides a float (`Math.floor(ms / 1000)`), which could misround near 2^53 ms. Known difference
  KD-1: the judge's spec column is exact BigInt math. No case differed (0 KD-1 cells) on the tested values.
- No bugs found.

## Results (2026-12-11)

- Cases (Mac): 9652 judged, 78 of them fixed, 43 outside the domain; rs/rust and rs/llvm: 0 unexplained differences,
  0 KD-1 cells.
- Mutants: 14/14 killed (12 rejected by the verifier on `ensures`; `format_round` 1598 cases and `format_hours` 641
  cases caught by the judge).
- LG-25 (no integer text on rs/llvm) is closed: `format` now runs on both back ends.

## Perf (smoke only: PC Linux, 9 rounds, M = 1e4, L = 1e6; time Pruv / hand)

| | better M / L | viewer M / L | format M / L |
|---|---|---|---|
| rs/rust, old shape | 0.60 / 0.78 | 0.59 / 0.79 | 0.62 / 0.65 |
| rs/rust | 1.43 / 1.06 | 0.74 / 0.98 | 0.66 / 0.66 |
| rs/llvm, old shape | 0.67 / 0.84 | 0.44 / 0.61 | 0.72 / 0.73 |
| rs/llvm | 0.59 / 0.64 | 0.63 / 0.73 | 0.74 / 0.75 |

Allocations and peak heap are equal in every cell (0 for the viewer lanes, one 8-byte allocation per `format`). Max RSS
is within 0.1% in every cell. Over 1.0x: rs/rust `better` M and L time (LMAPADN-P1, P2; the generated `better` has the
same statements as hand plus `#[inline(always)]`, not profiled) and rs/rust `format` L max RSS 1.001x (LMAPADN-P3).
