# LMAP-AIL — remote theme fallback status

Oracle: Lair commit `3ecb85021f435c41d8a8c5bc25848120702037f6`,
`src/desktop/theme/remote-file.ts`, condition at line 9 and host effects at
lines 10–15. Whole-file SHA-256:
`fcbab32c8886719f162610a2d0c7a0a85608038b51caa22df5a1e5086eed12d7`.

The host calls the optional fallback and handles a missing response or rejected
promise. Once a Response exists, the kernel discards every status except 200,
206, and 416. It takes a native `u64`, accepts the full Response constructor
domain 200–599, and returns a boolean. It performs at most three comparisons
with constant time and space and no allocations. The host cancels rejected
bodies and, for accepted responses, copies and overlays headers and constructs
the outgoing Response around the upstream body.

The judge runs the pinned `fetchThemeFallback` with fresh synthetic Responses
and an observable stream cancellation. It checks status, complete payload and
headers, body presence, original headers, exact fallback arguments, and call
and cancellation counts. It covers 13 fixed responses, all 400 constructor
statuses, 20,000 generated responses (xorshift32 seed `0x0a110416`), and three
caller-only cases (absent fallback, null result, and rejected promise).
Null-body statuses 204, 205, and 304 use a null body. The judge distinguishes
accepting all 2xx, dropping 416, and rejecting 206.

Run from the Pruv root with a release compiler and Node:

```sh
python3 bench/l3/themefallbackstatus/run.py --show-shape
python3 bench/l3/themefallbackstatus/run.py --lair-copy /path/to/pinned/tree --show-shape
```

Both modes verify the complete oracle blob. The compiler verifies the kernel;
`--trust-callers` omits replay of the precondition for this judge, whose fixtures
are constructed by Response. Each native lane compares every boolean to the
pinned oracle result.

The three decision bodies have the same comparison order and native scalar
input and output. The LLVM typed host entry currently widens the boolean
result and the Rust binding converts it back. This boundary difference blocks
`--smoke` (LMAPAIL-G1). Once shape matches, the smoke harness runs all six lane
orders, measures timing, allocations, excess peak heap and max RSS, and
checks the combined result count. For a scalar kernel, a retained LLVM
host call can dominate timing as fixed per-status overhead, particularly
on object links without cross-language inlining.
