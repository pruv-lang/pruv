# LMAP-AKW — Memory approval card budget

`projected_size(used, line_units, prior_lines)` computes the prospective
UTF-16 count, adding a separator only after the first accepted line.
The card host supplies JavaScript's existing `line.length` and `lines.length`.
It accepts 1800 exactly, stops at the first candidate above 1800, and carries
the projected count only on acceptance. The skipped notice is outside the cap.
Lookup, editing, normalization, scope labels, wire entries and ordered pins
stay with the card. The scalar takes three `usize` values and does constant
work without a scan, copy or allocation.

Run with Python, Node 22.13+, a release Pruv compiler, Rust and LLVM:

```sh
python3 bench/l3/memorycardbudget/run.py --lair /path/to/lair
python3 bench/l3/memorycardbudget/run.py --lair-copy /path/to/source-copy --bench 6
```

Both modes verify complete pinned blobs. The judge runs the exact card case
and normalizer with synthetic preview/scan and project/wire adapters. It
replaces the two count expressions with each implementation and compares
complete card outputs. The checked entries run the full judge, while the
trusted entries additionally undergo a structural check before timing.
