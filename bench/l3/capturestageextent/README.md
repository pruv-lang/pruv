# LMAP-AJX: capture-stage extent

`extent(current: i64, required: i64) -> i64` returns the signed maximum
of two dimensions. Its contract proves the result is one input and
at least both. The core is constant-time with one comparison, zero
heap allocations, and no buffers to copy.

The host owns window state, whether to resize, width/height call order,
view leases, bounds, work scheduling, idle timers and return-to-host
cleanup. The two initial clamps use 1 as the first input. On reuse,
a growth in either axis preserves the larger existing value on the
other axis. The pinned judge's bridge retains JavaScript behavior for
non-exact inputs and negative zero.

From the Pruv root with a release compiler, Node 26, rustc, and clang:

```sh
python3 -B bench/l3/capturestageextent/run.py --lair <Lair-checkout>
python3 -B bench/l3/capturestageextent/run.py --lair-copy <pinned-source-tree>
python3 -B bench/l3/capturestageextent/run.py --lair-copy <pinned-source-tree> --bench 6
```

The judge hashes the entire oracle file. It runs the pinned `onStage` in a
synthetic X11 environment with fake windows, distinct views and overlapping
deferred work. It compares constructor options, ordered resizes, view bounds,
work results, timer activity and idle return. Three host mutations exercise
the resize guard, the unaffected axis and the initial height floor.
Seed `0xabcae321` supplies 20,000 mixed scalar pairs. Linux smoke checks
linked leaf structure before timing only these prepared pairs. All results
feed a checksum. It reports timed allocations and peak heap separately from
whole-process maximum RSS.
