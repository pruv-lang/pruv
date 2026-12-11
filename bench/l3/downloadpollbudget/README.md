# LMAP-AJL: download result poll budget

`poll_deadline` computes the earlier of the one-second wait cap and the
operation deadline. `poll_delay` clamps the remaining time to
`[1, poll_ms]`. Both take and return `i64`, run in constant time and space,
and perform no heap allocation or buffer copy. Their contracts prove the
exact minimum and clamp, including the one-millisecond floor after expiry.

The host owns clocks, timers, the loop guard, cancellation, download and event
state, and the result text. The guard sample precedes the independent timer
sample. Either rollback or crossing the deadline between the two reads can
change the requested delay.

Run from the repository root with a release Pruv compiler, rustc, clang and
Node 26:

```sh
python3 -B bench/l3/downloadpollbudget/run.py --lair <Lair-git-checkout> --show-entries
python3 -B bench/l3/downloadpollbudget/run.py --lair-copy <source-tree> --show-entries
```

The judge verifies the full blob hash and runs the pinned `annotateResult`
with scripted clocks, abort state, download state and a recording timer. Its
11 fixtures compare the requested waits and the complete result, including
whether the started notice survives and whether the completion event replaces
it. Three mutations target the deadline minimum, fresh timer sample, and
one-millisecond floor. Each scalar entry independently compares 8 fixed
and 20,000 seeded results for the pinned statement and the three Rust hosts.
The generator uses seed `0x9adea20a`.

PC Linux verification agreed on 20,008 results per entry and Rust lane.
The checked Rust and LLVM entries each retain three input-domain checks
absent from hand Rust. The leaf bodies preserve signed arithmetic and
min/max order, and the LLVM bindings use scalar arguments and returns.
Structural differences preclude a performance smoke.
