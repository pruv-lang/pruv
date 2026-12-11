# Browser zoom recipient

The host walks the live tab iterable once. It keeps a reference to the most
recent eligible tab, choosing the first one on ties. The scalar decisions let
it defer destruction, visibility, recency, focus, host and cursor observations.
Only the winning tab is tested for focus or pointer overlap. A pointer hit
uses the host content origin and half-open bounds in screen DIP. Selection
takes linear time in the number of tabs and constant additional space.

The benchmark uses the original `zoomTargetTab` at Lair `fc7754176` as its
oracle. The host adapter compares original handle identity and ordered
observations. Fixed witnesses fail on unexpected mock calls.

```sh
LAIR_REPO=/path/to/lair python3 bench/l3/zoomrecipient/run.py
python3 bench/l3/zoomrecipient/run.py --lair-copy /path/to/pinned/lair
```

The judge checks the full source SHA-256 before extracting the function.
It compares fixed witnesses and 20,000 seeded inputs against hand Rust and
proof-checked release Rust and LLVM. Set `PRUVC_RS` to use an existing release
compiler and `PRUV_CLANG` to select Clang. The judge requires Node with
`stripTypeScriptTypes`. On a quiet Unix machine, `--bench 9` measures alternating
hand and Pruv samples with tracing disabled.
