# Busy section timing

The scalar entries calculate elapsed whole seconds and the remaining time
to keep a displayed ring visible. They preserve floor for negative elapsed
time and the unrounded signed remaining duration. The host owns both clocks,
status updates, promise settlement and timers, including the threshold for
writing elapsed text and the decision to request a positive timeout.

Run `python3 bench/l3/busysectiontime/run.py --lair /path/to/lair --show-entries`
with the release compiler, Rust, LLVM and Node 22.15 or later. A source-only
tree at the pinned commit can be supplied with `--lair-copy`. Both modes check
the entire file before executing the pinned Busy.run against a deterministic
clock, timer queue and DOM. The judge compares binary64 results, ordered
status and class changes, pending timers and settlement. It exercises 20,000
seeded clock pairs per entry plus fixed cases and verifies four mutants.
`--smoke-after-shape` runs a Linux scalar smoke after the caller has checked
the generated functions for structural parity.
