# LMAP-AJH — Element-hook prune threshold

`next_prune_at(usize) -> usize` returns the next pruning threshold after
the host removes dead references. It doubles the survivor count with a
floor of 64. Both branches give 64 at 32 survivors. The input is at
most the smaller of half the native unsigned maximum and half JavaScript's
maximum safe integer, rounded down. The latter is 4,503,599,627,370,495
and is the limiting bound on Pruv's 64-bit targets.

The pure kernel is constant time with no heap allocation. The host owns
weak references and map/set state, checks the strict trigger after inserting
a new reference, scans a snapshot of the set once on a trigger, and invokes
connected elements' callbacks separately. The host snapshot and scan cost
are linear in the number of references scanned.

```sh
python3 bench/l3/hookprunethreshold/run.py --lair /path/to/lair --show-entries
python3 bench/l3/hookprunethreshold/run.py --lair-copy /path/to/pinned/tree --show-entries
```

The runner verifies the full TypeScript blob, then judges the unchanged
factory using a deterministic counting WeakRef. It separately evaluates
the extracted update on 12 fixed and 20,000 seeded inputs against hand
Rust and both verified release backends. Three targeted source mutants
exercise the strict trigger, the survivor count and the floor.

The ordinary release entry checks the survivor bound. On PC Linux,
`--smoke` separately judges the verified caller-proved entry. It times
only when all three linked scalar leaves have identical instructions and
an allowed CPU is quiet. Measurements consume the same prepared counts in
all three lanes and exclude weak references, snapshots and callbacks.
