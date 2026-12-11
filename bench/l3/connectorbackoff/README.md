# Connector restart delay

Keep two independent scalar transitions. A current child's close resets the
delay to 5,000 ms at or after 60,000 ms of uptime. A retry schedules the old
delay and stores twice that delay capped at 300,000 ms. The host owns child
identity, clocks, down periods, timer state, and launch. A direct spawn
failure reaches the retry without a healthy-close reset.

The port takes a signed elapsed time and delays in 5,000..=300,000 ms.
Both operations take constant time and space with no core allocation.

`python3 bench/l3/connectorbackoff/run.py --lair /path/to/lair --show-entries`
judges the source pinned in Git. Use `--lair-copy /path/to/pinned/tree` for
a source copy. The original callbacks and each port's adapter run with
fake clocks, timers, and children.

The checked release entry adds the delay precondition before both bodies.
For the PC Linux smoke, `--smoke` first judges the verified trusted-caller
builds. The fixture generator establishes the range, and the timing runner
requires identical linked native instructions for each tested operation.
Measurements use separate prepared batches for the reset and advancement.
