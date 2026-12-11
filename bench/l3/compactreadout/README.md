# LMAP-AFP · Renderer auto-compact readout

This cut covers the global, inherited and effective threshold decisions in
`src/renderer/auto-compact-settings.ts:37–40,62–69,75–82` at Lair
`fc7754176`. The oracle also extracts `valueOf` and the legacy table
re-exported by `contracts.ts` from `src/shared/context-limits.ts:10`. Both
complete files are hashed before extraction. Choice labels, UI and persistence
and backend traversal are outside the cut.

The oracle sees the complete fixture snapshot and session object. Native lanes
receive independent raw observations from the same fixture. The adapter reads
snapshot presence and the modern and legacy fields. A truthy parent ID selects
the first strictly equal session ID, and a truthy project ID selects the first
strictly equal project ID. The current session summary lookup requires a string
ID and accepts the empty string. Each lookup stops at the first matching row
even if that row lacks the observed field. The adapter projects the own and
summary values separately. Reads are over plain fixture objects. Every value
has a scalar kind (missing, null, number or other) and a separate numeric
payload, with zero padding for nonnumeric values. The kernels return a flat
presence bit and an IEEE binary64 value. In particular a parent numeric zero
travels as a present value.

```sh
python3 bench/l3/compactreadout/run.py
python3 bench/l3/compactreadout/run.py --lair-copy /path/to/pinned/lair
```

The driver takes `PRUVC_RS` or builds the release compiler. Git mode uses
`LAIR_REPO` or `~/Projects/lair`. The pin set contains 765 fixed witnesses
and 20,000 deterministic seeded cases, including first-match duplicates,
absent snapshots and IDs, empty ID rules, invalid unknown fields and both
legacy mappings. It checks five named source mutants and compares exact
presence and binary64 values, with a canonical NaN for the test wire.

## LMAP-AFP-G1

The hand baseline uses a local two-entry array of `(f64, f64)` values and a
single early-exit lookup loop. Pruv SPEC R-6t-4 restricts fixed array element
types to scalars. The port preserves the tuple table and both targets reject
it at type checking. The driver checks the same rejection in
`repro_fixed_tuple_array.pruv` and counts the affected generated lanes as
excluded. All three exported decisions depend on that table through the
global fallback. The benchmark has no performance measurements while this
shape is blocked.
