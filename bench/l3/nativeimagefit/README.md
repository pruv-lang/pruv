# LMAP-AFF · NativeImage long-edge fit

The benchmark pins Lair `fc7754176`, `src/desktop/browser/fit-image.ts:2–8`.
The Node judge verifies the whole source blob before extracting the function.
Its NativeImage double records the original and resized objects separately.
It checks the size and resize call counts, both dimensions, the literal
resize quality and which object was returned. The host retains the image
objects, pixel processing and encoding.

The kernel takes nonnegative integer pixel dimensions and a positive
integer side cap. An image at or below the cap retains its identity.
Each axis of a resized image is rounded before applying the one-pixel floor.

| Function | Hand Rust and Pruv shape |
| --- | --- |
| `resize_side` | Scalar multiply, nearest integer with upward half ties on nonnegative operands, one-pixel minimum. |
| `fit_image` | Value size, scalar cap and a native keep/resize enum with request dimensions and best quality. The early keep branch precedes division. |
| `observe` | Scalar host entry. Match the native decision and return a flat call and identity observation by value. |

The three functions use stack values and perform no allocation.

```sh
python3 bench/l3/nativeimagefit/run.py
python3 bench/l3/nativeimagefit/run.py --lair-copy /path/to/oracle
python3 bench/l3/nativeimagefit/run.py --lair-copy /path/to/oracle --perf --rounds 9
```

The copy must contain `src/desktop/browser/fit-image.ts`. Without a copy,
the runner reads the pinned blob from `LAIR_REPO` (default `~/Projects/lair`).
Use Node with `stripTypeScriptTypes`, Rust, Clang and the release Pruv compiler
(`PRUVC_RS` can override its path). Proofs are enabled in both compiled lanes.
Performance runs alternate hand/Pruv processes after comparison, measure
timings and one-call allocation deltas separately, and report process RSS.
