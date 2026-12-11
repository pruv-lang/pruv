# LMAP-AID: successful relay capture cadence

`relay_delay` chooses the delay after a successful relay response. The caller
resets the same-frame count on a new image, increments it on an unchanged
response, consumes the fast flag and schedules or decodes the next frame.
The scalar leaf owns only the decision. Capturing, decoding, scheduling and
failure retries belong to the caller.

The fast branch returns 30 ms before inspecting count or age. With a changed
frame, an age below 2,000 ms (including clock rollback) selects 40 ms. Exactly
2,000 ms and older select 150 ms. Counts 1 to 4 yield 100, 200, 400 and 800 ms.
Counts from 5 onward yield 1,000 ms before any shift is attempted. Signed
timestamps are bounded by the JavaScript Date domain. Subtracting the two
endpoints fits in i64, and any lost JS precision at large differences cannot
change the comparison at 2,000. The contract proves every delay branch and
bounds the result to 30–1,000 ms. Time and auxiliary space are O(1) with no
heap allocation.

```sh
python3 bench/l3/relaycadence/run.py --lair /path/to/lair --show-shape
python3 bench/l3/relaycadence/run.py --lair-copy /path/to/pinned-source-tree
```

The judge verifies the full pinned blob or source copy before executing the
original expression and constants with a controlled clock. It compares
28 fixed and 20,000 seeded inputs against the independent hand Rust and
verified release Rust and LLVM, with four mutations of the original expression.
The seed is `0x41494401`. The harness supplies preconditions to the verified
entries built with `--trust-callers`.

The Rust source and both generated leaf bodies retain scalar arguments, early
returns, one conditional subtraction and one bounded shift. LLVM's typed entry
still transports the Rust bool through an i64 and converts it back with
`icmp ne` before calling the body's bool parameter. The hand Rust entry takes bool
directly. Smoke measurements are pending native typed-entry parity.
