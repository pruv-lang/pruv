# LMAP-AHR — browser give-back countdown

Lair commit `1f721b8cbb1aa173a92073f4153a8ff3426b502e`,
`src/renderer/browser-give-back.ts:22–33`, called at lines 35–41. Full source
blob SHA-256: `56090fce2e5d7a9e15338c26b9ccaa8be4ddcf1a88790dab38ef812c23cb2766`.

The host acquires the optional deadline and reads the clock. The kernel returns
one native enum with missing, soon, seconds and minutes-plus-seconds cases. Both
signed readings are within the nonnegative integral JavaScript Date range.
Their difference fits in i64, and positive differences use
`1 + (difference - 1) / 1000`. The maximum rounded seconds is 8,640,000,000,000.
The quotient and remainder by 60 then select seconds or minutes plus seconds.
The pure operation takes O(1) time and space with zero core allocations.

The judge extracts the original declaration, strips its TypeScript type
annotations and stubs tab lookup, the clock, and the translator. The native
Rust adapter decodes the full enum and renders the translation trace with the
same synthetic translator. The resulting text and the ordered calls, including
the nested `browser.giveBack.in` argument, must both match. In the missing
case the result is absent and the trace is empty. The scope excludes DOM
updates, timer scheduling and lookup storage.

The 17 fixed cases cover missing, stale, due and large mixed origins, plus
`+1`, `+999`, `+1000`, `+1001`, `+59000`, `+59001`, `+60000`,
`+60001` and `+120000` ms. At `+59001` the inner call is
`browser.giveBack.minSec({m: 1, s: 0})`, followed by `browser.giveBack.in`.
The additional 20,000 cases use xorshift32 seed `0xa4839f31` and combine
small positive deltas, past, exact and missing deadlines, and distant epochs.
The judge kills floor rounding, strict expiry and unrounded-minute branching.

Run from the Pruv root with a release compiler:

```sh
python3 bench/l3/givebackclock/run.py --lair /path/to/lair --show-entries
python3 bench/l3/givebackclock/run.py --lair-copy /path/to/pinned/tree --show-entries
```

The copied tree must contain `src/renderer/browser-give-back.ts`. Both native
lanes verify the Pruv source and call their generated Rust hosts. The judge
restricts inputs to the requires domain and uses `--trust-callers`.

## PC Linux release result

The JS oracle, hand Rust, verified Rust and verified LLVM agreed on all
20,017 full results. The floor-rounding, strict-expiry and unrounded-minute
mutants first failed on `delta-1`, `due` and `delta-59001`, respectively.

The generated Rust entry forwards the native option and returns the native
enum. Both generated bodies retain the hand arithmetic and decision branches.
The LLVM host boundary converts the option to two incoming words and
reconstructs it in the typed entry. The typed entry also writes the result
tag and three payload slots to a four-word stack output buffer, which the
binding decodes to the Rust enum. These are LMAPAHR-G1 and LMAPAHR-G2.
They gate timing and memory measurements.
