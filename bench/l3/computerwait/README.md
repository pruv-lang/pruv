# Computer command wait budget (LMAP-AHH)

The switch-computer and open-window consumers both choose a 7,000 ms limit.
The host takes an optional deadline and reads the clock exactly once when
present. The pure entry matches the optional reading and applies the 1,500 ms
margin, lower clamp and upper clamp. Neither side allocates or starts a timer.

Ordinary application deadlines are epoch milliseconds, but
`src/logic/screen-command-call.ts:15–16,27–28` retains fractional, finite,
nonnegative `remainingMs` and `deadlineAt`. The renderer computes its
deadline from both in `src/renderer/screen-commands.ts:176–178`, and passes it
into the handler context at line 113. For example, a forwarded remaining
budget of 1,500.25 ms produces a 0.25 ms budget at the same epoch reading.
The port therefore uses IEEE f64 and retains the two subtractions in order.
The preconditions bound the system-clock range and the deadline produced
by the ordinary 10,000 ms screen wait, including fractional values.

Use `python3 bench/l3/computerwait/run.py --lair <checkout>` or pass a copy of the
pinned source via `--lair-copy`. The judge compares exact output bits and
clock read counts for both consumers, on 32 fixed and 20,000 seeded inputs.
The seed is 0x234fa291, including absent values and fractional witnesses.
The judge kills the margin, lower clamp and upper clamp mutants.

The hand entry and Pruv body retain the same optional reading. A standalone
optional-reading host ABI probe compiles for both backends. Timing is gated
on structural parity.

At the pinned compiler, R-6t-3 rejects the floating-point wait and margin
constants before proof on both backends. The implementation retains the
hand function and its constants. The runner reports this gap and exits 2
after the available pinned JS and independent Rust comparisons.
