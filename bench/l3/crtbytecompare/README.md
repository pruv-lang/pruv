# LMAP-AHS: CRT byte comparison

The port preserves the exact signed difference of the first unequal unsigned bytes in the requested prefix. The caller supplies the prefix length, no greater than either backing length. Two independently allocated buffers can compare equal. Bytes outside the prefix do not affect the result. The frame consumer checks equality, but the port preserves the original signed result on all inputs.

The host owns the buffers, acquisition and the frame accept/reject consumer. The core borrows the two buffers, walks them once with a single index, exits on the first difference and never copies or allocates. Its running time is proportional to the first mismatch position plus one, with an O(count) worst case and constant additional space. The postconditions specify the signed result range, empty-prefix result, equality of the entire prefix when the result is zero, and the exact subtraction and equal leading region for a nonzero result.

```sh
python3 bench/l3/crtbytecompare/run.py --lair /path/to/lair --show-shape
python3 bench/l3/crtbytecompare/run.py --lair-copy /path/to/source-tree --show-shape
```

Both modes require the complete pinned source blob. The runner extracts `lsd_memcmp` verbatim and calls it through a C harness with unsigned 8-bit `BYTE` and `size_t` `SIZE_T`. The default corpus has nine fixed and 20,000 seeded cases. The runner observes the full signed result and checks mutation witnesses for sign normalization, signed-byte conversion, a wrong scan limit and last-mismatch selection. `--trust-callers` applies to native entries; the harness constructs only inputs meeting the prefix bound.
