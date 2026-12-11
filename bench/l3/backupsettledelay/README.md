# Backup settle delay

`remaining_delay` computes the timer argument from one shared origin in constant
time and preserves binary64 subtraction order and positive zero. The verified
contract covers the result bits and NaN classification without a caller
precondition. Timer registration, clock reads, promise settlement, timer
identity and cleanup, abort and retirement, and job reporting remain in Lair.

Use `python3 -B run.py --lair /path/to/lair --show-entries` with a release
`pruvc-rs`. The runner pins the full Lair blobs at the recorded Git revision,
then compares scalar results and virtual-timer effects on the pinned JS, hand
Rust, verified Rust and verified LLVM. `--lair-copy` validates the same hashes
against a directory containing the two pinned files under their source paths.
The fixture generator uses seed `0x9ae04b17`.

After checking structure, pass `--smoke-after-shape --rounds 6` on a quiet
Linux host with GNU time. Timed calls use prepared inputs and consume every
result bit. Clock reads, timers and promise effects are outside the measurement.
