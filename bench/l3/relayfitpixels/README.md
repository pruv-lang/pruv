# Relay fit pixels

`fit_scale` selects the smaller binary64 viewport-to-source ratio.
`fit_extent` multiplies by that shared scale, floors and clamps to one pixel.
Both entries are constant-work scalars with exact contracts on the source's
positive finite dimensions. Lair owns DOM measurement, the natural-size and
intrinsic-size selection, CSS formatting and all redraw effects.

Use `python3 -B run.py --lair /path/to/lair --show-entries` with a release
`pruvc-rs`. The runner pins the full Lair blobs at the recorded Git revision,
including the source of `relayViewport`. It compares scalar results and DOM
effects on the pinned JS, hand Rust, verified Rust and verified LLVM.
`--lair-copy` validates the same hashes against a directory containing the two
pinned files under their source paths. The fixture generator uses seed
`0x8f047131`.

After checking structure, pass `--smoke-after-shape --rounds 6` on a quiet
Linux host with GNU time. Each timed frame computes one scale and two extents
from prepared numeric inputs and consumes all three results. CSS and paint
are outside the measurement.
