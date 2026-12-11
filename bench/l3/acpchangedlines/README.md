# ACP changed line totals (LMAP-AKS)

The scalar receives the prior count and the line count after the caller has found the
common prefix and suffix. Addition and removal each use their own prior count. The
proof covers both subtractions and the representable sum. It is constant-time with
no copies or allocations. Normalization, both scans, path resolution, edit
classification, notification handling and deduplication stay in ACP. The caller
uses the original JS expression for values outside the exact unsigned domain.

Run from the checkout root:

```sh
python3 -B bench/l3/acpchangedlines/run.py --lair /path/to/lair
python3 -B bench/l3/acpchangedlines/run.py --lair-copy /path/to/pinned/tree --bench 6
```

Both input modes verify the SHA-256 of the complete pinned file. The judge
uses its original session handler with a fake transport. It compares ordered
files events and complete final change summaries using fixed witnesses and
20,000 seeded file updates. The harness feeds the same four scalar operands to
each native lane. Smoke builds proof-verified trusted entries for an already
validated caller, checks matching scalar shape, and times only decoded inputs
and consumed results. The default comparison exercises checked entries.
