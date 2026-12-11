# Session history entry offsets (LMAP-AKT)

`seek_target` clamps a requested cursor to the inclusive retained interval.
`entry_offset` subtracts the base from an absolute retained entry number. Host
scan bounds keep every indexed entry strictly below the end cursor. Both functions
are constant-time scalars with no copies or allocations. Directional traversal,
candidate lists, viability and occupancy probes, focus, and notifications stay
with the renderer. Signed, fractional and nonfinite JS requests use the original
clamp. The judge also preserves the pinned behavior when a fractional stored
cursor is later read by the availability scan.

Run from the checkout root:

```sh
python3 -B bench/l3/naventryoffset/run.py --lair /path/to/lair
python3 -B bench/l3/naventryoffset/run.py --lair-copy /path/to/pinned/tree --bench 6
```

Both loaders verify the complete pinned source file. The judge replays the
original renderer with synthetic probes. It compares ordered apply, focus,
push and change events, seek return values, cursor bounds and navigation
availability across fixed cases and 20,000 seeded seeks. The harness compares
the raw scalar outputs and replays the caller using those outputs. Smoke
measures the separately prepared seek and offset scalars using proof-verified
trusted entries after the shape check. The default comparison uses checked
entries.
