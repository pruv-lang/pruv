# clipscene: capture-board scene selection

Port of Lair `8bd72631`. The renderer source is `src/renderer/clip-recorder.ts` and
the exported frame limit comes from `src/shared/board-video.ts:11`.

| Entry | Pinned lines | Result |
| --- | --- | --- |
| Constant functions | renderer 29–41, shared 11 | Compare dimensions 96×54, cell difference 24, change count 6, gaps 500/5000 ms, pool 24, slices 6, final frames 8 |
| `trim_plan` | renderer 130–145 | One index to drop or -1. The caller repeats after each deletion. Equal gaps retain the first pair and equal scores drop its first member. |
| `select_plan` | renderer 148–164 | Scene indexes in stable time order. Endpoints take priority, followed by the best scene in each time slice and then remaining scenes by score and time. |
| `frame_score`, `candidate_kind`, `candidate_score` | renderer 193–203 | Gray byte output, changed-cell count, and the decision and score for a candidate. Kind -1 means no candidate. |
| `poster_pick` | renderer 226–227 | First positive maximum, first start, first frame, or -1 for an empty input. |

Frames use parallel `i64` slices. Kind codes 0, 1, 2 and 3 mean start, change,
interval and end. The host owns MediaRecorder, canvas/video reads, timers,
`performance.now()`, buffer swapping, the `encoding` flag and repeated trim
calls. Hand Rust and Pruv use the same loops, types, slice borrows and allocation
points. Pruv spells generic vector access and growth with `vec_get` and
`vec_push`, uses `replace` for writes to the chosen flags and uses `swap` for
adjacent element moves. Pruv's byte-slice reads are exposed as `i64` and use an
explicit `u8` conversion at the typed gray helper boundary.

## Inline source excerpts

Renderer lines 193–203:

```ts
    let score = 0;
    for (let index = 0, pixel = 0; index < current.length; index += 1, pixel += 4) {
      const gray = (data[pixel]! * 77 + data[pixel + 1]! * 150 + data[pixel + 2]! * 29) >> 8;
      current[index] = gray;
      if (hasPrevious && Math.abs(gray - previous[index]!) >= CELL_DIFF) score += 1;
    }
    [previous, current] = [current, previous];
    hasPrevious = true;
    if (encoding) return;
    if (score >= CELL_COUNT && ms - lastCandidateMs >= CANDIDATE_GAP_MS) void begin(ms, 'change', score);
    else if (ms - lastCandidateMs >= INTERVAL_MS) void begin(ms, 'interval', 0);
```

Renderer lines 226–227:

```ts
      const best = kept.reduce<ClipFrameData | null>((top, frame) => (frame.score > (top?.score ?? 0) ? frame : top), null)
        ?? kept.find(frame => frame.kind === 'start') ?? kept[0] ?? null;
```

## Known differences

- The host's elapsed times may contain fractional milliseconds. The port
  accepts integer milliseconds. For integer `ms` at all six slice boundaries
  and their adjacent integer values with `d` in `1..700000` inclusive,
  JavaScript's `Math.floor(ms / (d / 6))` equals `Math.floor(ms * 6 / d)`.
  The judge checks all 12,600,000 boundary points and exercises pinned selection
  using fixed and seeded random durations. Negative timestamps are excluded
  from slice selection. Durations below 1 use 1.
- The port keeps at most eight start/end entries, in input order during
  admission, when more than eight occur. TypeScript retains every start/end
  entry. The recorder produces at most one start and one end.
- Trim still sorts by the original timestamps. Gap arithmetic clamps each
  timestamp to `0..=2^40` before subtraction. Real elapsed times are in
  `0..600000` ms. A separate BigInt spec judge covers the cap and out-of-range
  timestamps, including the extremes of `i64`.

## Contracts

- Constants return exact values. Trim must return -1 at length 24 or below.
  Above that limit a missing result implies there are fewer than two eligible
  frames. Any returned index is in range and names a change or interval
  candidate on the host's kind domain.
- Selection guarantees at most eight valid, distinct indexes in nondecreasing
  timestamp order. For inputs of length at most eight it returns every frame.
  The attempted exact-eight postcondition for larger inputs was removed after
  the solver canceled on the selected-flag count and the final length. The
  judge checks the complete selection in that branch. For more than eight
  inputs the proven postconditions alone would also admit an empty result.
- Frame scoring pins every gray byte, the score bounds, the zero result without
  a previous frame and both extremes of the difference threshold. The decision
  and candidate score contracts pin every branch, including equality at both
  gaps and the scene-change threshold.
- Poster picking guarantees an in-range result for nonempty inputs and pins
  the first positive maximum or the start/first-frame fallback.

## Running

Use Rust, Clang, Z3, Node 22.13 or later and an existing `pruvc-rs` compiler.
`PRUVC_RS`, `RUSTC` and `PRUV_CLANG` can select tools. From the repository
root:

```sh
python3 bench/l3/clipscene/run.py --lair-copy /path/to/pinned/lair
python3 bench/l3/clipscene/run.py --only hand --lair-copy /path/to/pinned/lair
python3 bench/l3/clipscene/run.py --only cases --lair-copy /path/to/pinned/lair --seed 77 --random 2000
python3 bench/l3/clipscene/run.py --only mutants --lair-copy /path/to/pinned/lair
python3 bench/l3/clipscene/run.py --only perf --rounds 5
```

The Lair copy must hold both source files at their original relative paths.
Without that option the runner extracts both files with `git show` from
`/Users/spica4345/Projects/lair` into a temporary copy. The judge hashes every
extracted line before Node strips the TypeScript types and evaluates the
excerpts. The recorder module and its imports are never loaded. Trim drops
are compared in order using original input indexes, including repeated drops.

The default runs cases, six source mutants and a timing smoke test on both
verified backends. Timing alternates hand and Pruv per round, uses
`black_box` on matching call shapes, and prints ns/call. `select_plan M` uses
24 frames and `frame_score L` uses a 96×54 RGBA input with previous gray bytes.
Timing has no pass threshold.

## Status

- PC Linux, seed 1 with 500 random trials: 4,166 cases per lane (4,156 TypeScript, 10 spec), zero differences for hand Rust and both Pruv backends.
- Seed 77 with 2,000 random trials (Mac): 16,166 cases per lane, zero differences.
- Both backends verified and built, and each caught six of six mutants: the verifier caught the difference threshold, gray weight and poster tie; the judge caught the trim pair tie, trim drop tie and slice clamp.
- Smoke only (PC Linux, three rounds, median Pruv/hand): `select_plan M` 0.80x rs/rust and 0.77x rs/llvm, `frame_score L` 0.66x rs/rust and 0.68x rs/llvm. No cell is over 1.0x. These are not accepted performance numbers; a counted measurement is owed to REMEAS-n.

## Perf (PC Linux, REMEAS-7, K=5)

Measured 2026-12-06 on main 24a2956d, perf mode of run.py with 15 rounds; WSL 1-min load 2.1-2.2 at run start. Ratio = Pruv / hand,
median (min-max) of the per-run ratios. These numbers replace the earlier smoke figures above.

| back end | cell | ratio | verdict |
|---|---|---|---|
| rs/rust | select_plan M | 0.855 (0.846-0.870) | at or under hand |
| rs/rust | frame_score L | 0.851 (0.837-0.852) | at or under hand |
| rs/llvm | select_plan M | 0.752 (0.751-0.772) | at or under hand |
| rs/llvm | frame_score L | 0.864 (0.851-0.875) | at or under hand |
