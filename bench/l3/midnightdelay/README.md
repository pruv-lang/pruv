# Local midnight delay (LMAP-AJR)

This port computes the one-second-grace delay from two valid ECMAScript Date
timestamps. The renderer still takes the Date sample, builds the next local
midnight from that sample, determines the local date key and owns all
listeners, timer handles and callbacks. The host checks validity before
calling the native leaf. If next midnight is an invalid Date, the original
JavaScript expression still supplies the timer argument. The core uses
constant time and zero allocations.

Run `python3 run.py --lair <Lair checkout> --show-shape` with Node 26 and the
release Rust compiler. `--lair-copy <directory>` accepts the same pinned
blobs in a plain tree. The fixture clock uses the original local calendar
and date-key logic with recording event targets and timers. It compares
sampled time, set and clear calls, rerenders, outstanding handles and
listener teardown. The host admission range is checked in the harness
before it calls the proof-checked `--trust-callers` entries. Direct scalar
witnesses include reversed, equal and extreme Date pairs, with an exact
integer reference for spans outside the scheduling path.

After the judge passes and the lane shapes match, use `--bench 6` on a quiet
PC Linux lane. Allocations and peak heap cover the timed core interval. Max
RSS covers the entire benchmark process.
