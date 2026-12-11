# LMAP-AIZ Restart veil exit delay

The Lair oracle is `a72d4253d93aaa32c1b320870041bf4ed9f6e91c:src/desktop/app-lifecycle.ts`,
lines 694–703 and the rollback clear block at 823–826. Both oracle modes
verify the full blob SHA-256
`6826b8731a082291a2802159b5cffc59b57e5453265a1a5b7d2df28d6d7edb7b`
before extracting code.

The pure function matches an optional binary64 send timestamp. Absence
returns 100 ms. Presence subtracts the send time from the sampled time,
subtracts that elapsed value from 1500, then takes the maximum with 100.
The contract admits both endpoints of the ECMAScript Date range and
proves the floor and the absent result. Subtraction order matters
because the difference of two Date values can exceed the safe integer
range. The entry returns one f64 and contains no allocation.

The host owns window discovery, notification, reading the clock, clearing
the state after rollback, and scheduling exit. The judge runs the pinned
host code with synthetic dependencies and confirms no clock reads on an
absent timestamp, one read per present delay, the no-window guard, and
the order of notification, timestamp capture, and rollback. It never
runs the app or schedules exit.

```sh
python3 -B bench/l3/restartveildelay/run.py --lair-git /path/to/lair
python3 -B bench/l3/restartveildelay/run.py --lair-copy /path/to/pinned/app-lifecycle.ts --show-shape
```

The judge compares all result bits in each native lane on 16 fixed and
20,000 generated cases (seed `0x41a12de1`). Fixed witnesses cover
absence, both signs of zero, equal readings, rollback,
elapsed 1399/1400/1401, long elapsed or rollback, and both orders of
the Date extremes, including an adjacent rounding witness. It kills
floor omission, the zero-is-absent branch, and reversed subtraction.

Both verified backends expose the native `Option<f64>` signature to
the Rust harness. Generated Rust retains the hand branch, float
operations, and scalar return. The public wrappers check the Date domain,
and LLVM lowers the option through a C-layout mirror and the maximum
through ordered and unordered compares. These emitted shape differences
gate timing.
