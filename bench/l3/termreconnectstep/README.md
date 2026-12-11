# Terminal reconnect step

LMAP-AIP covers the delay and next backoff computed by the web terminal's
close callback. The caller supplies the sampled binary64 unit value and the
current signed millisecond backoff. The core floors the scaled sample, adds
the jitter to the current delay and caps only the doubled backoff. Each call
returns two named signed millisecond fields by value in constant time and
uses no heap storage. Random sampling, timer setup, socket cleanup and the
open/reset and stop state transitions stay with the caller.

The proof covers the full interval [1000,15000], which contains every
reachable backoff. It proves a delay from the current backoff through
current + 199 and a next state from 2000 through 15000 with the exact cap.
The judge uses the pinned JS arithmetic and simulates the initial, close,
open/reset and stopped callbacks. It compares both output fields on 611
fixed and 20,000 seeded inputs.

From the Pruv root, using a release compiler built at the checkout:

```sh
python3 bench/l3/termreconnectstep/run.py --oracle-only
python3 bench/l3/termreconnectstep/run.py --lair-copy /path/to/pinned/lair
```

Git mode defaults to `~/Projects/lair` or `LAIR_REPO`. Copy mode verifies
the complete SHA-256 of the source file before extracting the callbacks.
`--show-shape` prints the generated binding and linked diagnostic wrapper
on Linux. The LLVM boundary uses an explicit record output slot. ThinLTO
removes the slot in the linked diagnostic wrapper; the emitted boundary
difference gates timing under the structural comparison rule.
