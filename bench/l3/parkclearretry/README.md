# Parked-tab emulation clear retry

This piece ports the two retry predicates in Lair's `createPark().clearEmulation`.
An exhausted attempt budget skips the final rejection-time destruction read.
At timer firing, visibility, closure and current emulation state determine whether
the host needs to read destruction state before clearing again.

| Entry | Hand Rust and Pruv kernel shape | Cost |
| --- | --- | --- |
| `retry_exhausted` | One `usize` comparison and a Boolean result | Constant time, zero copies and allocations |
| `retry_eligible` | Three by-value Boolean flags, short circuit in source order, Boolean result | Constant time, zero copies and allocations |

The host owns resets, layout, promises, the destruction reads, listener identity,
timer cancellation and re-entry. The judge substitutes only the two decisions in
the pinned source and checks the complete trace, including reads, layout state
and listener lifetime. No change in source behavior is intended.

Run `python3 bench/l3/parkclearretry/run.py --lair /path/to/lair` with the release
compiler, Rust, LLVM, and Node with type stripping. `--lair-copy` takes a directory
with the complete pinned file at its original relative path. Use `--show-entries`
for generated code inspection and `--smoke-after-shape` on Linux after confirming
the kernel shape. The default smoke measures retry exhaustion over prebuilt
fixtures. The linked LLVM eligibility decision differs from hand Rust, so it
is excluded from the default smoke.
