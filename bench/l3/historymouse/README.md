# LMAP-AFV · History mouse routing

This bench ports the routing in `onMouseUp` from
`src/renderer/session-history-input.ts:10–18` at Lair `fc7754176`.
The judge hashes the full file before extracting the handler and
`SKIP_TARGET`. The host supplies the raw integral button, the remote-screen
observation and one of three target observations: non-Element, matching
Element or other Element. Selector resolution, listener installation,
effects, deduplication and navigation remain with the host.

The kernel returns Ignore, Back or Forward. The instrumented original
handler must produce either an empty effect trace or exactly
`preventDefault()` followed by `requestNav(direction, 'dom')`. The judge
compares the native result with the route encoded by that trace.

```sh
python3 bench/l3/historymouse/run.py
python3 bench/l3/historymouse/run.py --lair-copy /path/to/pinned/lair
```

The default compares the extracted JavaScript, hand Rust and both
proof-checked release backends on the 36-cell grid and 20,000 seeded
cases. Six oracle mutants cover direction, both vetoes, non-Element
behavior, button eligibility and the missing prevent-default effect.
Git mode reads the pinned blob from `LAIR_REPO` or `~/Projects/lair`.
Set `PRUVC_RS` to a matching release compiler or let the driver build it.
On a quiet Unix machine, add `--bench 9` for alternating timing runs
over predecoded observations. The driver reports time, allocation count,
additional peak heap and process max RSS.
