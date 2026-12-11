# Speech frames in a sample window (LMAP-AFW)

This bench ports `speechIn` at Lair `fc7754176`, `src/renderer/dictation.ts`
lines 238–242, using the frame size at line 31. The renderer uses this count
before deciding whether it has ten speech frames to send (lines 275 and 282).
Its quiet-point cutoff can bisect a frame (line 653). The renderer supplies
the raw flags and sample offsets. Microphone capture, flag detection, chunk
handling and sending stay in the renderer.

`speech_in(flags, start, end)` borrows the Boolean flag slice and returns
an unsigned scalar count. Sample offsets are in 0 through 1,920,000, with up
to 4,000 stored flags. Each frame represents 480 samples. The first candidate
index uses integer ceiling division, `(start + 479) / 480`. The loop checks
the exclusive sample end and then the stored flag bound. It counts only
set flags, so partial frames, empty or reversed windows, and positions
outside the flag store contribute zero.

The hand and Pruv kernels have the same input ownership, one forward loop,
two short-circuit bounds, one conditional increment, and no heap allocation.
Time is linear in the complete frames visited. Extra space is constant.
The Pruv contracts prove index and arithmetic bounds, termination, and
that the result fits within both the flag count and the number of frames
through the exclusive sample end.

## Compare the four lanes

Run from the Pruv checkout. Supply a Lair Git repository containing the
pinned commit, or use an external directory containing the exact pinned
file at `src/renderer/dictation.ts`.

```sh
python3 bench/l3/speechframes/run.py --lair /path/to/lair
python3 bench/l3/speechframes/run.py --lair-copy /path/to/pinned-lair-copy --emit-dir /path/to/empty-artifacts
```

The judge verifies the whole file's SHA-256 in both modes before cutting the
declaration and function. It checks the five briefing outputs and additional
fixed cases with explicit expected counts. It adds 20,000 seeded cases by
default (xorshift32 seed `0x240AF001`), exercising varied flag density,
boundary-adjacent sample offsets, reversed windows, and the recording cap.
The four mutation controls change the start ceiling to floor, accept partial
end frames, exclude exactly ending frames, and count quiet frames. The checked
lanes compare pinned JavaScript, independent hand Rust, and proof-checked
release Rust and LLVM.

`PRUVC_RS` can point to a release compiler built from the checkout.
`--backend` selects individual release backends. `--seed` overrides the seed,
and `--random` changes the generated case count.

## Time the inspected build

Inspect `rust/port.rs`, `llvm/port.rs`, and `llvm/port.ll` under the emitted
artifact directory before measuring. Run on a quiet Linux or macOS machine
only after confirming structural parity.

```sh
python3 bench/l3/speechframes/run.py --emit-dir /path/to/empty-artifacts --bench 9
```

The driver reuses the same checked binaries and corpus from that directory.
At least five paired runs alternate the hand and port invocation order.
Short windows include large stored slices and at most eleven candidate
frames. Long windows exercise thousands of flags with varied density.
Each timing cell uses the same decoded inputs in both lanes. Decoding is
outside elapsed time and allocation counts. The output includes elapsed
nanoseconds per call, allocations per run, additional peak live heap bytes,
and whole-process maximum RSS, with raw samples and hand-relative medians.
