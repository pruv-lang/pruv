# LMAP-AHT: Attention row navigation

The event host maps the raw key to a key enum and supplies the four modifier observations. It calls `should_observe` before reading any DOM facts. For accepted events it checks the active element by DOM identity, class and containment, then queries rows only for an eligible element. It supplies the row count and the optional index obtained by identity lookup. The core chooses the destination with constant time and storage. Row enumeration and identity lookup are O(rows) host operations.

`destination` returns no action for an ineligible active element, an empty list or an unrelated key. A present index must be within the row count. A destination is always within the row count, and the contract specifies the first or last row on entry and the clamped adjacent row when a selection exists. For every destination the host prevents the default first and focuses that row second, including when focus stays at an endpoint.

```sh
python3 bench/l3/attentionarrow/run.py --lair /path/to/lair --show-shape
python3 bench/l3/attentionarrow/run.py --lair-copy /path/to/source-tree --show-shape
```

Both modes check the complete pinned blob. The headless judge registers the original `wireAttention` with inert listener and DOM doubles. It compares observable DOM reads and ordered effects, including the focus target's identity. The default corpus has sixteen fixed and 20,000 seeded cases. Fixed witnesses exercise both directions, endpoints, one or zero rows, non-row and detached elements, unrelated keys, and every modifier in isolation. The judge mutates the pinned handler to test the direction, wraparound, same-row focus and modifier witnesses. Transport encoding lives in the harness.
