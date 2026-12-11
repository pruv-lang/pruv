# Registration host probe delay (LMAP-AIJ)

`next_probe_delay_ms(u64) -> u64` returns the next registration-page timeout.
It caps the exponent at 3, shifts the 4,000 ms base, then caps the delay
at 30,000 ms. The contract proves the full four-case schedule over the
unsigned input type.

The host schedules the first tick at 4,000 ms. During each tick it stops for
an active workspace, skips requests while hidden, resets the count on success,
or increments it on failure. The host passes the resulting count to the leaf
and schedules the returned delay. DOM reads, network I/O, timers and state
are outside the leaf. The leaf has constant work and space with no heap use.

## Judge

Run with the release Pruv compiler, Node, Rust and LLVM available.

```sh
python3 bench/l3/webprobedelay/run.py --lair /path/to/lair --show-shape
python3 bench/l3/webprobedelay/run.py --lair-copy /path/to/pinned-tree --show-shape
```

The judge hashes the complete pinned `src/web/app.ts` before extracting
the expression and caller. It compares every result on seven fixed and 20,000
seeded scalar inputs and a synthetic caller trace. Three output mutants
produce wrong delays. Removing the exponent cap can leave the capped JS
result intact, so the Pruv mutation also needs to fail the shift proof.

After confirming identical native shape, add `--smoke 5` on a quiet Linux
machine. Each lane loads the same count batch before timing, calls the
separately linked leaf for every count and checks the complete batch sum.
The harness records allocation calls and peak live heap in the timed region
and process high-water RSS from Linux.
